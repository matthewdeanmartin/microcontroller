use crate::{
    state::{clock, now, year, Bill},
    Result,
};
use miniframework::fetch::{Fetch, Outgoing};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

// Prices in nanodollars. Keep the meter outside both model context and journal rotation.
pub const MODELS: [&str; 3] = [
    "google/gemma-4-26b-a4b-it",
    "google/gemma-4-31b-it",
    "mistralai/mistral-small-3.2-24b-instruct",
];
pub const YEAR: u64 = 1_000_000_000;
pub const RUN: u64 = 10_000_000;
pub const URL: &str = "https://openrouter.ai/api/v1/chat/completions";
pub struct Router {
    pub key: String,
    pub meter: Bill,
    pub locked: bool,
    file: std::path::PathBuf,
    public: Box<dyn Fetch>,
    credentials: Option<Box<dyn miniframework::kv::Kv>>,
    pub persistent: bool,
}
fn read(path: &Path) -> Option<Bill> {
    let b = fs::read(path).ok()?;
    if b.get(..32)? != &Sha256::digest(&b[32..])[..] {
        return None;
    }
    serde_json::from_slice(&b[32..]).ok()
}
fn valid_key(k: &str) -> bool {
    k.starts_with("sk-or-")
        && k.len() > 6
        && k.len() <= 240
        && k.bytes().all(|c| c.is_ascii_graphic())
}
pub fn valid_voice_host(host: &str) -> bool {
    host == "kotodama.local"
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|ip| ip.is_private())
}
impl Router {
    pub fn open(dir: &Path, public: Box<dyn Fetch>) -> Self {
        let file = dir.join("meter");
        let bill = read(&file);
        let locked = bill.is_none() && file.try_exists().unwrap_or(true);
        Self {
            file,
            key: String::new(),
            credentials: None,
            persistent: false,
            meter: bill.unwrap_or_default(),
            locked,
            public,
        }
    }
    pub fn with_credentials(mut self, store: Box<dyn miniframework::kv::Kv>) -> Self {
        // The credential never belongs to the serializable runtime state.
        if let Some(key) = store
            .get("provider")
            .and_then(|b| String::from_utf8(b).ok())
            .filter(|k| valid_key(k))
        {
            self.key = key;
            self.persistent = true;
        }
        self.credentials = Some(store);
        self
    }
    pub fn set_voice_key(&self, key: &str, host: &str) -> Result<()> {
        let store = self
            .credentials
            .as_ref()
            .ok_or("Credential storage unavailable")?;
        if key.is_empty() {
            store
                .remove("voice")
                .map_err(|_| "Could not remove voice key")?;
        } else {
            if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("Expected a Kotodama application key".into());
            }
            if !valid_voice_host(host) {
                return Err("Expected Kotodama's private IPv4 address or kotodama.local".into());
            }
            let record = format!("{host} {key}");
            store
                .set("voice", record.as_bytes())
                .map_err(|_| "Could not store voice key")?;
        }
        let saved = self.voice_key();
        if (!key.is_empty() && saved != Some((host.to_owned(), key.to_owned())))
            || (key.is_empty() && saved.is_some())
        {
            return Err("Voice key verification failed".into());
        }
        Ok(())
    }
    pub fn voice_key(&self) -> Option<(String, String)> {
        let record = String::from_utf8(self.credentials.as_ref()?.get("voice")?).ok()?;
        let (host, key) = record.split_once(' ')?;
        (valid_voice_host(host) && key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit()))
            .then(|| (host.to_owned(), key.to_owned()))
    }
    pub fn configure(&mut self, key: &str, persist: bool) -> Result<()> {
        if !key.is_empty() && !valid_key(key) {
            return Err("Invalid OpenRouter key".into());
        }
        let keep = persist && !key.is_empty();
        if let Some(store) = &self.credentials {
            if keep {
                store
                    .set("provider", key.as_bytes())
                    .map_err(|_| "Cannot save provider key")?;
                if store.get("provider").as_deref() != Some(key.as_bytes()) {
                    return Err("Credential verification failed".into());
                }
            } else {
                store
                    .remove("provider")
                    .map_err(|_| "Cannot remove provider key")?;
                if store.get("provider").is_some() {
                    return Err("Provider key still present".into());
                }
            }
        } else if keep {
            return Err("Persistent key storage unavailable".into());
        }
        self.key = key.into();
        self.persistent = keep;
        Ok(())
    }
    fn save(&mut self) -> Result<()> {
        self.locked = true;
        let bytes = serde_json::to_vec(&self.meter).map_err(|_| "Meter encoding")?;
        let mut f = fs::File::create(&self.file).map_err(|_| "Cannot open meter")?;
        f.write_all(&Sha256::digest(&bytes))
            .and_then(|_| f.write_all(&bytes))
            .and_then(|_| f.sync_all())
            .map_err(|_| "Cannot record spend")?;
        drop(f);
        if read(&self.file).is_none() {
            return Err("Meter verification failed".into());
        }
        self.locked = false;
        Ok(())
    }
    pub fn complete(
        &mut self,
        model: &str,
        messages: Value,
        action: bool,
        spent: &mut u64,
    ) -> Result<String> {
        let t = now();
        clock(t)?;
        if self.locked || self.key.is_empty() {
            return Err("Cloud is locked. Local tools are available.".into());
        }
        if !MODELS.contains(&model) {
            return Err("Unapproved model".into());
        }
        let y = year(t);
        if self.meter.year > y {
            return Err("Check the board clock".into());
        }
        if self.meter.year < y {
            self.meter = Bill {
                year: y,
                ..Default::default()
            };
        }
        let mut request = json!({"model":model,"messages":messages,"reasoning":{"enabled":false},
          "provider":{"sort":"price","max_price":{"prompt":0.30,"completion":1.00,"request":0}},
          "max_tokens":320,"temperature":0.2});
        if action {
            request["response_format"] = json!({"type":"json_object"});
        }
        let body = serde_json::to_vec(&request).map_err(|_| "Bad request")?;
        if body.len() > 9500 {
            return Err("Context limit reached".into());
        }
        let reserve = (body.len() as u64 + 600) * 300 + 420_000;
        if reserve > YEAR.saturating_sub(self.meter.spent_nano)
            || reserve > RUN.saturating_sub(*spent)
        {
            return Err("Spending limit reached".into());
        }
        self.meter.spent_nano += reserve;
        self.meter.pending += 1;
        self.meter.calls += 1;
        *spent += reserve;
        self.save()?;
        let token = format!("Bearer {}", self.key);
        let res = self
            .public
            .send(&Outgoing {
                method: "POST",
                url: URL,
                headers: &[
                    ("Authorization", &token),
                    ("Content-Type", "application/json"),
                    ("Accept", "application/json"),
                ],
                body: &body,
                limit: 16384,
            })
            .map_err(|_| "Cloud unavailable. Reservation retained.")?;
        if res.status != 200 {
            return Err(format!(
                "Provider HTTP {}. Reservation retained.",
                res.status
            ));
        }
        let v: Value =
            serde_json::from_slice(&res.body).map_err(|_| "Invalid provider response")?;
        if let Some(c) = v["usage"]["cost"]
            .as_f64()
            .filter(|c| c.is_finite() && *c >= 0.0)
        {
            let charge = (c * 1e9).ceil() as u64;
            self.meter.spent_nano = (self.meter.spent_nano - reserve).saturating_add(charge);
            *spent = (*spent - reserve).saturating_add(charge);
            self.meter.pending -= 1;
            self.save()?;
            if charge > reserve {
                self.key.clear();
                self.configure("", false)?;
                return Err("Unexpected provider charge. Cloud disabled.".into());
            }
        } else {
            self.key.clear();
            self.configure("", false)?;
            return Err("Unpriced response. Cloud disabled, reservation retained.".into());
        }
        let choice = &v["choices"][0];
        if choice["finish_reason"] != "stop" {
            return Err("Incomplete model response".into());
        }
        choice["message"]["content"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= 2400)
            .map(str::to_owned)
            .ok_or("No usable model answer".into())
    }
}
