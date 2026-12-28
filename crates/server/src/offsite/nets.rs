//! 送信前に許可する私設網の既定値。

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const DEFAULT_IPV4: (Ipv4Addr, u8) = (Ipv4Addr::new(100, 64, 0, 0), 10);
pub const DEFAULT_IPV6: (Ipv6Addr, u8) = (Ipv6Addr::new(0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 0), 48);

pub fn contains_default(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(value) => cidr_v4(value.octets(), DEFAULT_IPV4.0.octets(), DEFAULT_IPV4.1),
        IpAddr::V6(value) => cidr_v6(value.octets(), DEFAULT_IPV6.0.octets(), DEFAULT_IPV6.1),
    }
}

fn cidr_v4(value: [u8; 4], network: [u8; 4], prefix: u8) -> bool {
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    (u32::from_be_bytes(value) & mask) == (u32::from_be_bytes(network) & mask)
}

fn cidr_v6(value: [u8; 16], network: [u8; 16], prefix: u8) -> bool {
    let full = usize::from(prefix / 8);
    let remainder = prefix % 8;
    value[..full] == network[..full]
        && (remainder == 0
            || (value[full] >> (8 - remainder)) == (network[full] >> (8 - remainder)))
}
