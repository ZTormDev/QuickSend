//! Certificate pinning: devices use self-signed certificates and trust each other
//! by SHA-256 fingerprint, exchanged once at pairing time.

use crate::identity::fingerprint;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, Error, SignatureScheme};
use std::collections::HashSet;
use std::sync::{Arc, RwLock};

/// Fingerprints of client certificates a receiver accepts. Shared and mutable so
/// pairing can add a PC without restarting the server.
pub type Allowed = Arc<RwLock<HashSet<String>>>;

#[allow(deprecated)] // ring provider: fine for pinned self-signed certs on a LAN
pub fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// What the client expects from the server's certificate.
#[derive(Debug, Clone)]
pub enum ServerPin {
    /// Only this fingerprint is accepted.
    Fingerprint(String),
    /// Any certificate; identity is proven at the application layer (pairing only).
    Any,
}

#[derive(Debug)]
pub struct PinnedServerVerifier {
    pin: ServerPin,
    provider: Arc<CryptoProvider>,
}

impl PinnedServerVerifier {
    pub fn new(pin: ServerPin, provider: Arc<CryptoProvider>) -> Self {
        Self { pin, provider }
    }
}

impl ServerCertVerifier for PinnedServerVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        match &self.pin {
            ServerPin::Any => Ok(ServerCertVerified::assertion()),
            ServerPin::Fingerprint(expected) if fingerprint(end_entity) == *expected => {
                Ok(ServerCertVerified::assertion())
            }
            ServerPin::Fingerprint(_) => {
                Err(Error::General("server certificate fingerprint mismatch".into()))
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// Requires a client certificate whose fingerprint is in the allowed set.
#[derive(Debug)]
pub struct AllowListClientVerifier {
    allowed: Allowed,
    provider: Arc<CryptoProvider>,
}

impl AllowListClientVerifier {
    pub fn new(allowed: Allowed, provider: Arc<CryptoProvider>) -> Self {
        Self { allowed, provider }
    }
}

impl ClientCertVerifier for AllowListClientVerifier {
    fn offer_client_auth(&self) -> bool {
        true
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        let fp = fingerprint(end_entity);
        let ok = self.allowed.read().map(|set| set.contains(&fp)).unwrap_or(false);
        if ok {
            Ok(ClientCertVerified::assertion())
        } else {
            Err(Error::General("client is not paired".into()))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// Fingerprint of the certificate the remote side presented on a QUIC connection.
pub fn peer_fingerprint(conn: &quinn::Connection) -> Option<String> {
    let identity = conn.peer_identity()?;
    let certs = identity.downcast::<Vec<CertificateDer<'static>>>().ok()?;
    certs.first().map(|c| fingerprint(c))
}
