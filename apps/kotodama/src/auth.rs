use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

pub fn random() -> String {
    let mut b = [0u8; 32];
    getrandom::getrandom(&mut b).expect("Windows RNG");
    format!("{:x}", Sha256::digest(b))
}
fn eq(a: &str, b: &str) -> bool {
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}
pub struct Auth {
    clients: Vec<(String, String)>,
    code: Option<(String, Instant, u8)>,
    sessions: VecDeque<(String, Instant)>,
}
impl Auth {
    pub fn load() -> std::io::Result<Self> {
        let mut clients = vec![];
        for name in std::iter::once("owner").chain(
            crate::queue::SOURCES
                .iter()
                .copied()
                .filter(|s| *s != "Desk"),
        ) {
            let path = format!(".local/{}.token", name.to_lowercase().replace(' ', "-"));
            let key = fs::read_to_string(path)?;
            if key.trim().len() != 64 {
                return Err(std::io::Error::other("Invalid token"));
            }
            clients.push((name.into(), key.trim().to_owned()));
        }
        Ok(Self {
            clients,
            code: None,
            sessions: VecDeque::new(),
        })
    }
    pub fn identity(&self, header: &str, cookie: &str) -> Option<String> {
        if let Some(k) = header.strip_prefix("Bearer ") {
            return self
                .clients
                .iter()
                .find(|(_, v)| eq(v, k))
                .map(|(n, _)| n.clone());
        }
        let key = cookie
            .split(';')
            .find_map(|s| s.trim().strip_prefix("__Host-koto="))?;
        self.sessions
            .iter()
            .any(|(s, t)| t.elapsed() < Duration::from_secs(43200) && eq(s, key))
            .then(|| "panel".to_string())
    }
    pub fn issue(&mut self) -> String {
        let code = random()[..12].to_string();
        self.code = Some((code.clone(), Instant::now(), 5));
        code
    }
    pub fn login(&mut self, code: &str) -> Option<String> {
        let (expected, at, n) = self.code.as_mut()?;
        if *n == 0 || at.elapsed() > Duration::from_secs(180) {
            return None;
        }
        *n -= 1;
        if !eq(expected, code.trim()) {
            return None;
        }
        self.code = None;
        if self.sessions.len() >= 12 {
            self.sessions.pop_front();
        }
        let id = random();
        self.sessions.push_back((id.clone(), Instant::now()));
        Some(id)
    }
    pub fn logout(&mut self, cookie: &str) {
        if let Some(key) = cookie
            .split(';')
            .find_map(|s| s.trim().strip_prefix("__Host-koto="))
        {
            self.sessions.retain(|(s, _)| !eq(s, key))
        }
    }
}
