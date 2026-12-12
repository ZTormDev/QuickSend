//! LAN discovery over mDNS. The phone advertises `_quicksend._udp` with its
//! certificate fingerprint in the TXT record (`fp=`); the PC browses for it.

use crate::SERVICE_TYPE;
use anyhow::Result;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Found {
    pub fp: Option<String>,
    pub name: String,
    pub addrs: Vec<SocketAddr>,
}

/// Browses for QuickSend phones for up to `timeout`. With `fp_filter`, returns as
/// soon as that device is resolved.
pub async fn browse(fp_filter: Option<&str>, timeout: Duration) -> Result<Vec<Found>> {
    let filter = fp_filter.map(str::to_string);
    tokio::task::spawn_blocking(move || browse_blocking(filter.as_deref(), timeout)).await?
}

fn browse_blocking(fp_filter: Option<&str>, timeout: Duration) -> Result<Vec<Found>> {
    let daemon = ServiceDaemon::new()?;
    let rx = daemon.browse(SERVICE_TYPE)?;
    let deadline = Instant::now() + timeout;
    let mut found: HashMap<String, Found> = HashMap::new();

    while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
        let Ok(event) = rx.recv_timeout(remaining) else { break };
        let ServiceEvent::ServiceResolved(info) = event else { continue };
        let fp = info.get_property_val_str("fp").map(str::to_lowercase);
        if let (Some(want), Some(got)) = (fp_filter, fp.as_deref()) {
            if want != got {
                continue;
            }
        }
        // IPv4 first: link-local IPv6 needs scope ids and is rarely needed on a LAN.
        let mut addrs: Vec<SocketAddr> = info
            .get_addresses_v4()
            .into_iter()
            .map(|ip| SocketAddr::new(IpAddr::V4(ip), info.get_port()))
            .collect();
        addrs.sort();
        let name = info
            .get_property_val_str("name")
            .map(str::to_string)
            .unwrap_or_else(|| info.get_fullname().to_string());
        let matched = fp_filter.is_some() && fp.is_some();
        found.insert(info.get_fullname().to_string(), Found { fp, name, addrs });
        if matched {
            break;
        }
    }
    let _ = daemon.shutdown();
    Ok(found.into_values().filter(|f| !f.addrs.is_empty()).collect())
}

/// Advertises this device as a QuickSend receiver (used by desktop test tools;
/// Android uses the system `NsdManager` instead). Drop to stop advertising.
pub struct Advertiser {
    daemon: ServiceDaemon,
}

impl Advertiser {
    pub fn start(fp: &str, name: &str, port: u16) -> Result<Self> {
        let daemon = ServiceDaemon::new()?;
        let instance = format!("QuickSend-{}", &fp[..fp.len().min(12)]);
        let host = format!("{instance}.local.");
        let props = [("fp", fp), ("name", name)];
        let info = ServiceInfo::new(SERVICE_TYPE, &instance, &host, "", port, &props[..])?
            .enable_addr_auto();
        daemon.register(info)?;
        Ok(Self { daemon })
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        let _ = self.daemon.shutdown();
    }
}
