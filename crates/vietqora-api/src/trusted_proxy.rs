#![forbid(unsafe_code)]

//! Phân tích và kiểm tra dải IP / CIDR tin cậy cho `TRUSTED_PROXY_IPS` (IPv4 & IPv6).

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustedProxyNet {
    V4 { network: u32, prefix: u8 },
    V6 { network: u128, prefix: u8 },
}

impl TrustedProxyNet {
    /// Chấp nhận IP đơn lẻ (`127.0.0.1`, `::1`) hoặc CIDR (`172.16.0.0/12`, `fd00::/8`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("địa chỉ proxy không được rỗng".to_owned());
        }
        let Some((ip_part, prefix_part)) = trimmed.split_once('/') else {
            let ip: IpAddr = trimmed.parse().map_err(|e| format!("{e}"))?;
            return Ok(Self::from(ip));
        };
        let ip: IpAddr = ip_part.trim().parse().map_err(|e| format!("{e}"))?;
        let prefix: u8 = prefix_part
            .trim()
            .parse()
            .map_err(|_| format!("prefix CIDR `{prefix_part}` không hợp lệ"))?;
        match ip {
            IpAddr::V4(v4) if prefix <= 32 => {
                let mask = ipv4_mask(prefix);
                Ok(Self::V4 {
                    network: u32::from(v4) & mask,
                    prefix,
                })
            }
            IpAddr::V6(v6) if prefix <= 128 => {
                let mask = ipv6_mask(prefix);
                Ok(Self::V6 {
                    network: u128::from(v6) & mask,
                    prefix,
                })
            }
            IpAddr::V4(_) => Err(format!("prefix IPv4 `/{prefix}` vượt quá 32")),
            IpAddr::V6(_) => Err(format!("prefix IPv6 `/{prefix}` vượt quá 128")),
        }
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match (*self, ip) {
            (Self::V4 { network, prefix }, IpAddr::V4(v4)) => {
                (u32::from(v4) & ipv4_mask(prefix)) == network
            }
            (Self::V6 { network, prefix }, IpAddr::V6(v6)) => {
                (u128::from(v6) & ipv6_mask(prefix)) == network
            }
            _ => false,
        }
    }
}

impl From<IpAddr> for TrustedProxyNet {
    fn from(ip: IpAddr) -> Self {
        match ip {
            IpAddr::V4(v4) => Self::V4 {
                network: u32::from(v4),
                prefix: 32,
            },
            IpAddr::V6(v6) => Self::V6 {
                network: u128::from(v6),
                prefix: 128,
            },
        }
    }
}

impl fmt::Display for TrustedProxyNet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::V4 { network, prefix } => write!(f, "{}/{prefix}", Ipv4Addr::from(network)),
            Self::V6 { network, prefix } => write!(f, "{}/{prefix}", Ipv6Addr::from(network)),
        }
    }
}

pub fn is_trusted_proxy(proxies: &[TrustedProxyNet], peer: IpAddr) -> bool {
    proxies.iter().any(|net| net.contains(peer))
}

fn ipv4_mask(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else {
        !0u32 << (32 - prefix)
    }
}

fn ipv6_mask(prefix: u8) -> u128 {
    if prefix == 0 {
        0
    } else {
        !0u128 << (128 - prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_ips_and_ipv4_ipv6_cidrs() {
        let docker = TrustedProxyNet::parse("172.16.0.0/12").unwrap();
        assert!(docker.contains(IpAddr::V4(Ipv4Addr::new(172, 16, 0, 1))));
        assert!(docker.contains(IpAddr::V4(Ipv4Addr::new(172, 31, 255, 254))));
        assert!(!docker.contains(IpAddr::V4(Ipv4Addr::new(172, 15, 255, 255))));
        assert!(!docker.contains(IpAddr::V4(Ipv4Addr::new(172, 32, 0, 1))));

        let single = TrustedProxyNet::parse("127.0.0.1").unwrap();
        assert!(single.contains(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(!single.contains(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2))));

        let v6 = TrustedProxyNet::parse("fd00::/8").unwrap();
        assert!(v6.contains("fd12:3456::1".parse().unwrap()));
        assert!(!v6.contains("fe80::1".parse().unwrap()));
        assert!(!v6.contains(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    }

    #[test]
    fn rejects_invalid_prefixes_and_handles_zero_mask_without_overflow() {
        assert!(TrustedProxyNet::parse("172.16.0.0/33").is_err());
        assert!(TrustedProxyNet::parse("fd00::/129").is_err());
        assert!(TrustedProxyNet::parse("not-an-ip").is_err());
        let all_v4 = TrustedProxyNet::parse("0.0.0.0/0").unwrap();
        assert!(all_v4.contains(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9))));
    }
}
