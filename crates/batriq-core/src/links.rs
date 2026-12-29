//! Which addresses the app would open for a member: public https pages only, never this computer or its network.
use std::net::{IpAddr, Ipv4Addr};
use url::{Host, Url};

/// IPv6: only the global range, and not the forms that carry an IPv4 address inside.
pub fn is_public(ip: IpAddr) -> bool {
    const NOT: [([u8; 4], u32); 10] = [
        ([0, 0, 0, 0], 8),
        ([10, 0, 0, 0], 8),
        ([100, 64, 0, 0], 10),
        ([127, 0, 0, 0], 8),
        ([169, 254, 0, 0], 16),
        ([172, 16, 0, 0], 12),
        ([192, 0, 0, 0], 24),
        ([192, 168, 0, 0], 16),
        ([198, 18, 0, 0], 15),
        ([224, 0, 0, 0], 3),
    ];
    match ip {
        IpAddr::V4(ip) => {
            !NOT.iter().any(|(net, n)| (u32::from(ip) ^ u32::from(Ipv4Addr::from(*net))) >> (32 - n) == 0)
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            matches!(s[0] >> 12, 2 | 3) && s[0] != 0x2002 && (s[0], s[1]) != (0x2001, 0)
        }
    }
}
/// The address as it is kept, or None when it is not one we would open.
pub fn clean_url(text: &str) -> Option<String> {
    let mut u = Url::parse(crate::text::trim(text)).ok()?;
    let known = u.scheme() == "https" && u.username().is_empty() && u.password().is_none() && u.port().is_none();
    if !known || u.as_str().encode_utf16().count() > 500 {
        return None;
    }
    match u.host()? {
        Host::Domain(d) if d.contains('.') => {}
        Host::Ipv4(ip) if is_public(ip.into()) => {}
        _ => return None,
    }
    u.set_fragment(None);
    let ours = |k: &str| {
        let k = k.to_lowercase();
        !["utm_", "fbclid", "gclid"].iter().any(|p| k.starts_with(p))
    };
    let all: Vec<(String, String)> = u.query_pairs().into_owned().collect();
    let kept: Vec<_> = all.iter().filter(|(k, _)| ours(k)).collect();
    if kept.len() < all.len() {
        if kept.is_empty() {
            u.set_query(None);
        } else {
            u.query_pairs_mut().clear().extend_pairs(kept);
        }
    }
    Some(u.into())
}

/// What is left of the sources after each was opened, with its site and the time, and how many of them do not work.
pub fn opened(names: &[String], l: Vec<crate::model::Fact>) -> (Vec<crate::model::Fact>, usize) {
    let (at, all) = (crate::when::now(), l.len());
    let alive = l.into_iter().enumerate().filter(|(_, f)| f.state != "dead");
    let found: Vec<_> = alive
        .map(|(i, f)| {
            let host = f.url.split_once("://").map_or("", |x| x.1).split(['/', '?', '#', ':']).next().unwrap_or("");
            crate::model::Fact {
                site: host.strip_prefix("www.").unwrap_or(host).to_string(),
                title: if f.title.is_empty() { names.get(i).cloned().unwrap_or_default() } else { f.title },
                quote: String::new(),
                at: at.clone(),
                ..f
            }
        })
        .collect();
    let dead = all - found.len();
    (found, dead)
}
