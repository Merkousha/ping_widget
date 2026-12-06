use crate::state::PingStatus;
use std::net::{TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Checks whether `target` specifies a TCP `host:port` (e.g. `1.1.1.1:443` or `example.com:22`)
/// rather than a bare hostname, IPv4, or IPv6 address.
pub fn parse_tcp_target(target: &str) -> Option<(&str, u16)> {
    let trimmed = target.trim();
    // Only treat single-colon strings with a valid u16 port as TCP targets (keeps IPv6 intact).
    let (host, port_str) = trimmed.split_once(':')?;
    if host.is_empty() || port_str.contains(':') {
        return None;
    }
    let port = port_str.parse::<u16>().ok()?;
    if port == 0 {
        return None;
    }
    Some((host, port))
}

/// Measures latency to `target`. Automatically uses TCP connect if `host:port` is given,
/// otherwise runs a silent cross-platform ICMP ping.
pub fn measure_ping(target: &str) -> PingStatus {
    if let Some((host, port)) = parse_tcp_target(target) {
        return measure_tcp_ping(host, port);
    }
    measure_icmp_ping(target)
}

/// Measures TCP handshake latency in milliseconds (works even when ICMP is firewalled).
pub fn measure_tcp_ping(host: &str, port: u16) -> PingStatus {
    let timeout = Duration::from_millis(1500);
    let Ok(mut addrs) = (host, port).to_socket_addrs() else {
        return PingStatus::Offline;
    };
    let Some(addr) = addrs.next() else {
        return PingStatus::Offline;
    };

    let start = Instant::now();
    match TcpStream::connect_timeout(&addr, timeout) {
        Ok(_) => {
            let ms = start.elapsed().as_millis().max(1) as u32;
            PingStatus::Online(ms)
        }
        Err(_) => PingStatus::Offline,
    }
}

/// Runs a single silent ICMP ping against `host` across Windows, Linux, and macOS.
fn measure_icmp_ping(host: &str) -> PingStatus {
    let mut cmd = Command::new("ping");

    #[cfg(target_os = "windows")]
    {
        cmd.args(["-n", "1", "-w", "1500", host])
            .creation_flags(CREATE_NO_WINDOW);
    }

    #[cfg(target_os = "macos")]
    {
        cmd.args(["-c", "1", "-W", "1500", host]);
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        cmd.args(["-c", "1", "-W", "2", host]);
    }

    let Ok(out) = cmd.output() else {
        return PingStatus::Offline;
    };

    if !out.status.success() {
        return PingStatus::Offline;
    }

    let text = String::from_utf8_lossy(&out.stdout);
    parse_ping_ms(&text)
        .map(PingStatus::Online)
        .unwrap_or(PingStatus::Offline)
}

/// Attempts to detect the local default router/gateway IP for dual-ping diagnostics.
pub fn detect_default_gateway() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("route")
            .args(["print", "0.0.0.0"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 3 && cols[0] == "0.0.0.0" && cols[1] == "0.0.0.0" {
                let gw = cols[2];
                if gw.split('.').count() == 4 {
                    return Some(gw.to_string());
                }
            }
        }
        None
    }

    #[cfg(target_os = "linux")]
    {
        let out = Command::new("ip")
            .args(["route", "show", "default"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let cols: Vec<&str> = text.split_whitespace().collect();
        for pair in cols.windows(2) {
            if pair[0] == "via" && pair[1].split('.').count() == 4 {
                return Some(pair[1].to_string());
            }
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        let out = Command::new("route")
            .args(["-n", "get", "default"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(gw) = trimmed.strip_prefix("gateway:") {
                let gw = gw.trim();
                if gw.split('.').count() == 4 {
                    return Some(gw.to_string());
                }
            }
        }
        None
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

/// Extracts milliseconds from Windows (`time=45ms`, `time<1ms`) and Unix (`time=42.3 ms`) ping output.
pub fn parse_ping_ms(output: &str) -> Option<u32> {
    let tokens: Vec<&str> = output.split_whitespace().collect();
    for (i, token) in tokens.iter().enumerate() {
        let lower = token.to_ascii_lowercase();

        if let Some(prefix) = lower.strip_suffix("ms") {
            if let Some(num_str) = prefix.rsplit(['=', '<']).next() {
                if let Ok(val) = num_str.parse::<f32>() {
                    return Some(val.round().max(1.0) as u32);
                }
            }
        }

        if (lower.starts_with("time=") || lower.starts_with("time<"))
            && tokens
                .get(i + 1)
                .is_some_and(|next| next.eq_ignore_ascii_case("ms"))
        {
            if let Some(num_str) = lower.rsplit(['=', '<']).next() {
                if let Ok(val) = num_str.parse::<f32>() {
                    return Some(val.round().max(1.0) as u32);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_ping_reply() {
        let sample = "Reply from 8.8.8.8: bytes=32 time=45ms TTL=115";
        assert_eq!(parse_ping_ms(sample), Some(45));
    }

    #[test]
    fn parses_windows_sub_ms_reply() {
        let sample = "Reply from 192.168.1.1: bytes=32 time<1ms TTL=64";
        assert_eq!(parse_ping_ms(sample), Some(1));
    }

    #[test]
    fn parses_linux_and_macos_ping_reply() {
        let sample = "64 bytes from 8.8.8.8: icmp_seq=1 ttl=117 time=42.6 ms";
        assert_eq!(parse_ping_ms(sample), Some(43));
    }

    #[test]
    fn returns_none_on_timeout() {
        let sample = "Request timed out.";
        assert_eq!(parse_ping_ms(sample), None);
    }

    #[test]
    fn detects_tcp_host_port_targets() {
        assert_eq!(parse_tcp_target("1.1.1.1:443"), Some(("1.1.1.1", 443)));
        assert_eq!(parse_tcp_target("myserver.ir:22"), Some(("myserver.ir", 22)));
        assert_eq!(parse_tcp_target("8.8.8.8"), None);
        assert_eq!(parse_tcp_target("2001:4860:4860::8888"), None);
        assert_eq!(parse_tcp_target("1.1.1.1:0"), None);
    }
}
