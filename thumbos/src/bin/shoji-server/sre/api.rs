//! The only mutating HTTP calls here create and revoke the operator session.
use super::*;
use reqwest::blocking::{Client, Response};
use serde::Deserialize;
use std::io::Read;
use thumbos::transport::Result;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[derive(Deserialize)]
pub(super) struct Board {
    pub host: String,
    pub status: Option<String>,
    pub boot_ms: Option<u64>,
    pub resets: Option<Vec<Reset>>,
    pub readings: u64,
    pub heap_kib: Option<i64>,
    pub heap_usual_kib: Option<i64>,
    pub largest_kib: Option<i64>,
    pub largest_usual_kib: Option<i64>,
    pub rssi: Option<i64>,
    pub rssi_usual: Option<i64>,
}
#[derive(Deserialize)]
pub(super) struct Reset {
    pub at_ms: u64,
    pub kind: String,
}
#[derive(Deserialize)]
pub(super) struct Finding {
    pub host: String,
    pub rule: String,
    pub since_ms: u64,
    pub action: String,
    pub todo: String,
}
#[derive(Deserialize)]
pub(super) struct Overview {
    pub boards: Vec<Board>,
    pub findings: Vec<Finding>,
    pub observations: Vec<String>,
}
#[derive(Deserialize)]
pub(super) struct History {
    pub hosts: Vec<String>,
    pub days: Vec<Day>,
    #[serde(default)]
    pub events: Vec<Incident>,
}
#[derive(Deserialize)]
pub(super) struct Day {
    pub at_ms: u64,
    pub statuses: String,
}
#[derive(Deserialize)]
pub(super) struct Incident {
    pub at_ms: u64,
    pub host: String,
    pub check: String,
    pub status: String,
    pub detail: String,
    pub last_ok_ms: Option<u64>,
}
#[derive(Deserialize)]
pub(super) struct Actions {
    pub pending: Option<Pending>,
}
// Deliberately omit approval codes and contact addresses.
#[derive(Deserialize)]
pub(super) struct Pending {
    pub board: String,
    pub stage: String,
    pub action: String,
    pub summary: String,
    pub evidence: String,
    pub not_before_ms: u64,
    pub expires_ms: u64,
}
#[derive(Deserialize)]
pub(super) struct Issues {
    pub issues: Vec<Issue>,
    pub total: u64,
}
#[derive(Deserialize)]
pub(super) struct Issue {
    pub id: u64,
    pub title: String,
    pub priority: String,
    pub count: u64,
}

pub(super) struct Report {
    pub overview: Overview,
    pub history: History,
    pub actions: Actions,
}
pub(super) enum Request {
    Login(String),
    Refresh,
    Tracker,
    Logout,
}
pub(super) enum Answer {
    SignedOut(String),
    Data(Box<Report>),
    Issues(Issues),
    Error(String),
}

fn decode<T: serde::de::DeserializeOwned>(r: Response) -> Result<T> {
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status()).into());
    }
    Ok(serde_json::from_reader(r.take(512 * 1024))?)
}
struct Session {
    client: Client,
    base: String,
    token: String,
}
impl Session {
    fn login(base: &str, password: String, hint: Option<String>) -> Result<Self> {
        #[derive(Deserialize)]
        struct Credentials {
            token: String,
        }
        let client = remote::routed_client(hint, base, "SHOJI_SRE_IP", admin::CA)?;
        let response = client
            .post(format!("{base}/api/v1/login"))
            .json(&serde_json::json!({"password":password}))
            .send()?;
        match response.status().as_u16() {
            401 => return Err("Password rejected. Check it before trying again.".into()),
            429 => return Err("Too many attempts. Wait before signing in again.".into()),
            _ => {}
        }
        let Credentials { token } = decode(response)?;
        if token.is_empty() {
            return Err("Empty session token".into());
        }
        Ok(Self {
            client,
            base: base.into(),
            token,
        })
    }
    fn get<T: serde::de::DeserializeOwned>(&mut self, resource: &str) -> Result<T> {
        let response = self
            .client
            .get(format!("{}/api/v1/bots/sre/{resource}", self.base))
            .bearer_auth(&self.token)
            .timeout(Duration::from_secs(20))
            .send()?;
        if matches!(response.status().as_u16(), 401 | 403) {
            self.token.clear();
            return Err("Session expired. Sign in again.".into());
        }
        decode(response)
    }
    fn report(&mut self) -> Result<Report> {
        Ok(Report {
            overview: self.get("overview")?,
            history: self.get("history")?,
            actions: self.get("actions")?,
        })
    }
    fn logout(&mut self) -> bool {
        let token = std::mem::take(&mut self.token);
        token.is_empty()
            || self
                .client
                .post(format!("{}/api/v1/logout", self.base))
                .bearer_auth(token)
                .timeout(Duration::from_secs(4))
                .send()
                .is_ok_and(|r| r.status().is_success())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.logout();
    }
}

fn issues(base: &str) -> Result<Issues> {
    let client = remote::http_client(base, "SHOJI_TRACKER_IP", admin::CA)?;
    decode(
        client
            .get(format!(
                "{base}/api/v1/issues?state=open&label=sre&limit=50"
            ))
            .timeout(Duration::from_secs(18))
            .send()?,
    )
}

pub(super) fn start(ctx: Context, base: String) -> (Sender<Request>, Receiver<Answer>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let (out, inbox) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut session = None;
        for request in rx {
            let answer = match request {
                Request::Logout => {
                    if session.take().is_none_or(|mut s: Session| s.logout()) {
                        Answer::SignedOut("Signed out".into())
                    } else {
                        Answer::SignedOut(
                            "Local session cleared. Server logout unconfirmed.".into(),
                        )
                    }
                }
                Request::Tracker if session.is_some() => {
                    let tracker = std::env::var("SHOJI_TRACKER")
                        .unwrap_or_else(|_| "https://ops-api.local".into());
                    match issues(tracker.trim_end_matches('/')) {
                        Ok(data) => Answer::Issues(data),
                        Err(e) => Answer::Error(format!("Tracker unavailable. {e}")),
                    }
                }
                _ => {
                    let result = (|| -> Result<Report> {
                        if let Request::Login(password) = request {
                            session =
                                Some(Session::login(&base, password, crate::fusuma::ip(&ctx))?);
                        }
                        session.as_mut().ok_or("Sign in first")?.report()
                    })();
                    match result {
                        Ok(data) => Answer::Data(Box::new(data)),
                        Err(e) if session.as_ref().is_none_or(|s| s.token.is_empty()) => {
                            session = None;
                            Answer::SignedOut(e.to_string())
                        }
                        Err(e) => Answer::Error(format!("Refresh failed. {e}")),
                    }
                }
            };
            if out.send(answer).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    (tx, inbox)
}
