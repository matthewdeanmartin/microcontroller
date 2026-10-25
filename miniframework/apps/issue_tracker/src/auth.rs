//! Who may do what, the same way as housemetrics.
//!
//! - Reading issues: anyone on the network (a household tracker).
//! - Filing and commenting: a token with scope `report`
//!   (`Authorization: Bearer it_...`): a bot, a board, a script.
//! - Changing issues (state, labels, assignee, priority): scope `triage`.
//! - Everything, including tokens: the admin password, and on a board
//!   only over HTTPS (a password must not cross the LAN in clear text).
//!
//! Tokens are stored as SHA-256 only. Each token may make [`WRITES_PER_HOUR`]
//! writes an hour; a runaway reporter is refused, not queued.
use crate::messages::{StoredToken, StoredTokens, Token};
use miniframework::kv::Kv;
use miniframework::wire::{self, Format};
use miniframework::{ApiError, Request};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

pub const WRITES_PER_HOUR: u32 = 240;
const KEY: &str = "tokens";
const MAX_TOKENS: usize = 32;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_hex(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// Constant-time comparison (no early exit on the first difference).
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn bearer<'a>(req: &Request<'a>) -> Option<&'a str> {
    let header = req.header("Authorization").trim();
    let (scheme, token) = header.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    Report,
    Triage,
    Admin,
}

impl Scope {
    pub fn name(self) -> &'static str {
        match self {
            Scope::Report => "report",
            Scope::Triage => "triage",
            Scope::Admin => "admin",
        }
    }
}

/// An authenticated caller.
#[derive(Clone, Debug, PartialEq)]
pub struct Caller {
    /// A token's name, or `admin`.
    pub name: String,
    pub scope: Scope,
    token: Option<u32>,
}

struct Record {
    stored: StoredToken,
    last_used: u64,
    /// Start of the current hour window, and writes in it.
    window: (u64, u32),
}

pub struct Auth {
    admin_hash: String,
    /// Desktop development: allow the admin password over plain HTTP.
    pub allow_http: bool,
    kv: Arc<dyn Kv>,
    inner: Mutex<(Vec<Record>, u32)>,
}

impl Auth {
    pub fn load(kv: Arc<dyn Kv>, password: &str, allow_http: bool) -> Self {
        let stored: StoredTokens = kv
            .get(KEY)
            .and_then(|b| wire::decode(Format::Protobuf, &b).ok())
            .unwrap_or_default();
        let records = stored
            .tokens
            .into_iter()
            .map(|stored| Record {
                stored,
                last_used: 0,
                window: (0, 0),
            })
            .collect();
        Self {
            admin_hash: sha256_hex(password),
            allow_http,
            kv,
            inner: Mutex::new((records, stored.next_id.max(1))),
        }
    }

    /// The caller, if it holds at least `need`. `now` is Unix ms.
    pub fn require(&self, req: &Request<'_>, need: Scope, now: u64) -> Result<Caller, ApiError> {
        let Some(secret) = bearer(req) else {
            return Err(ApiError::unauthorized(
                "Send Authorization: Bearer <token or admin password>",
            ));
        };
        let hash = sha256_hex(secret);
        if same(hash.as_bytes(), self.admin_hash.as_bytes()) {
            if !req.secure && !self.allow_http {
                return Err(ApiError::new(
                    403,
                    "https_required",
                    "The admin password must use HTTPS so it is not sent in clear text",
                ));
            }
            return Ok(Caller {
                name: "admin".into(),
                scope: Scope::Admin,
                token: None,
            });
        }
        let mut inner = self.inner.lock().unwrap();
        let Some(r) = inner
            .0
            .iter_mut()
            .find(|r| same(r.stored.hash.as_bytes(), hash.as_bytes()))
        else {
            return Err(ApiError::unauthorized("Unknown or revoked token"));
        };
        let scope = if r.stored.scope == "triage" {
            Scope::Triage
        } else {
            Scope::Report
        };
        if scope < need {
            return Err(ApiError::new(
                403,
                "forbidden",
                format!(
                    "This needs a {} token",
                    if need == Scope::Admin {
                        "admin"
                    } else {
                        "triage"
                    }
                ),
            ));
        }
        r.last_used = now;
        Ok(Caller {
            name: r.stored.name.clone(),
            scope,
            token: Some(r.stored.id),
        })
    }

