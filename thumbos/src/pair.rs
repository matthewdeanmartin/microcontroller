//! Owner-approved browser devices. Only token digests persist, outside both file trees.
use crate::media::{headers, valid_key};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

pub const ROLES: [&str; 7] = [
    "matt",
    "matt-edit",
    "viewer",
    "sd",
    "sd-edit",
    "flash",
    "flash-edit",
];
const COOKIE: &str = "__Host-thumbos-device";
const WAIT: Duration = Duration::from_secs(300);

#[derive(Serialize, Deserialize)]
struct Record {
    hash: String,
    name: String,
    role: String,
    #[serde(default)]
    user: String,
}
impl Record {
    fn id(&self) -> &str {
        &self.hash[..16]
    }
    fn account(&self) -> &str {
        if self.user.is_empty() {
            default_user(&self.role)
        } else {
            &self.user
        }
    }
    fn safe(&self) -> Value {
        json!({"id":self.id(),"name":self.name,"role":self.role,"user":self.account()})
    }
}
fn default_user(role: &str) -> &'static str {
    if matches!(role, "matt" | "matt-edit") {
        "matt"
    } else {
        "guest"
    }
}
fn valid_grant(user: &str, role: &str) -> bool {
    ROLES.contains(&role)
        && (1..=32).contains(&user.len())
        && user
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        && (default_user(role) != "matt" || user == "matt")
}
struct Pending {
    record: Record,
    code: String,
    at: Instant,
}
pub struct Registry {
    dir: PathBuf,
    devices: Vec<Record>,
    waiting: Vec<Pending>,
}
fn good(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn field<'a>(raw: &'a str, name: &str) -> Option<&'a str> {
    raw.lines()
        .skip(1)
        .filter_map(|s| s.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
}
fn cookie(raw: &str) -> Option<&str> {
    field(raw, "Cookie")?
        .split(';')
        .filter_map(|s| s.trim().split_once('='))
        .find(|(k, v)| *k == COOKIE && good(v))
        .map(|(_, v)| v)
}
pub fn session(registry: &Mutex<Registry>, raw: &str) -> Option<String> {
    let digest = hash(cookie(raw)?);
    registry
        .lock()
        .ok()?
        .devices
        .iter()
        .find(|d| valid_key(&d.hash, &digest))
        .map(|d| d.role.clone())
}

