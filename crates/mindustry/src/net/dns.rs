// Source: Arc/extensions/arcnet/src/arc/net/dns/ArcDns.java
// Source: Arc/extensions/arcnet/src/arc/net/dns/SRVRecord.java
// Source: Arc/extensions/arcnet/src/arc/net/dns/ResolvConfNameserverProvider.java
// Source: Arc/extensions/arcnet/src/arc/net/dns/WellKnownNameserverProvider.java
// Source: core/src/mindustry/net/ArcNetProvider.java
use crate::{
    arc::math::Rand,
    io::data::{Reads, Writes},
    net::{Host, arc_net_provider::ping_host},
};
use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    time::Duration,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SrvRecord {
    pub ttl: u32,
    pub priority: u16,
    pub weight: u16,
    pub port: u16,
    pub target: String,
}
#[derive(Clone, Debug)]
pub struct DnsResolver {
    pub nameservers: Vec<SocketAddr>,
}
impl DnsResolver {
    /// Platform native DNS replaces JNDI's Java-only system resolver adapter.
    pub fn system() -> io::Result<Self> {
        let mut nameservers = system_nameservers()?;
        if nameservers.is_empty() {
            nameservers.extend([
                SocketAddr::from(([1, 1, 1, 1], 53)),
                SocketAddr::from(([8, 8, 8, 8], 53)),
            ]);
        }
        Ok(Self { nameservers })
    }
    pub fn srv_records(&self, domain: &str) -> io::Result<Vec<SrvRecord>> {
        let mut error = None;
        for &server in &self.nameservers {
            match get_srv_records(domain, server) {
                Ok(records) => return Ok(records),
                Err(failure) => error = Some(failure),
            }
        }
        Err(error.unwrap_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "No DNS nameservers configured")
        }))
    }
}
pub fn get_srv_records(domain: &str, nameserver: SocketAddr) -> io::Result<Vec<SrvRecord>> {
    let socket = UdpSocket::bind(SocketAddr::new(
        if nameserver.is_ipv4() {
            Ipv4Addr::UNSPECIFIED.into()
        } else {
            std::net::Ipv6Addr::UNSPECIFIED.into()
        },
        0,
    ))?;
    socket.set_read_timeout(Some(Duration::from_secs(2)))?;
    let id = Rand::default().next_int_bound(i16::MAX as i32) as u16;
    let query = srv_query(domain, id)?;
    socket.send_to(&query, nameserver)?;
    let mut response = [0; 512];
    let (length, _) = socket.recv_from(&mut response)?;
    read_srv_response(&response[..length], id)
}
pub fn srv_query(domain: &str, id: u16) -> io::Result<Vec<u8>> {
    let mut output = Writes::new(Vec::new());
    output.write_u16(id)?;
    output.write_u16(0x0100)?;
    output.write_u16(1)?;
    output.write_u16(0)?;
    output.write_u16(0)?;
    output.write_u16(0)?;
    for part in domain.split('.') {
        output.write_u8(part.encode_utf16().count() as u8)?;
        output.write_all(part.as_bytes())?;
    }
    output.write_u8(0)?;
    output.write_u16(33)?;
    output.write_u16(1)?;
    Ok(output.into_inner())
}
pub fn read_srv_response(bytes: &[u8], id: u16) -> io::Result<Vec<SrvRecord>> {
    let mut input = Reads::new(bytes);
    if input.read_u16()? != id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid response from DNS server",
        ));
    }
    input.read_u16()?;
    let questions = input.read_u16()?;
    let answers = input.read_u16()?;
    input.read_u16()?;
    input.read_u16()?;
    for _ in 0..questions {
        let start = input.position() as usize;
        let (_, end) = read_dns_name(bytes, start, bytes.len())?;
        input.read_bytes(end - start)?;
        input.read_u16()?;
        input.read_u16()?;
    }
    let mut records = Vec::new();
    for _ in 0..answers {
        let owner_start = input.position() as usize;
        let (_, owner_end) = read_dns_name(bytes, owner_start, bytes.len())?;
        input.read_bytes(owner_end - owner_start)?;
        let record_type = input.read_u16()?;
        input.read_u16()?;
        let ttl = input.read_i32()? as u32;
        let rdlength = input.read_u16()? as usize;
        let rdata_start = input.position() as usize;
        let rdata = input.read_bytes(rdlength)?;
        if record_type != 33 {
            continue;
        }
        let mut fields = Reads::new(rdata.as_slice());
        let priority = fields.read_u16()?;
        let weight = fields.read_u16()?;
        let port = fields.read_u16()?;
        let target_start = rdata_start + fields.position() as usize;
        let rdata_end = rdata_start + rdlength;
        let (target, target_end) = read_dns_name(bytes, target_start, rdata_end)?;
        if target_end != rdata_end {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SRV target does not consume RDATA",
            ));
        }
        fields.read_bytes(target_end - target_start)?;
        if target.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Empty SRV target",
            ));
        }
        records.push(SrvRecord {
            ttl,
            priority,
            weight,
            port,
            target,
        });
    }
    records.sort_by_key(|record| (record.priority, record.weight));
    Ok(records)
}

