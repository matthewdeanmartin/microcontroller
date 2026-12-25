//! Single-account Shoji over HTTPS. Session material stays on the network thread.
use super::{Task, Update};
#[cfg(test)]
#[path = "remote_tests.rs"]
mod tests;
use reqwest::{
    Url,
    blocking::{Client, RequestBuilder, Response},
    header,
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::Path,
    sync::mpsc,
    thread,
    time::Duration,
};
use thumbos::{
    protocol::{Reply, VERSION, View},
    transport::Result,
};

pub fn origin() -> String {
    std::env::var("SHOJI_STORAGE")
        .unwrap_or_else(|_| "https://remotestorage.local".into())
        .trim_end_matches('/')
        .to_owned()
}

struct Storage {
    client: Client,
    base: String,
    cookie: String,
    csrf: String,
    current: Option<Box<View>>,
}

pub(super) fn routed_client(
    hint: Option<String>,
    base: &str,
    ip_var: &str,
    ca: &str,
) -> Result<Client> {
    match hint {
        Some(ip) => client_at(base, Some(&ip), ca),
        None => http_client(base, ip_var, ca),
    }
}
pub(super) fn http_client(base: &str, ip_var: &str, default_ca: &str) -> Result<Client> {
    let addr = std::env::var(ip_var)
        .ok()
        .or_else(|| super::manager::resolve(base));
    client_at(base, addr.as_deref(), default_ca)
}
pub(super) fn client_at(base: &str, ip: Option<&str>, default_ca: &str) -> Result<Client> {
    if base == thumbos::player::BASE {
        let address = match ip {
            Some(value) => value.parse()?,
            None => thumbos::player::file_address()?,
        };
        return thumbos::player::client(address);
    }
    let url = Url::parse(base)?;
    if url.origin().ascii_serialization() != base
        || !(url.scheme() == "https"
            || (url.scheme() == "http"
                && url.host_str().is_some_and(|h| {
                    h.parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
                })))
    {
        return Err("Use a plain HTTPS origin or loopback HTTP for simulation.".into());
    }
    let mut builder = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(25))
        .timeout(Duration::from_secs(60));
    if url.scheme() == "https" {
        let path = std::env::var_os("SHOJI_CA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(default_ca));
        if path.exists() || std::env::var_os("SHOJI_CA").is_some() {
            builder =
                builder.tls_certs_merge([reqwest::Certificate::from_pem(&std::fs::read(path)?)?]);
        }
        if let Some(ip) = ip {
            builder = builder.resolve(
                url.host_str().unwrap(),
                std::net::SocketAddr::new(ip.parse()?, url.port_or_known_default().unwrap()),
            );
        }
    }
    Ok(builder.build()?)
}
impl Storage {
    #[cfg(test)]
    fn new(base: String) -> Result<Self> {
        Self::connect(base, None)
    }
    fn connect(base: String, hint: Option<String>) -> Result<Self> {
        let client = routed_client(
            hint,
            &base,
            "SHOJI_RS_IP",
            "../../remotestorage/certs/household-ca.crt",
        )?;
        Ok(Self {
            base,
            client,
            cookie: String::new(),
            csrf: String::new(),
            current: None,
        })
    }