impl Registry {
    pub fn open(dir: &Path) -> Self {
        let mut devices = vec![];
        if !dir.exists() {
            let _ = fs::create_dir(dir);
        }
        if let Ok(list) = fs::read_dir(dir) {
            for p in list.flatten().take(32) {
                if let Ok(bytes) = fs::read(p.path())
                    && let Ok(r) = serde_json::from_slice::<Record>(&bytes)
                    && good(&r.hash)
                    && valid_grant(r.account(), &r.role)
                    && p.file_name().to_str() == Some(r.id())
                {
                    devices.push(r)
                }
            }
        }
        Self {
            dir: dir.into(),
            devices,
            waiting: vec![],
        }
    }
    fn list(&self) -> Value {
        let pending: Vec<_> = self
            .waiting
            .iter()
            .map(|p| json!({"id":p.record.id(),"name":p.record.name,"code":p.code}))
            .collect();
        json!({"devices":self.devices.iter().map(Record::safe).collect::<Vec<_>>(),"pending":pending})
    }
    fn remove(&mut self, id: &str) -> bool {
        if let Some(i) = self.waiting.iter().position(|p| p.record.id() == id) {
            self.waiting.remove(i);
            return true;
        }
        if let Some(i) = self.devices.iter().position(|r| r.id() == id)
            && fs::remove_file(self.dir.join(id)).is_ok()
        {
            self.devices.remove(i);
            return true;
        }
        false
    }
    fn act(
        &mut self,
        route: &str,
        request: &Value,
        owner: bool,
        current: Option<&str>,
        random: impl Fn() -> u32,
    ) -> (&'static str, Value, String) {
        self.waiting.retain(|p| p.at.elapsed() < WAIT);
        let arg = |name: &str| request[name].as_str().unwrap_or("");
        let ok = |v| ("200 OK", v, String::new());
        let error = |s: &str| ("409 Conflict", json!({"error":s}), String::new());
        let denied = || {
            (
                "403 Forbidden",
                json!({"error":"Not authorized"}),
                String::new(),
            )
        };
        let key = arg("key");
        let id = arg("id");
        match route {
            "GET /devices" if owner => ok(self.list()),
            "GET /devices/me" => {
                if let Some(d) = self
                    .devices
                    .iter()
                    .find(|r| Some(r.hash.as_str()) == current)
                {
                    return ok(d.safe());
                }
                ok(json!({}))
            }
            "POST /devices/request" if good(key) => {
                let name = arg("name").trim();
                if name.is_empty() || name.len() > 48 || name.chars().any(char::is_control) {
                    return error("Choose a short device name");
                }
                let digest = hash(key);
                if self.devices.iter().any(|r| r.hash == digest) {
                    return error("Already paired");
                }
                if let Some(p) = self.waiting.iter().find(|p| p.record.hash == digest) {
                    return ok(json!({"code":p.code}));
                }
                if self.waiting.len() >= 8 || self.devices.len() >= 16 {
                    return error("Pairing list full");
                }
                let code = format!("{:08}", random() % 100000000);
                if self.waiting.iter().any(|p| p.code == code) {
                    return error("Try again");
                }
                self.waiting.push(Pending {
                    record: Record {
                        hash: digest,
                        name: name.into(),
                        role: String::new(),
                        user: String::new(),
                    },
                    code: code.clone(),
                    at: Instant::now(),
                });
                ok(json!({"code":code}))
            }
            "POST /devices/claim" if good(key) => {
                let digest = hash(key);
                if let Some(d) = self.devices.iter().find(|d| valid_key(&d.hash, &digest)) {
                    return (
                        "200 OK",
                        d.safe(),
                        format!(
                            "Set-Cookie: {COOKIE}={key}; Secure; HttpOnly; Path=/; SameSite=Strict; Max-Age=15552000\r\n"
                        ),
                    );
                }
                if self.waiting.iter().any(|p| p.record.hash == digest) {
                    return ("202 Accepted", json!({"pending":true}), String::new());
                }
                error("Request expired or declined")
            }
            "POST /devices/approve" if owner => {
                let role = arg("role");
                let user = request["user"]
                    .as_str()
                    .unwrap_or_else(|| default_user(role))
                    .trim()
                    .to_ascii_lowercase();
                if !valid_grant(&user, role) || self.devices.len() >= 16 {
                    return error("Invalid permission or device limit");
                }
                let Some(i) = self
                    .waiting
                    .iter()
                    .position(|p| p.record.id() == id && p.code == arg("code"))
                else {
                    return error("Request expired");
                };
                let mut r = self.waiting.remove(i).record;
                r.role = role.into();
                r.user = user;
                let saved = (|| -> io::Result<()> {
                    let mut f = fs::File::create_new(self.dir.join(r.id()))?;
                    serde_json::to_writer(&mut f, &r).map_err(io::Error::other)?;
                    f.sync_all()
                })();
                if saved.is_err() {
                    return error("Could not save device on internal flash");
                }
                self.devices.push(r);
                ok(self.list())
            }
            "POST /devices/revoke-user" if owner => {
                let user = arg("user");
                let ids: Vec<_> = self
                    .devices
                    .iter()
                    .filter(|d| d.account() == user)
                    .map(|d| d.id().to_owned())
                    .collect();
                if ids.is_empty() {
                    return error("Account no longer exists");
                }
                for id in ids {
                    if !self.remove(&id) {
                        return error("Could not remove every device. Refresh the list.");
                    }
                }
                ok(self.list())
            }
            "POST /devices/revoke" if owner => {
                if self.remove(id) {
                    ok(self.list())
                } else {
                    error("Unable to remove device")
                }
            }
            "POST /devices/logout" => {
                if let Some(hash) = current
                    && self.devices.iter().any(|r| r.hash == hash)
                    && !self.remove(&hash[..16])
                {
                    return error("Unable to remove device");
                }
                (
                    "200 OK",
                    json!({}),
                    format!(
                        "Set-Cookie: {COOKIE}=; Secure; HttpOnly; Path=/; SameSite=Strict; Max-Age=0\r\n"
                    ),
                )
            }
            _ => denied(),
        }
    }
}

pub fn serve(
    stream: &mut io::BufReader<&mut (impl Read + Write)>,
    raw: &str,
    db: &Mutex<Registry>,
    secret: &str,
    random: impl Fn() -> u32,
) -> io::Result<()> {
    let mut line = raw.lines().next().unwrap_or("").split_whitespace();
    let method = line.next().unwrap_or("");
    let route = format!("{method} {}", line.next().unwrap_or(""));
    if field(raw, "Host") != Some("chonkster.local:8443")
        || field(raw, "Origin").is_some_and(|o| o != "https://chonkster.local:8443")
        || (method != "GET" && field(raw, "X-ThumbOS") != Some("1"))
        || field(raw, "Transfer-Encoding").is_some()
    {
        return headers(stream.get_mut(), "403 Forbidden", "text/plain", 0, "");
    }
    if route == "GET /pair" {
        return crate::media::html(stream.get_mut(), false, include_bytes!("pair.html"));
    }
    let n = field(raw, "Content-Length")
        .unwrap_or("0")
        .parse::<usize>()
        .unwrap_or(9999);
    if n > 512 {
        return headers(
            stream.get_mut(),
            "413 Content Too Large",
            "text/plain",
            0,
            "",
        );
    }
    let mut data = vec![0; n];
    stream.read_exact(&mut data)?;
    let owner = !secret.is_empty()
        && field(raw, "Authorization").is_some_and(|a| valid_key(a, &format!("Bearer {secret}")));
    let current = cookie(raw).map(hash);
    let (status, v, extra) = db.lock().unwrap().act(
        &route,
        &serde_json::from_slice(&data).unwrap_or(Value::Null),
        owner,
        current.as_deref(),
        random,
    );
    let bytes = serde_json::to_vec(&v).map_err(io::Error::other)?;
    headers(
        stream.get_mut(),
        status,
        "application/json",
        bytes.len() as u64,
        &extra,
    )?;
    stream.get_mut().write_all(&bytes)
}

