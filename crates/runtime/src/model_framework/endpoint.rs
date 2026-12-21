use super::{Error, invalid};
use reqwest::{
    Client, Url,
    dns::{Addrs, Name, Resolve, Resolving},
};
use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::Arc,
    time::Duration,
};

pub(super) struct Endpoint {
    base: Url,
    pub client: Client,
}

impl Endpoint {
    pub fn new(raw: &str, loopback: bool) -> Result<Self, Error> {
        let mut base = Url::parse(raw).map_err(|_| invalid("invalid provider endpoint"))?;
        if !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || !matches!(base.scheme(), "http" | "https")
        {
            return Err(invalid(
                "endpoint must be an HTTP URL without credentials, query or fragment",
            ));
        }
        let host = base
            .host_str()
            .ok_or_else(|| invalid("endpoint needs a host"))?;
        let address = host.trim_matches(['[', ']']).parse::<IpAddr>().ok();
        if loopback {
            if !address.is_some_and(|ip| ip.is_loopback()) {
                return Err(invalid(
                    "local endpoints require a literal loopback address",
                ));
            }
        } else if base.scheme() != "https" || address.is_some_and(|ip| !public(ip)) {
            return Err(invalid(
                "remote endpoints require HTTPS and public addresses",
            ));
        }
        let path = base.path().trim_end_matches('/').to_owned();
        base.set_path(&format!("{path}/"));
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(10))
            .dns_resolver(Arc::new(PublicDns))
            .build()
            .map_err(|_| invalid("could not initialize model HTTP transport"))?;
        Ok(Self { base, client })
    }

    pub fn url(&self, suffix: &str) -> Url {
        self.base
            .join(suffix)
            .expect("static relative provider route")
    }

    pub fn origin(&self) -> String {
        self.base.origin().ascii_serialization()
    }

    pub fn tls(&self) -> bool {
        self.base.scheme() == "https"
    }
}

// Feed the checked addresses directly to the connector. A separate preflight
// lookup followed by the normal resolver would leave a rebinding window.
struct PublicDns;

impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses: Vec<_> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            if addresses.is_empty()
                || addresses.len() > 32
                || addresses.iter().any(|a| !public(a.ip()))
            {
                return Err(io::Error::other("provider DNS returned a blocked address").into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or_else(|| public_v6(ip), public_v4),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !matches!(
        (a, b, c),
        (0 | 10 | 127 | 224..=255, _, _)
            | (100, 64..=127, _)
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (192, 168, _)
            | (198, 18 | 19, _)
            | (198, 51, 100)
            | (203, 0, 113)
    )
}

fn public_v6(ip: Ipv6Addr) -> bool {
    let [a, b, _, _, _, _, _, _] = ip.segments();
    // Public global unicast only, excluding transition and special ranges.
    (0x2000..=0x3fff).contains(&a)
        && !matches!((a, b), (0x2001, 0..=0x01ff | 0x0db8) | (0x2002 | 0x3fff, _))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_private_metadata_and_transition_addresses() {
        for ip in [
            "127.0.0.1",
            "100.100.100.200",
            "169.254.169.254",
            "192.0.2.1",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fd00::1",
            "2002:7f00:1::1",
            "64:ff9b::7f00:1",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        assert!(public("8.8.8.8".parse().unwrap()));
        assert!(public("2606:4700::1111".parse().unwrap()));
    }
}
