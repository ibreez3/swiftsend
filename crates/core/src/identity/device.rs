use crate::error::Error;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub name: String,
    pub mac_address: String,
    pub ips: Vec<IpAddr>,
    pub is_loopback: bool,
    pub is_virtual: bool,
    pub link_type: LinkType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LinkType {
    Wired = 3,
    Wifi = 2,
    Virtual = 1,
    Unknown = 0,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub primary_mac: String,
    pub hostname: String,
    pub interfaces: Vec<NetworkInterface>,
}

impl DeviceInfo {
    pub fn collect() -> Result<Self, Error> {
        let hostname = hostname::get()
            .map_err(|e| Error::Device(format!("failed to get hostname: {}", e)))?
            .to_string_lossy()
            .to_string();

        let interfaces = Self::collect_interfaces();
        let primary_mac = Self::select_primary_mac(&interfaces)?;

        Ok(Self {
            primary_mac,
            hostname,
            interfaces,
        })
    }

    fn select_primary_mac(interfaces: &[NetworkInterface]) -> Result<String, Error> {
        let mut candidates: Vec<&NetworkInterface> = interfaces
            .iter()
            .filter(|iface| !iface.is_loopback && !iface.is_virtual && !iface.mac_address.is_empty())
            .collect();

        candidates.sort_by(|a, b| b.link_type.cmp(&a.link_type));

        candidates
            .first()
            .map(|iface| iface.mac_address.clone())
            .ok_or_else(|| Error::Device("no suitable network interface found".into()))
    }

    #[cfg(target_os = "macos")]
    fn collect_interfaces() -> Vec<NetworkInterface> {
        Self::collect_interfaces_macos()
    }