    fn clear(&mut self) {
        self.current = None;
        self.cookie.clear();
        self.csrf.clear();
    }
    fn req(&self, method: reqwest::Method, route: &str) -> RequestBuilder {
        let mut req = self
            .client
            .request(method, format!("{}/manage/{route}", self.base))
            .header(header::ORIGIN, &self.base);
        if !self.cookie.is_empty() {
            req = req
                .header(header::COOKIE, &self.cookie)
                .header("X-CSRF-Token", &self.csrf);
        }
        req
    }
    fn send(&mut self, req: RequestBuilder) -> Result<Response> {
        let response = req.send().map_err(|e| e.without_url())?;
        match response.status().as_u16() {
            200..=299 => Ok(response),
            401 => {
                self.clear();
                Err("Sign in required. Check your account or sign in again.".into())
            }
            412 => Err("Document changed or already exists. Refresh before trying again.".into()),
            507 => Err("Storage limit reached. Check quota in the manager.".into()),
            n => Err(format!("remoteStorage returned HTTP {n}.").into()),
        }
    }
    fn login(&mut self, user: &str, password: &str) -> Result<()> {
        self.clear();
        let req = self
            .req(reqwest::Method::POST, "login")
            .json(&json!({"username":user,"password":password}));
        let r = self.send(req)?;
        self.cookie = r
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|h| h.to_str().ok()?.split(';').next())
            .find(|s| s.starts_with("rs_session="))
            .ok_or("Missing manager session")?
            .into();
        let me: Value = self.send(self.req(reqwest::Method::GET, "me"))?.json()?;
        self.csrf = me["csrf"].as_str().ok_or("Missing CSRF token")?.into();
        Ok(())
    }
    fn directory(&mut self, path: &str, filter: &str, page: usize) -> Result<Box<View>> {
        let req = self.req(reqwest::Method::GET, "shoji/v1").query(&[
            ("path", path),
            ("filter", filter),
            ("page", &page.to_string()),
        ]);
        let Reply::View(v) = self.send(req)?.json()? else {
            return Err("Expected Shoji directory".into());
        };
        if v.version != VERSION || v.breadcrumbs.is_empty() || v.breadcrumbs[1..].join("/") != path
        {
            return Err("Incompatible Shoji response".into());
        }
        Ok(v)
    }
    fn document(&self, method: reqwest::Method, path: &str) -> RequestBuilder {
        self.req(method, "document").query(&[("path", path)])
    }
    fn handle(&mut self, task: Task) -> Result<Update> {
        use reqwest::Method;
        if let Task::Login(name, pass) = task {
            self.login(&name, &pass)?;
            let root = self.directory("", "", 0)?;
            self.current = Some(root.clone());
            return Ok(Update::Reply(Reply::View(root)));
        }
        if matches!(&task,Task::Action(e) if e.op=="logout") {
            let result = self.send(self.req(Method::POST, "logout"));
            self.clear();
            result?;
            return Ok(Update::SignedOut("Signed out".into()));
        }
        let view = self.current.as_ref().ok_or("Sign in first")?;
        let mut parts = view.breadcrumbs[1..].to_vec();
        let mut filter = view.filter.clone();
        let mut page = view.page;
        let path_for = |name: &str| {
            parts
                .iter()
                .map(String::as_str)
                .chain([name])
                .collect::<Vec<_>>()
                .join("/")
        };
        let selected = |name: &str| {
            view.rows
                .iter()
                .find(|r| r.name == name)
                .ok_or("Refresh the directory first")
        };
        let mut written = false;
        match task {
            Task::Visit {
                from,
                to,
                transfer: None,
            } => {
                let active = self.directory(&to.breadcrumbs[1..].join("/"), &to.filter, to.page)?;
                self.current = Some(active.clone());
                return Ok(Update::Panels {
                    active,
                    other: from,
                    swap: true,
                    error: None,
                });
            }
            Task::Put(path, name) => {
                if name
                    .split('/')
                    .any(|s| matches!(s, "" | "." | "..") || s.contains(['\\', '\0']))
                {
                    return Err("Use a relative document path with / between folders.".into());
                }
                if path.metadata()?.len() > 2 * 1024 * 1024 {
                    return Err("The S3 document limit is 2 MiB.".into());
                }
                let mime = match name
                    .rsplit_once('.')
                    .map(|p| p.1.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("txt") => "text/plain",
                    Some("json") => "application/json",
                    Some("md") => "text/markdown",
                    Some("png") => "image/png",
                    Some("jpg" | "jpeg") => "image/jpeg",
                    Some("pdf") => "application/pdf",
                    _ => "application/octet-stream",
                };
                let req = self
                    .document(Method::PUT, &path_for(&name))
                    .header(header::IF_NONE_MATCH, "*")
                    .header(header::CONTENT_TYPE, mime)
                    .body(std::fs::File::open(path)?);
                self.send(req)?;
                written = true;
            }
            Task::Export(name, path) => {
                let row = selected(&name)?;
                if row.folder || path.try_exists()? {
                    return Err("Choose a new output file.".into());
                }
                let size = row.bytes;
                let mut response = self.send(self.document(Method::GET, &path_for(&name)))?;
                let mut out =
                    tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing folder")?)?;
                if std::io::copy(&mut response, &mut out)? != size {
                    return Err("File size changed. Refresh and retry.".into());
                }
                out.flush()?;
                out.persist_noclobber(path)?;
                return Ok(Update::Reply(Reply::View(self.current.clone().unwrap())));
            }
            Task::Action(e) => match e.op.as_str() {
                "refresh" => {}
                "next" => page += 1,
                "prev" => page = page.saturating_sub(1),
                "search" => {
                    filter = e.value;
                    page = 0
                }
                "root" | "ancestor" => {
                    parts.truncate(e.size as usize);
                    filter.clear();
                    page = 0
                }
                "open" if selected(&e.name)?.folder => {
                    parts.push(e.name);
                    page = 0;
                    filter.clear()
                }
                "open" => {
                    selected(&e.name)?;
                    let response = self.send(self.document(Method::GET, &path_for(&e.name)))?;
                    let mut bytes = vec![];
                    response.take(8193).read_to_end(&mut bytes)?;
                    let truncated = bytes.len() > 8192;
                    bytes.truncate(8192);
                    if truncated
                        && let Err(err) = std::str::from_utf8(&bytes)
                        && err.error_len().is_none()
                    {
                        bytes.truncate(err.valid_up_to());
                    }
                    let text = String::from_utf8(bytes)
                        .map_err(|_| "Export to view this binary document.")?;
                    if text.contains('\0') {
                        return Err("Export to view this binary document.".into());
                    }
                    return Ok(Update::Reply(Reply::Preview {
                        name: e.name,
                        text,
                        truncated,
                    }));
                }
                "delete" => {
                    let row = selected(&e.name)?;
                    if row.folder || row.revision.is_empty() {
                        return Err("Select a document and refresh.".into());
                    }
                    let req = self
                        .document(Method::DELETE, &path_for(&e.name))
                        .header(header::IF_MATCH, format!("\"{}\"", row.revision));
                    self.send(req)?;
                    written = true;
                }
                _ => return Err("That action is unavailable for documents.".into()),
            },
            _ => return Err("Transfers between panes are unavailable for documents.".into()),
        }
        let current = self
            .directory(&parts.join("/"), &filter, page)
            .map_err(|e| {
                if written {
                    format!("Saved, but refresh failed. {e}")
                } else {
                    e.to_string()
                }
            })?;
        self.current = Some(current.clone());
        Ok(Update::Reply(Reply::View(current)))
    }
}