    /// Counts one write; refuses past the hourly budget. The admin is not limited.
    pub fn spend(&self, caller: &Caller, now: u64) -> Result<(), ApiError> {
        let Some(id) = caller.token else {
            return Ok(());
        };
        let mut inner = self.inner.lock().unwrap();
        let Some(r) = inner.0.iter_mut().find(|r| r.stored.id == id) else {
            return Ok(());
        };
        let hour = now / 3_600_000;
        if r.window.0 != hour {
            r.window = (hour, 0);
        }
        if r.window.1 >= WRITES_PER_HOUR {
            return Err(ApiError::new(
                429,
                "rate_limited",
                format!("{WRITES_PER_HOUR} writes an hour per token; try again next hour"),
            ));
        }
        r.window.1 += 1;
        Ok(())
    }

    fn view(r: &Record) -> Token {
        Token {
            id: r.stored.id,
            name: r.stored.name.clone(),
            scope: r.stored.scope.clone(),
            created: r.stored.created,
            prefix: r.stored.prefix.clone(),
            last_used: r.last_used,
        }
    }

    pub fn list(&self) -> Vec<Token> {
        self.inner
            .lock()
            .unwrap()
            .0
            .iter()
            .map(Self::view)
            .collect()
    }

    fn save(&self, records: &[Record], next_id: u32) -> Result<(), ApiError> {
        let stored = StoredTokens {
            tokens: records.iter().map(|r| r.stored.clone()).collect(),
            next_id,
        };
        let bytes = wire::to_vec(Format::Protobuf, &stored).map_err(ApiError::from)?;
        self.kv
            .set(KEY, &bytes)
            .map_err(|e| ApiError::new(500, "storage_failed", e.to_string()))
    }

    /// A new token; the secret is returned once and never stored.
    pub fn create(&self, name: &str, scope: &str, now: u64) -> Result<(Token, String), ApiError> {
        let name = name.trim();
        if name.is_empty() || name.len() > 48 || name == "admin" {
            return Err(ApiError::bad_request("name: 1 to 48 characters, not admin"));
        }
        if scope != "report" && scope != "triage" {
            return Err(ApiError::bad_request("scope is report or triage"));
        }
        let mut raw = [0u8; 24];
        getrandom::getrandom(&mut raw)
            .map_err(|e| ApiError::new(500, "no_randomness", e.to_string()))?;
        let secret = format!("it_{}", hex(&raw));
        let mut inner = self.inner.lock().unwrap();
        if inner.0.len() >= MAX_TOKENS {
            return Err(ApiError::bad_request(format!(
                "at most {MAX_TOKENS} tokens; revoke one first"
            )));
        }
        if inner.0.iter().any(|r| r.stored.name == name) {
            return Err(ApiError::new(
                409,
                "conflict",
                "a token with that name exists",
            ));
        }
        let id = inner.1;
        inner.0.push(Record {
            stored: StoredToken {
                id,
                name: name.into(),
                scope: scope.into(),
                created: now,
                prefix: secret[..7].into(),
                hash: sha256_hex(&secret),
            },
            last_used: 0,
            window: (0, 0),
        });
        inner.1 += 1;
        let (records, next) = &*inner;
        self.save(records, *next)?;
        Ok((Self::view(inner.0.last().unwrap()), secret))
    }

    pub fn revoke(&self, id: u32) -> Result<bool, ApiError> {
        let mut inner = self.inner.lock().unwrap();
        let before = inner.0.len();
        inner.0.retain(|r| r.stored.id != id);
        if inner.0.len() == before {
            return Ok(false);
        }
        let (records, next) = &*inner;
        self.save(records, *next)?;
        Ok(true)
    }
}
