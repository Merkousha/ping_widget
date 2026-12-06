use crate::config::{ServerTarget, ThemeMode};
use std::fs;
use std::path::PathBuf;

pub struct SavedConfig {
    pub theme: ThemeMode,
    pub custom_servers: Vec<ServerTarget>,
}

impl Default for SavedConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            custom_servers: Vec::new(),
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    Some(dir.join("ping_widget_config.txt"))
}

pub fn load_config() -> SavedConfig {
    let Some(path) = config_path() else {
        return SavedConfig::default();
    };
    let Ok(content) = fs::read_to_string(path) else {
        return SavedConfig::default();
    };
    parse_config(&content)
}

pub fn save_config(theme: ThemeMode, servers: &[ServerTarget]) {
    let Some(path) = config_path() else {
        return;
    };
    let content = serialize_config(theme, servers);
    let _ = fs::write(path, content);
}

pub fn parse_config(content: &str) -> SavedConfig {
    let mut cfg = SavedConfig::default();
    for line in content.lines() {
        let line = line.trim();
        if let Some(val) = line.strip_prefix("theme=") {
            cfg.theme = ThemeMode::from_str(val);
        } else if let Some(val) = line.strip_prefix("server=") {
            let mut parts = val.splitn(2, '|');
            let host = parts.next().unwrap_or("").trim();
            let name = parts.next().unwrap_or("Custom").trim();
            if is_valid_host(host) {
                cfg.custom_servers.push(ServerTarget::custom(
                    host.to_string(),
                    if name.is_empty() {
                        "Custom".to_string()
                    } else {
                        name.to_string()
                    },
                ));
            }
        }
    }
    cfg
}

pub fn serialize_config(theme: ThemeMode, servers: &[ServerTarget]) -> String {
    let mut out = format!("theme={}\n", theme.as_str());
    for srv in servers.iter().filter(|s| s.is_custom) {
        out.push_str(&format!("server={}|{}\n", srv.host, srv.name));
    }
    out
}

/// Validates IP addresses (IPv4/IPv6) or hostnames safely before passing to `ping`.
pub fn is_valid_host(host: &str) -> bool {
    let h = host.trim();
    if h.is_empty() || h.len() > 64 {
        return false;
    }
    if h.starts_with('-') {
        return false;
    }
    h.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_hosts_safely() {
        assert!(is_valid_host("8.8.8.8"));
        assert!(is_valid_host("my-server.example.com"));
        assert!(is_valid_host("2001:4860:4860::8888"));
        assert!(!is_valid_host(""));
        assert!(!is_valid_host("-n 5 8.8.8.8"));
        assert!(!is_valid_host("8.8.8.8 && calc"));
    }

    #[test]
    fn roundtrips_config_format() {
        let servers = vec![
            ServerTarget::builtin("8.8.8.8", "Google DNS"),
            ServerTarget::custom("185.10.20.30".into(), "My VPS".into()),
        ];
        let text = serialize_config(ThemeMode::Light, &servers);
        let parsed = parse_config(&text);
        assert_eq!(parsed.theme, ThemeMode::Light);
        assert_eq!(parsed.custom_servers.len(), 1);
        assert_eq!(parsed.custom_servers[0].host, "185.10.20.30");
        assert_eq!(parsed.custom_servers[0].name, "My VPS");
    }
}
