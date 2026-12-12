//! QUIC endpoint and transport tuning for high-throughput LAN transfers.

use crate::identity::Identity;
use crate::proto::ALPN;
use crate::tls::{provider, Allowed, AllowListClientVerifier, PinnedServerVerifier, ServerPin};
use anyhow::{Context, Result};
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{Endpoint, EndpointConfig, IdleTimeout, TokioRuntime, TransportConfig, VarInt};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

/// TLS server name used for every connection (certificates are pinned, not name-checked).
pub const SERVER_NAME: &str = "quicksend.local";

/// Kernel UDP buffer size: large buffers avoid drops at high packet rates.
const SOCKET_BUFFER: usize = 8 * 1024 * 1024;

/// Transport settings tuned for bulk transfer on a local network:
/// big flow-control windows so a single stream can saturate Wi-Fi,
/// BBR congestion control (handles Wi-Fi loss better than loss-based CUBIC),
/// and many concurrent streams so several files go out in parallel.
pub fn transport_config() -> Arc<TransportConfig> {
    let mut t = TransportConfig::default();
    t.stream_receive_window(VarInt::from_u32(64 * 1024 * 1024));
    t.receive_window(VarInt::from_u32(256 * 1024 * 1024));
    t.send_window(256 * 1024 * 1024);
    t.max_concurrent_bidi_streams(VarInt::from_u32(256));
    t.max_concurrent_uni_streams(VarInt::from_u32(0));
    t.initial_mtu(1400);
    // No keep-alive: idle connections close after 30 s so the phone radio can sleep.
    // A burst of sends reuses one connection; reconnecting later costs ~1 RTT.
    t.keep_alive_interval(None);
    t.max_idle_timeout(Some(IdleTimeout::try_from(Duration::from_secs(30)).expect("valid timeout")));
    t.congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
    Arc::new(t)
}

pub fn client_config(identity: &Identity, pin: ServerPin) -> Result<quinn::ClientConfig> {
    let provider = provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedServerVerifier::new(pin, provider)))
        .with_client_auth_cert(identity.cert_chain(), identity.private_key())?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    tls.enable_early_data = true;
    let quic = QuicClientConfig::try_from(tls).context("building QUIC client config")?;
    let mut config = quinn::ClientConfig::new(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(config)
}

pub fn server_config(identity: &Identity, allowed: Allowed) -> Result<quinn::ServerConfig> {
    let provider = provider();
    let mut tls = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(Arc::new(AllowListClientVerifier::new(allowed, provider)))
        .with_single_cert(identity.cert_chain(), identity.private_key())?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let quic = QuicServerConfig::try_from(tls).context("building QUIC server config")?;
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(config)
}

fn udp_socket(addr: SocketAddr) -> Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(Domain::for_address(addr), Type::DGRAM, Some(Protocol::UDP))?;
    // Best effort: the OS may clamp these.
    let _ = socket.set_recv_buffer_size(SOCKET_BUFFER);
    let _ = socket.set_send_buffer_size(SOCKET_BUFFER);
    socket.bind(&addr.into()).with_context(|| format!("binding UDP {addr}"))?;
    Ok(socket.into())
}

/// Client-only endpoint on an ephemeral port (the PC side).
pub fn client_endpoint() -> Result<Endpoint> {
    let socket = udp_socket(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))?;
    let endpoint = Endpoint::new(EndpointConfig::default(), None, socket, Arc::new(TokioRuntime))?;
    Ok(endpoint)
}

/// Server endpoint (the phone side). `port` 0 picks a free port.
pub fn server_endpoint(identity: &Identity, allowed: Allowed, port: u16) -> Result<Endpoint> {
    let socket = udp_socket(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)))?;
    let endpoint = Endpoint::new(
        EndpointConfig::default(),
        Some(server_config(identity, allowed)?),
        socket,
        Arc::new(TokioRuntime),
    )?;
    Ok(endpoint)
}