pub fn spawn(ctx: eframe::egui::Context) -> (mpsc::Sender<Task>, mpsc::Receiver<Update>) {
    let (tx, rx) = mpsc::channel();
    let (out, inbox) = mpsc::channel();
    thread::spawn(move || {
        let notify = |u| {
            let _ = out.send(u);
            ctx.request_repaint();
        };
        let mut storage = match Storage::connect(
            super::fusuma::origin(&ctx).unwrap_or_else(origin),
            super::fusuma::ip(&ctx),
        ) {
            Ok(s) => s,
            Err(e) => {
                notify(Update::SignedOut(e.to_string()));
                return;
            }
        };
        let status = storage
            .send(storage.req(reqwest::Method::GET, "status"))
            .and_then(|r| Ok(r.json::<Value>()?));
        notify(Update::SignedOut(match status {
            Ok(v) if v["setup_required"] == true => {
                "Create the first administrator in the browser, then sign in here.".into()
            }
            Ok(v) if v["shoji"] == VERSION => "Sign in with your household account.".into(),
            Ok(_) => "This server needs the Shoji firmware update.".into(),
            Err(e) => format!("Status check failed. {e}"),
        }));
        for task in rx {
            let update = match storage.handle(task) {
                Ok(u) => u,
                Err(e) if storage.current.is_none() => Update::SignedOut(e.to_string()),
                Err(e) => Update::Reply(Reply::Error {
                    message: e.to_string(),
                }),
            };
            notify(update);
        }
    });
    (tx, inbox)
}