#[cfg(all(test, not(target_os = "espidf")))]
mod tests {
    use super::*;
    #[test]
    fn browser_requires_owner_and_matching_code_and_can_be_revoked() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Registry::open(dir.path());
        let key = "a".repeat(64);
        let req = json!({"key":key,"name":"Phone"});
        let id = &hash(&key)[..16];
        let raw = format!("GET / HTTP/1.1\r\nCookie: foo=bar; {COOKIE}={key}\r\n\r\n");
        let approve = json!({"id":id,"role":"matt","code":"00000042"});
        let act =
            |r: &mut Registry, route, data: &Value, owner| r.act(route, data, owner, None, || 42);
        assert_eq!(act(&mut db, "GET /devices", &req, false).0, "403 Forbidden");
        assert_eq!(
            act(&mut db, "POST /devices/request", &req, false).1["code"],
            "00000042"
        );
        assert_eq!(
            act(&mut db, "POST /devices/claim", &req, false).0,
            "202 Accepted"
        );
        assert_eq!(
            act(&mut db, "POST /devices/approve", &approve, false).0,
            "403 Forbidden"
        );
        for (role, code) in [("owner", "00000042"), ("matt", "00000041")] {
            assert_eq!(
                act(
                    &mut db,
                    "POST /devices/approve",
                    &json!({"id":id,"role":role,"code":code}),
                    true
                )
                .0,
                "409 Conflict"
            );
        }
        assert_eq!(
            act(&mut db, "POST /devices/approve", &approve, true).0,
            "200 OK"
        );
        let (_, info, cookie) = act(&mut db, "POST /devices/claim", &req, false);
        assert_eq!(info["role"], "matt");
        assert!(cookie.contains("Secure; HttpOnly; Path=/; SameSite=Strict"));
        assert!(
            !fs::read_to_string(dir.path().join(id))
                .unwrap()
                .contains(&key)
        );
        assert!(!db.list().to_string().contains(&key));
        let reopened = Mutex::new(Registry::open(dir.path()));
        assert_eq!(session(&reopened, &raw).as_deref(), Some("matt"));
        assert!(session(&reopened, &raw.replace(&key, &"b".repeat(64))).is_none());
        assert_eq!(
            act(
                &mut reopened.lock().unwrap(),
                "POST /devices/revoke",
                &approve,
                true
            )
            .0,
            "200 OK"
        );
        assert!(session(&reopened, &raw).is_none());
        assert!(Registry::open(dir.path()).devices.is_empty());
    }
    #[test]
    fn expired_claims_fail_and_logout_removes_persistent_grant() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Registry::open(dir.path());
        let key = "b".repeat(64);
        let req = json!({"key":key,"name":"Laptop"});
        db.act("POST /devices/request", &req, false, None, || 1);
        db.waiting[0].at -= WAIT;
        assert_eq!(
            db.act("POST /devices/claim", &req, false, None, || 0).0,
            "409 Conflict"
        );
        db.act("POST /devices/request", &req, false, None, || 2);
        let approval = json!({"id":&hash(&key)[..16],"role":"sd","code":"00000002"});
        db.act("POST /devices/approve", &approval, true, None, || 0);
        assert_eq!(db.devices.len(), 1);
        assert!(
            db.act("POST /devices/logout", &req, false, Some(&hash(&key)), || 0)
                .2
                .contains("Max-Age=0")
        );
        assert!(Registry::open(dir.path()).devices.is_empty());
    }
}

#[cfg(all(test, not(target_os = "espidf")))]
#[test]
fn accounts_revoke_together_and_cannot_inherit_matt() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Registry::open(dir.path());
    for (i, user) in ["sam", "sam", "alex"].iter().enumerate() {
        let key = format!("{i:064x}");
        let request = json!({"key":key,"name":"Tablet"});
        db.act("POST /devices/request", &request, false, None, || 8);
        let mut grant = json!({"id":&hash(&key)[..16],"code":"00000008","role":"matt","user":user});
        assert_eq!(
            db.act("POST /devices/approve", &grant, true, None, || 0).0,
            "409 Conflict"
        );
        grant["role"] = json!("sd");
        assert_eq!(
            db.act("POST /devices/approve", &grant, true, None, || 0).0,
            "200 OK"
        );
    }
    let mut db = Registry::open(dir.path());
    assert_eq!(db.devices.len(), 3);
    for owner in [false, true] {
        db.act(
            "POST /devices/revoke-user",
            &json!({"user":"sam"}),
            owner,
            None,
            || 0,
        );
        assert_eq!(db.devices.len(), if owner { 1 } else { 3 });
    }
    assert_eq!(Registry::open(dir.path()).devices[0].account(), "alex");
}
