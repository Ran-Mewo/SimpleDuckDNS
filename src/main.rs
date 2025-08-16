#![cfg_attr(windows, windows_subsystem = "windows")]
use anyhow::{Context, Result};
use pico_args::Arguments;
use reqwest::blocking::Client;
use std::env;
use std::net::IpAddr;
use std::time::Duration;

#[derive(Debug, Clone)]
struct Config {
    token: String,
    domain: String,
}

impl Config {
    fn from_args() -> Result<Self> {
        let mut args = Arguments::from_env();

        if args.contains("--help") || args.contains("-h") {
            print_help();
            std::process::exit(0);
        }

        let token = args
            .opt_value_from_str("--token")?
            .or_else(|| env::var("DUCKDNS_TOKEN").ok())
            .context("DuckDNS token is required. Use --token or DUCKDNS_TOKEN env var")?;

        let domain = args
            .opt_value_from_str("--domain")?
            .or_else(|| env::var("DUCKDNS_DOMAIN").ok())
            .context("DuckDNS domain is required. Use --domain or DUCKDNS_DOMAIN env var")?;

        Ok(Config { token, domain })
    }
}

fn print_help() {
    println!("SimpleDuckDNS - DuckDNS updater");
    println!("USAGE: SimpleDuckDNS --token <TOKEN> --domain <DOMAIN>");
    println!("OPTIONS:");
    println!("  --token <TOKEN>     DuckDNS token (or set DUCKDNS_TOKEN env var)");
    println!("  --domain <DOMAIN>   DuckDNS domain (or set DUCKDNS_DOMAIN env var)");
    println!("  -h, --help          Print this help message");
}

fn get_public_ip() -> Result<IpAddr> {
    use std::net::{Ipv4Addr, SocketAddr, UdpSocket};

    // Query OpenDNS resolvers directly (resolver1 + resolver2)
    let servers = [
        SocketAddr::from((Ipv4Addr::new(208, 67, 222, 222), 53)), // resolver1.opendns.com
        SocketAddr::from((Ipv4Addr::new(208, 67, 220, 220), 53)), // resolver2.opendns.com
    ];

    let sock = UdpSocket::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))
        .context("bind udp")?;
    let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(2)));

    // Encode QNAME for "myip.opendns.com"
    fn encode_qname(name: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(name.len() + 2);
        for label in name.split('.') {
            out.push(label.len() as u8);
            out.extend_from_slice(label.as_bytes());
        }
        out.push(0);
        out
    }

    let qname = encode_qname("myip.opendns.com");
    let mut packet = Vec::with_capacity(12 + qname.len() + 4);
    packet.extend_from_slice(&0x1234u16.to_be_bytes()); // ID
    packet.extend_from_slice(&0x0100u16.to_be_bytes()); // standard query, RD
    packet.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    packet.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT
    packet.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    packet.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT
    packet.extend_from_slice(&qname);
    packet.extend_from_slice(&1u16.to_be_bytes()); // QTYPE=A
    packet.extend_from_slice(&1u16.to_be_bytes()); // QCLASS=IN

    let mut buf = [0u8; 512];
    for server in servers.iter() {
        if sock.send_to(&packet, server).is_err() { continue; }
        if let Ok((n, _src)) = sock.recv_from(&mut buf) {
            let resp = &buf[..n];
            if let Some(ip) = parse_a_answer(resp) { return Ok(ip); }
        }
    }

    anyhow::bail!("no A record in DNS response")
}

fn parse_a_answer(resp: &[u8]) -> Option<IpAddr> {
    if resp.len() < 12 { return None; }
    // header counts
    let qd = u16::from_be_bytes([resp[4], resp[5]]) as usize;
    let an = u16::from_be_bytes([resp[6], resp[7]]) as usize;
    let mut i = 12usize;
    // skip questions
    for _ in 0..qd {
        while i < resp.len() && resp[i] != 0 { i += 1 + resp[i] as usize; }
        i += 1; // zero
        i += 4; // qtype+qclass
    }
    // answers
    for _ in 0..an {
        if i >= resp.len() { return None; }
        // NAME (pointer or labels)
        if resp[i] & 0xC0 == 0xC0 { i += 2; } else { while i < resp.len() && resp[i] != 0 { i += 1 + resp[i] as usize; } i += 1; }
        if i + 10 > resp.len() { return None; }
        let rtype = u16::from_be_bytes([resp[i], resp[i+1]]); i += 2;
        i += 2; // class
        i += 4; // ttl
        let rdlen = u16::from_be_bytes([resp[i], resp[i+1]]) as usize; i += 2;
        if rtype == 1 && rdlen == 4 && i + 4 <= resp.len() { // A
            return Some(IpAddr::from([resp[i], resp[i+1], resp[i+2], resp[i+3]]));
        }
        i += rdlen;
    }
    None
}

fn update_duckdns(token: &str, domain: &str, ip: IpAddr) -> Result<()> {
    let url = format!("https://www.duckdns.org/update?domains={}&token={}&ip={}", domain, token, ip);
    let response = Client::new()
        .get(&url)
        .send()
        .context("Failed to send DuckDNS update request")?;

    let body = response.text().context("Failed to read DuckDNS response")?;
    if body.trim() == "OK" {
        Ok(())
    } else {
        anyhow::bail!("DuckDNS update failed: {}", body);
    }
}

fn main() -> Result<()> {
    let config = Config::from_args()?;
    if let Ok(ip) = get_public_ip() {
        if let Err(e) = update_duckdns(&config.token, &config.domain, ip) {
            eprintln!("Update failed: {}", e);
        }
    } else if let Err(e) = update_duckdns(&config.token, &config.domain, IpAddr::from([0,0,0,0])) {
        // Optional: if IP lookup fails, let DuckDNS auto-detect IP by leaving ip empty
        eprintln!("Failed to get IP: {}", e);
    }
    Ok(())
}