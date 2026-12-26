use crate::Result;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

pub fn token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| "Random source unavailable")?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
pub fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn equal(a: &str, b: &str) -> bool {
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}
pub struct Access {
    owner: String,
    pair: Option<(String, Instant, u8)>,
    sessions: Vec<(String, Instant)>,
}
impl Access {
    pub fn new(owner: String) -> Self {
        Self {
            owner,
            pair: None,
            sessions: vec![],
        }
    }
    pub fn owner(&self, header: &str) -> bool {
        header
            .strip_prefix("Bearer ")
            .is_some_and(|t| t.len() == 64 && equal(&digest(t), &self.owner))
    }
    pub fn issue(&mut self) -> Result<String> {
        let code = token()?[..16].to_string();
        self.pair = Some((digest(&code), Instant::now(), 5));
        Ok(code)
    }
    pub fn login(&mut self, code: &str) -> Result<String> {
        let Some((hash, start, tries)) = &mut self.pair else {
            return Err("Get a new pairing code".into());
        };
        if start.elapsed() > Duration::from_secs(180) || *tries == 0 {
            return Err("Pairing code expired".into());
        }
        *tries -= 1;
        if !equal(hash, &digest(code.trim())) {
            return Err("Incorrect pairing code".into());
        }
        self.pair = None;
        let cookie = token()?;
        if self.sessions.len() == 6 {
            self.sessions.remove(0);
        }
        self.sessions.push((digest(&cookie), Instant::now()));
        Ok(cookie)
    }
    pub fn session(&self, cookie: &str) -> bool {
        cookie
            .split(';')
            .filter_map(|s| s.trim().strip_prefix("tsuku="))
            .any(|v| {
                self.sessions.iter().any(|(h, start)| {
                    start.elapsed() < Duration::from_secs(43200) && equal(&digest(v), h)
                })
            })
    }
    pub fn logout(&mut self, cookie: &str) {
        for v in cookie
            .split(';')
            .filter_map(|s| s.trim().strip_prefix("tsuku="))
        {
            self.sessions.retain(|(h, _)| !equal(h, &digest(v)));
        }
    }
    pub fn revoke(&mut self) {
        self.pair = None;
        self.sessions.clear();
    }
}
