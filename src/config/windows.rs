//! Local profile root, private network interfaces and sign-in registration.
use anyhow::Result;
use std::path::PathBuf;
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub fn data_root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LocalAppData"))
}

pub fn addresses() -> Vec<String> {
    let mut ips = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip.to_string()),
            _ => None,
        })
        .collect::<Vec<_>>();
    ips.sort();
    ips.dedup();
    if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0")
        && s.connect("192.0.2.1:80").is_ok()
        && let Ok(local) = s.local_addr()
    {
        ips.sort_by_key(|ip| ip != &local.ip().to_string());
    }
    ips.push("127.0.0.1".into());
    ips
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn startup(on: bool) -> Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    if on {
        let cmd = format!("\"{}\" --startup", std::env::current_exe()?.display());
        key.set_value("Cineso", &cmd)?;
    } else if let Err(e) = key.delete_value("Cineso")
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e.into());
    }
    Ok(())
}