// RFC 1035 §4.1.4. The name's wire end and its expanded labels have
// different cursors when a pointer is present.
fn read_dns_name(bytes: &[u8], start: usize, limit: usize) -> io::Result<(String, usize)> {
    let mut cursor = start;
    let mut segment_limit = limit;
    let mut encoded_end = None;
    let mut name = String::new();
    let mut wire_length = 1; // Root label.

    loop {
        if cursor >= bytes.len() || cursor >= segment_limit {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Truncated DNS name",
            ));
        }
        let length = bytes[cursor];
        match length & 0xc0 {
            0x00 => {
                let length = length as usize;
                if length == 0 {
                    if encoded_end.is_none() {
                        encoded_end = Some(cursor + 1);
                    }
                    return Ok((name, encoded_end.unwrap()));
                }
                if cursor + 1 + length > bytes.len() || cursor + 1 + length > segment_limit {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Truncated DNS label",
                    ));
                }
                wire_length += 1 + length;
                if wire_length > 255 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "DNS name too long",
                    ));
                }
                if !name.is_empty() {
                    name.push('.');
                }
                for byte in &bytes[cursor + 1..cursor + 1 + length] {
                    name.push(char::from_u32(*byte as i8 as i32 as u16 as u32).unwrap());
                }
                cursor += 1 + length;
            }
            0xc0..=0xff => {
                if cursor + 2 > bytes.len() || cursor + 2 > segment_limit {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Truncated DNS compression pointer",
                    ));
                }
                let offset = (((length as usize) & 0x3f) << 8) | bytes[cursor + 1] as usize;
                if offset < 12 || offset >= cursor {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Invalid DNS compression pointer",
                    ));
                }
                encoded_end.get_or_insert(cursor + 2);
                segment_limit = cursor;
                cursor = offset;
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid DNS label type",
                ));
            }
        }
    }
}

/// Mindustry's default-port SRV behavior; both discovery probes remain real UDP.
pub fn ping_host_name(address: &str, port: u16, resolver: &DnsResolver) -> io::Result<Host> {
    let direct = first_address(address, port).and_then(ping_host);
    match direct {
        Ok(host) => Ok(host),
        Err(error) => {
            if port == crate::net::host::DEFAULT_PORT as u16 {
                if let Ok(records) = resolver.srv_records(&format!("_mindustry._tcp.{address}")) {
                    for record in records {
                        if let Ok(host) =
                            first_address(&record.target, record.port).and_then(ping_host)
                        {
                            return Ok(host);
                        }
                    }
                }
            }
            Err(error)
        }
    }
}
fn first_address(address: &str, port: u16) -> io::Result<SocketAddr> {
    (address, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("Unknown host {address}")))
}

#[cfg(windows)]
fn system_nameservers() -> io::Result<Vec<SocketAddr>> {
    use std::{
        ffi::{CStr, c_char, c_void},
        mem,
    };
    #[repr(C)]
    struct IpAddressString {
        value: [c_char; 16],
    }
    #[repr(C)]
    struct IpAddrString {
        next: *mut IpAddrString,
        address: IpAddressString,
        mask: IpAddressString,
        context: u32,
    }
    #[repr(C)]
    struct FixedInfo {
        hostname: [c_char; 132],
        domain: [c_char; 132],
        current_dns: *mut IpAddrString,
        dns: IpAddrString,
        node_type: u32,
        scope: [c_char; 260],
        routing: u32,
        proxy: u32,
        dns_enabled: u32,
    }
    #[link(name = "iphlpapi")]
    unsafe extern "system" {
        fn GetNetworkParams(info: *mut c_void, length: *mut u32) -> u32;
    }
    let mut length = 0;
    let result = unsafe { GetNetworkParams(std::ptr::null_mut(), &mut length) };
    if result != 111 {
        return Err(io::Error::from_raw_os_error(result as i32));
    }
    let mut storage = vec![0u64; (length as usize).div_ceil(mem::size_of::<u64>())];
    let result = unsafe { GetNetworkParams(storage.as_mut_ptr().cast(), &mut length) };
    if result != 0 {
        return Err(io::Error::from_raw_os_error(result as i32));
    }
    let info = unsafe { &*storage.as_ptr().cast::<FixedInfo>() };
    let mut entry: *const IpAddrString = &info.dns;
    let mut result = Vec::new();
    while !entry.is_null() {
        let server = unsafe { &*entry };
        let address = unsafe { CStr::from_ptr(server.address.value.as_ptr()) }
            .to_str()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if !address.is_empty() {
            result.push(SocketAddr::new(
                address
                    .parse::<IpAddr>()
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
                53,
            ));
        }
        entry = server.next;
    }
    Ok(result)
}
#[cfg(not(windows))]
fn system_nameservers() -> io::Result<Vec<SocketAddr>> {
    let config = std::fs::read_to_string("/etc/resolv.conf")?;
    let mut result = Vec::new();
    for line in config.lines() {
        let mut tokens = line.split_whitespace();
        if tokens.next() == Some("nameserver") {
            let address = tokens.next().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "nameserver missing address")
            })?;
            result.extend((address, 53).to_socket_addrs()?);
        }
    }
    Ok(result)
}
