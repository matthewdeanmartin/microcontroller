//! Each worker owns its HTTP client. Only the signed-in session can be retained,
//! scoped to the adapter and exact origin, until sign-out or process exit.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Method, Url};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::Read,
    sync::{Mutex, OnceLock},
};
const OOB: &str = "urn:ietf:wg:oauth:2.0:oob";

#[derive(Default, Clone)]
pub(super) struct Account {
    pub owner: String,
    bearer: String,
    cookie: String,
}
type Cache = HashMap<(String, String), Account>;
fn cache() -> std::sync::MutexGuard<'static, Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(Default::default).lock().unwrap()
}
#[cfg(test)]
type Fixture = Box<dyn FnMut(reqwest::blocking::Request) -> Result<(u16, String, Vec<u8>)> + Send>;
pub(super) struct Api {
    #[cfg(test)]
    pub fixture: Option<Fixture>,
    pub base: String,
    pub flag: String,
    ip: Option<String>,
    client: Option<reqwest::blocking::Client>,
    pub user: Account,
    pub unauthorized: bool,
    pub remember: bool,
    flow: Option<(String, String)>,
    pub preview: bool,
}
pub(super) fn random() -> Result<[u8; 32]> {
    let mut b = [0; 32];
    getrandom::fill(&mut b).map_err(|_| "Random generator unavailable")?;
    Ok(b)
}
impl Api {
    pub fn new(base: String, flag: String, ip: Option<String>, preview: bool) -> Self {
        let user = if preview {
            Account {
                owner: "demo".into(),
                ..Default::default()
            }
        } else {
            cache()
                .get(&(flag.clone(), base.clone()))
                .cloned()
                .unwrap_or_default()
        };
        let remember = !user.owner.is_empty() && !preview;
        Self {
            base,
            flag,
            ip,
            user,
            unauthorized: false,
            client: None,
            remember,
            flow: None,
            preview,
            #[cfg(test)]
            fixture: None,
        }
    }
    fn forget(&mut self) {
        if !self.preview {
            cache().remove(&(self.flag.clone(), self.base.clone()));
        }
        self.user = Account::default();
    }
    pub fn logout(&mut self) -> Result<Value> {
        let res = match self.flag.as_str() {
            "--mail" => self.post("/mail-api/logout", json!({})),
            "--bots" => self.post("/api/v1/logout", json!({})),
            _ => self.post("/oauth/revoke", json!({"token":self.user.bearer})),
        };
        self.forget();
        res.map_err(|_| "Signed out locally. Board revocation could not be confirmed.".into())
    }
    pub fn authorize(&mut self) -> Result<Value> {
        let file = format!(
            "town-{}.json",
            &thumbos::desk::digest(self.base.as_bytes())[..24]
        );
        let id = if let Ok(bytes) = std::fs::read(manager::home().join(&file)) {
            serde_json::from_slice::<String>(&bytes)?
        } else {
            let app = self.post(
                "/api/v1/apps",
                json!({"client_name":"Shoji TownSquare","redirect_uris":OOB,"scopes":"read write"}),
            )?;
            let id = required(&app, "client_id")?;
            manager::save(&file, &id)?;
            id
        };
        let verifier = URL_SAFE_NO_PAD.encode(random()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = Url::parse(&format!("{}/oauth/authorize", self.base))?;
        url.query_pairs_mut().extend_pairs([
            ("response_type", "code"),
            ("client_id", &id),
            ("scope", "read write"),
            ("redirect_uri", OOB),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ]);
        self.flow = Some((id, verifier));
        Ok(json!(url.as_str()))
    }
    pub fn login(&mut self, name: String, secret: String, code: bool) -> Result<Value> {
        self.forget();
        let owner = match self.flag.as_str() {
            "--mail" => {
                let v = self.post("/mail-api/login", json!({"name":name,"password":secret}))?;
                if self.user.cookie.is_empty() {
                    return Err("No mail session cookie".into());
                }
                required(&v, "owner")?
            }
            "--bots" => {
                let v = self.post("/api/v1/login", json!({"password":secret}))?;
                self.user.bearer = required(&v, "token")?;
                "Administrator".to_owned()
            }
            _ => {
                self.user.bearer = if code {
                    let (id, verifier) = self.flow.take().ok_or("Open authorization first.")?;
                    let v=self.post("/oauth/token",json!({"client_id":id,"grant_type":"authorization_code","code":secret.trim(),"redirect_uri":OOB,"code_verifier":verifier}))?;
                    required(&v, "access_token")?
                } else {
                    secret.trim().to_owned()
                };
                let v = self.get("/api/v1/accounts/verify_credentials")?;
                required(&v, "acct")?
            }
        };
        self.user.owner = owner;
        if self.remember && !self.preview {
            cache().insert((self.flag.clone(), self.base.clone()), self.user.clone());
        }
        Ok(Value::Null)
    }
    pub fn get(&mut self, path: &str) -> Result<Value> {
        self.send(Method::GET, path, Value::Null)
    }
    pub fn post(&mut self, path: &str, v: Value) -> Result<Value> {
        self.send(Method::POST, path, v)
    }
    pub fn send(&mut self, method: Method, path: &str, v: Value) -> Result<Value> {
        let data = if v.is_null() {
            None
        } else {
            Some(("application/json", serde_json::to_vec(&v)?))
        };
        let bytes = self.bytes(method, path, data, 4 * 1024 * 1024)?;
        if bytes.is_empty() {
            Ok(Value::Null)
        } else {
            Ok(serde_json::from_slice(&bytes)?)
        }
    }
    pub fn bytes(
        &mut self,
        method: Method,
        path: &str,
        body: Option<(&str, Vec<u8>)>,
        limit: usize,
    ) -> Result<Vec<u8>> {
        self.unauthorized = false;
        if self.preview {
            return Err("Offline preview. No request sent.".into());
        }
        let base = Url::parse(&self.base)?;
        let url = base.join(path)?;
        if url.origin() != base.origin() || !url.username().is_empty() || url.password().is_some() {
            return Err("Only media on this household server can be opened.".into());
        }
        if self.client.is_none() {
            self.client = Some(remote::routed_client(
                self.ip.clone(),
                &self.base,
                "SHOJI_SERVICE_IP",
                CA,
            )?);
        }
        let mut r = self
            .client
            .as_ref()
            .unwrap()
            .request(method, url)
            .timeout(Duration::from_secs(95))
            .header("Origin", &self.base);
        if matches!(self.flag.as_str(), "--party" | "--served")
            || path.starts_with("/mail-api/shoji")
        {
            r = r.header("Accept", "application/json");
        }
        if !self.user.bearer.is_empty() {
            r = r.bearer_auth(&self.user.bearer);
        }
        if !self.user.cookie.is_empty() {
            r = r.header("Cookie", &self.user.cookie);
            if self.flag == "--mail" {
                r = r.header("X-Homemail-Account", &self.user.owner);
            }
        }
        if let Some((typ, data)) = body {
            r = r.header("Content-Type", typ).body(data);
        }
        let req = r.build().map_err(reqwest::Error::without_url)?;
        #[cfg(test)]
        let reply = self
            .fixture
            .as_mut()
            .map(|mock| mock(req.try_clone().unwrap()));
        #[cfg(not(test))]
        let reply: Option<Result<(u16, String, Vec<u8>)>> = None;
        let (status, cookie, bytes) = if let Some(reply) = reply {
            let (code, cookie, body) = reply?;
            (reqwest::StatusCode::from_u16(code)?, cookie, body)
        } else {
            let res = self
                .client
                .as_ref()
                .unwrap()
                .execute(req)
                .map_err(reqwest::Error::without_url)?;
            let status = res.status();
            let cookie = res
                .headers()
                .get("set-cookie")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            let mut bytes = vec![];
            let max = if status.is_success() { limit + 1 } else { 2048 };
            res.take(max as u64).read_to_end(&mut bytes)?;
            (status, cookie, bytes)
        };
        if status.as_u16() == 401 {
            self.unauthorized = true;
            self.forget();
            return Err("Sign in again. Check the account and credentials.".into());
        }
        if !status.is_success() {
            let v: Value = serde_json::from_slice(&bytes).unwrap_or_default();
            let msg = v["error_description"]
                .as_str()
                .or(v["message"].as_str())
                .or(v["error"].as_str())
                .unwrap_or("Request declined");
            return Err(format!("{status} · {msg}").into());
        }
        if path == "/mail-api/login"
            || (matches!(self.flag.as_str(), "--party" | "--served") && !cookie.is_empty())
        {
            self.user.cookie = cookie.split(';').next().unwrap_or_default().into();
        }
        if bytes.len() > limit {
            return Err("Response too large for this viewer.".into());
        }
        Ok(bytes)
    }
}
fn required(v: &Value, k: &str) -> Result<String> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .ok_or_else(|| format!("Missing {k}").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn offline(flag: &str, f: Fixture) -> Api {
        let mut a = Api::new("https://app.invalid".into(), flag.into(), None, false);
        a.client = Some(
            reqwest::blocking::Client::builder()
                .no_proxy()
                .build()
                .unwrap(),
        );
        a.fixture = Some(f);
        a
    }
    #[test]
    fn board_session_is_per_window_and_ends_on_expiry() {
        let mut a = offline(
            "--served",
            Box::new(|r| {
                let h = r.headers();
                assert_eq!(h["accept"], "application/json");
                assert!(!h.contains_key("X-Homemail-Account"));
                match r.url().path() {
                    "/api/v1/login" => Ok((
                        200,
                        "session=sample; Secure; HttpOnly".into(),
                        b"{}".to_vec(),
                    )),
                    "/screen" => {
                        assert_eq!(h["cookie"], "session=sample");
                        Ok((401, String::new(), vec![]))
                    }
                    _ => {
                        assert!(!h.contains_key("cookie"));
                        Ok((200, String::new(), vec![]))
                    }
                }
            }),
        );
        a.post("/api/v1/login", json!({})).unwrap();
        let b = Api::new(a.base.clone(), a.flag.clone(), None, false);
        assert!(b.user.cookie.is_empty());
        assert!(a.get("/screen").is_err());
        assert!(a.unauthorized);
        a.get("/guest").unwrap();
        assert!(!a.unauthorized);
    }
    #[test]
    fn bots_session_is_isolated_and_cleared_on_expiry() {
        let mut a = offline(
            "--bots",
            Box::new(|req| {
                let h = req.headers();
                assert_eq!(h["origin"], "https://app.invalid");
                assert!(!h.contains_key("cookie"));
                match req.url().path() {
                    "/api/v1/login" => {
                        assert!(!h.contains_key("authorization"));
                        Ok((200, String::new(), br#"{"token":"sample"}"#.to_vec()))
                    }
                    "/api/v1/bots/weather-bot" => {
                        assert_eq!(h["authorization"], "Bearer sample");
                        assert_eq!(req.method(), Method::PATCH);
                        assert_eq!(
                            req.body().unwrap().as_bytes().unwrap(),
                            br#"{"enabled":false}"#
                        );
                        Ok((200, String::new(), b"{}".to_vec()))
                    }
                    "/api/v1/bots" => Ok((401, String::new(), vec![])),
                    _ => panic!("Unexpected route"),
                }
            }),
        );
        a.remember = true;
        a.login("".into(), "test".into(), false).unwrap();
        assert!(
            Api::new(a.base.clone(), "--town".into(), None, false)
                .user
                .owner
                .is_empty()
        );
        assert!(
            !Api::new(a.base.clone(), a.flag.clone(), None, false)
                .user
                .owner
                .is_empty()
        );
        assert!(a.get("https://other.invalid/media.png").is_err());
        a.send(
            Method::PATCH,
            &format!("/api/v1/bots/{}", enc("weather-bot")),
            json!({"enabled":false}),
        )
        .unwrap();
        assert!(a.get("/api/v1/bots").is_err());
        assert!(a.user.bearer.is_empty());
        assert!(
            Api::new(a.base.clone(), a.flag.clone(), None, false)
                .user
                .owner
                .is_empty()
        );
    }
    #[test]
    fn activity_report_only_reads_followed_authors() {
        let mut denied = offline(
            "--town",
            Box::new(|req| {
                assert_eq!(req.url().path(), "/api/v1/accounts/relationships");
                Ok((
                    200,
                    String::new(),
                    br#"[{"id":"7","following":false}]"#.to_vec(),
                ))
            }),
        );
        assert!(town::activity_report::fetch(&mut denied, "7", 24).is_err());
        let mut allowed = offline(
            "--town",
            Box::new(|req| {
                assert_eq!(req.method(), "GET");
                let data = match req.url().path() {
                    "/api/v1/accounts/relationships" => json!([{"id":"7","following":true}]),
                    "/api/v1/accounts/7/statuses"
                        if req.url().query().unwrap().contains("max_id=1") =>
                    {
                        json!([])
                    }
                    "/api/v1/accounts/7/statuses" => json!([
                      {"id":"3","account":{"id":"7"},"visibility":"private","created_at":"2099-12-20T00:00:00Z","content":"Unreachable from SRE after three checks: garden.local."},
                      {"id":"2","account":{"id":"7"},"visibility":"direct","content":"never include"},
                      {"id":"1","account":{"id":"8"},"visibility":"private","content":"other"}
                    ]),
                    _ => panic!("Unexpected report request"),
                };
                Ok((200, String::new(), serde_json::to_vec(&data)?))
            }),
        );
        let report = town::activity_report::fetch(&mut allowed, "7", 24).unwrap();
        assert_eq!(report["total"], 1);
        assert_eq!(report["boundary_reached"], true);
        assert!(!report.to_string().contains("garden"));
    }
    #[test]
    fn mailbox_cookie_owner_and_snapshot_paging() {
        let mut a = offline(
            "--mail",
            Box::new(|req| {
                let h = req.headers();
                if req.url().path() == "/mail-api/login" {
                    return Ok((
                        200,
                        "sid=sample; Secure; HttpOnly".into(),
                        br#"{"owner":"test@home.local"}"#.to_vec(),
                    ));
                }
                assert_eq!(h["cookie"], "sid=sample");
                assert_eq!(h["x-homemail-account"], "test@home.local");
                match req.url().path() {
                    "/.well-known/miniframework" => return Ok((200, String::new(),
                        br#"{"schema":"miniframework.about/1","links":[{"rel":"shoji","href":"/mail-api/shoji"}]}"#.to_vec())),
                    "/mail-api/shoji" => {
                        assert_eq!(h["accept"], "application/json");
                        return Ok((200, String::new(), br#"{"account":"test@home.local"}"#.to_vec()));
                    }
                    _ => {}
                }
                let args = req.url().query_pairs().collect::<HashMap<_, _>>();
                assert_eq!(args["folder"], "INBOX");
                let body = if args["after"] == "0" {
                    json!({"validity":3,"until":88,"next":23,"items":[{"uid":23}]})
                } else {
                    assert_eq!(args["validity"], "3");
                    assert_eq!(args["until"], "88");
                    assert_eq!(args["after"], "23");
                    json!({"validity":3,"until":88,"next":null,"items":[{"uid":32}]})
                };
                Ok((200, String::new(), serde_json::to_vec(&body)?))
            }),
        );
        a.login("test".into(), "example".into(), false).unwrap();
        let doc = served::discover(&mut a).unwrap();
        let path = served::endpoint(&doc, "shoji").unwrap();
        assert_eq!(a.get(path).unwrap()["account"], "test@home.local");
        assert!(matches!(Page::full("--mail"), Page::Mail(_)));
        let v = mail::sync(&mut a, "INBOX").unwrap();
        assert_eq!(v["rows"][0]["uid"], 32);
    }
    #[test]
    fn code_exchange_uses_pkce_and_logout_revokes() {
        let mut a = offline(
            "--town",
            Box::new(|req| {
                let body = || {
                    serde_json::from_slice::<Value>(req.body().unwrap().as_bytes().unwrap())
                        .unwrap()
                };
                let v = match req.url().path() {
                    "/oauth/token" => {
                        assert_eq!(body()["code_verifier"], "proof");
                        assert_eq!(body()["redirect_uri"], OOB);
                        assert!(body().get("client_secret").is_none());
                        json!({"access_token":"sample"})
                    }
                    "/api/v1/accounts/verify_credentials" => {
                        assert_eq!(req.headers()["authorization"], "Bearer sample");
                        json!({"acct":"test"})
                    }
                    "/oauth/revoke" => {
                        assert_eq!(body()["token"], "sample");
                        json!({})
                    }
                    _ => panic!("Unexpected request"),
                };
                Ok((200, String::new(), serde_json::to_vec(&v)?))
            }),
        );
        a.flow = Some(("client".into(), "proof".into()));
        a.login(String::new(), "example".into(), true).unwrap();
        assert_eq!(a.user.owner, "test");
        a.logout().unwrap();
        assert!(a.user.owner.is_empty());
    }
}