    #[cfg(target_os = "windows")]
    fn collect_interfaces() -> Vec<NetworkInterface> {
        Self::collect_interfaces_windows()
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn collect_interfaces() -> Vec<NetworkInterface> {
        Vec::new()
    }

    #[cfg(target_os = "macos")]
    fn collect_interfaces_macos() -> Vec<NetworkInterface> {
        use std::process::Command;

        let output = match Command::new("ifconfig").output() {
            Ok(o) => o,
            Err(_) => return Vec::new(),
        };
        let stdout = String::from_utf8_lossy(&output.stdout);
        Self::parse_ifconfig(&stdout)
    }

    fn parse_ifconfig(output: &str) -> Vec<NetworkInterface> {
        let mut interfaces = Vec::new();
        let mut current_name = String::new();
        let mut current_mac = String::new();
        let mut current_ips = Vec::new();
        let mut is_loopback = false;
        let mut is_up = false;

        for line in output.lines() {
            let trimmed = line.trim();
            if !line.starts_with(' ') && !line.starts_with('\t') {
                if !current_name.is_empty() && is_up {
                    let link_type = Self::detect_link_type(&current_name, is_loopback);
                    let is_virtual = Self::is_virtual_interface(&current_name);
                    interfaces.push(NetworkInterface {
                        name: current_name.clone(),
                        mac_address: current_mac.clone(),
                        ips: current_ips.clone(),
                        is_loopback,
                        is_virtual,
                        link_type,
                    });
                }
                if let Some(name) = trimmed.split(':').next() {
                    current_name = name.trim().to_string();
                } else {
                    current_name = trimmed.split_whitespace().next().unwrap_or("").to_string();
                }
                current_mac = String::new();
                current_ips = Vec::new();
                is_loopback = false;
                is_up = false;
            }

            if trimmed.contains("status: active") {
                is_up = true;
            }
            if trimmed.contains("flags=") && trimmed.contains("LOOPBACK") {
                is_loopback = true;
            }
            if trimmed.contains("flags=") && (trimmed.contains("UP") || trimmed.contains("RUNNING")) {
                is_up = true;
            }
            if let Some(mac) = Self::extract_mac_from_line(trimmed) {
                if !mac.is_empty() {
                    current_mac = mac;
                }
            }
            if let Some(ip) = Self::extract_ip_from_line(trimmed) {
                current_ips.push(ip);
            }
        }

        if !current_name.is_empty() && is_up {
            let link_type = Self::detect_link_type(&current_name, is_loopback);
            let is_virtual = Self::is_virtual_interface(&current_name);
            interfaces.push(NetworkInterface {
                name: current_name,
                mac_address: current_mac,
                ips: current_ips,
                is_loopback,
                is_virtual,
                link_type,
            });
        }

        interfaces
    }

    fn extract_mac_from_line(line: &str) -> Option<String> {
        let re = regex::Regex::new(r"([0-9a-fA-F]{2}:[0-9a-fA-F]{2}:[0-9a-fA-F]{2}:[0-9a-fA-F]{2}:[0-9a-fA-F]{2}:[0-9a-fA-F]{2})").ok()?;
        re.find(line).map(|m| m.as_str().to_string())
    }

    fn extract_ip_from_line(line: &str) -> Option<IpAddr> {
        if !line.starts_with("inet ") && !line.starts_with("inet6 ") {
            return None;
        }
        for part in line.split_whitespace() {
            let clean = part.trim_end_matches('%');
            let clean = clean.split('%').next().unwrap_or(clean);
            if let Ok(ip) = clean.parse::<IpAddr>() {
                if !ip.is_loopback() {
                    return Some(ip);
                }
            }
        }
        None
    }

    fn detect_link_type(name: &str, is_loopback: bool) -> LinkType {
        if is_loopback {
            return LinkType::Virtual;
        }
        let lower = name.to_lowercase();
        if lower.starts_with("en") && !lower.contains("bridge") && !lower.contains("utun") {
            LinkType::Wired
        } else if lower.starts_with("wi") || lower.starts_with("en") && lower.contains("bridge") {
            LinkType::Wifi
        } else if lower.starts_with("lo") || lower.contains("bridge") || lower.contains("utun") || lower.contains("awdl") || lower.contains("llw") || lower.contains("vnic") || lower.contains("vmnet") || lower.contains("veth") || lower.contains("docker") || lower.contains("vnic") || lower.contains("tun") || lower.contains("tap") {
            LinkType::Virtual
        } else {
            LinkType::Unknown
        }
    }

    fn is_virtual_interface(name: &str) -> bool {
        let lower = name.to_lowercase();
        lower.starts_with("lo")
            || lower.starts_with("bridge")
            || lower.starts_with("utun")
            || lower.starts_with("awdl")
            || lower.starts_with("llw")
            || lower.starts_with("vmnet")
            || lower.starts_with("vnic")
            || lower.starts_with("veth")
            || lower.starts_with("docker")
            || lower.starts_with("tun")
            || lower.starts_with("tap")
    }

    #[cfg(target_os = "windows")]
    fn collect_interfaces_windows() -> Vec<NetworkInterface> {
        Vec::new()
    }

    pub fn get_candidate_addrs(&self, port: u16) -> Vec<swiftsend_proto::signaling::Candidate> {
        let mut candidates = Vec::new();
        let mut seen = std::collections::HashSet::new();

        let mut sorted_ifaces: Vec<&NetworkInterface> = self.interfaces
            .iter()
            .filter(|iface| !iface.is_loopback && !iface.is_virtual)
            .collect();
        sorted_ifaces.sort_by(|a, b| b.link_type.cmp(&a.link_type));

        for iface in &sorted_ifaces {
            for ip in &iface.ips {
                if seen.insert(*ip) {
                    candidates.push(swiftsend_proto::signaling::Candidate {
                        ip: ip.to_string(),
                        port: port as u32,
                        network_type: match iface.link_type {
                            LinkType::Wired => "wired".into(),
                            LinkType::Wifi => "wifi".into(),
                            _ => "other".into(),
                        },
                        priority: match iface.link_type {
                            LinkType::Wired => 100,
                            LinkType::Wifi => 50,
                            _ => 10,
                        },
                    });
                }
            }
        }
        candidates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_link_type() {
        assert_eq!(DeviceInfo::detect_link_type("en0", false), LinkType::Wired);
        assert_eq!(DeviceInfo::detect_link_type("lo0", true), LinkType::Virtual);
        assert_eq!(DeviceInfo::detect_link_type("utun0", false), LinkType::Virtual);
        assert_eq!(DeviceInfo::detect_link_type("bridge0", false), LinkType::Virtual);
    }

    #[test]
    fn test_is_virtual_interface() {
        assert!(DeviceInfo::is_virtual_interface("lo0"));
        assert!(DeviceInfo::is_virtual_interface("utun3"));
        assert!(DeviceInfo::is_virtual_interface("bridge100"));
        assert!(!DeviceInfo::is_virtual_interface("en0"));
    }

    #[test]
    fn test_parse_ifconfig_sample() {
        let sample = r#"lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384
	inet 127.0.0.1 netmask 0xff000000
	inet6 ::1 prefixlen 128
	ether 00:00:00:00:00:00
en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
	ether a1:b2:c3:d4:e5:f6
	inet6 fe80::1%en0 prefixlen 64 scopeid 0x4
	inet 192.168.1.100 netmask 0xffffff00 broadcast 192.168.1.255
	status: active
en1: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
	ether b2:c3:d4:e5:f6:a7
	inet 10.0.0.50 netmask 0xffffff00 broadcast 10.0.0.255
"#;
        let interfaces = DeviceInfo::parse_ifconfig(sample);
        assert!(interfaces.iter().any(|i| i.name == "lo0" && i.is_loopback));
        assert!(interfaces.iter().any(|i| i.name == "en0" && !i.is_loopback && i.link_type == LinkType::Wired));
        let en0 = interfaces.iter().find(|i| i.name == "en0").unwrap();
        assert_eq!(en0.mac_address, "a1:b2:c3:d4:e5:f6");
        assert!(en0.ips.contains(&"192.168.1.100".parse::<IpAddr>().unwrap()));
    }

    #[test]
    fn test_select_primary_mac_prefers_wired() {
        let interfaces = vec![
            NetworkInterface {
                name: "en1".into(),
                mac_address: "bb:bb:bb:bb:bb:bb".into(),
                ips: vec!["10.0.0.50".parse().unwrap()],
                is_loopback: false,
                is_virtual: false,
                link_type: LinkType::Wifi,
            },
            NetworkInterface {
                name: "en0".into(),
                mac_address: "aa:aa:aa:aa:aa:aa".into(),
                ips: vec!["192.168.1.100".parse().unwrap()],
                is_loopback: false,
                is_virtual: false,
                link_type: LinkType::Wired,
            },
        ];
        let mac = DeviceInfo::select_primary_mac(&interfaces).unwrap();
        assert_eq!(mac, "aa:aa:aa:aa:aa:aa");
    }
}
