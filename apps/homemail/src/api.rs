use crate::{
    accounts::Accounts,
    store::{standard_key, DeliveryError, Edit, FlagChange, Store},
};
use mailparse::MailHeaderMap;
use miniframework::{
    session::{require_same_origin, SessionConfig, Sessions},
    Reply, Request,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
struct Logins {
    sessions: Sessions,
    owners: Vec<String>,
}
pub(crate) struct MailApi {
    store: Option<Arc<Store>>,
    logins: Mutex<Logins>,
}
type Error = (u16, &'static str);
type Result<T> = std::result::Result<T, Error>;
fn disk(_: io::Error) -> Error {
    (503, "Mail storage unavailable")
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Query {
    folder: String,
    mailbox: Option<String>,
    before: Option<u32>,
    validity: Option<u32>,
    uid: u32,
    to: String,
    token: String,
    previous: u32,
    after: u32,
    since: u64,
    until: Option<u64>,
    seen: Option<bool>,
}
fn answer(reply: &mut Reply, value: Value) {
    reply.bytes(
        200,
        "application/json",
        &serde_json::to_vec(&value).unwrap(),
    )
}
impl MailApi {
    pub fn new(store: Option<Arc<Store>>) -> Self {
        Self {
            store,
            logins: Mutex::new(Logins {
                sessions: Sessions::new(SessionConfig::new("homemail_session")),
                owners: Vec::new(),
            }),
        }
    }
    pub fn handle(&self, accounts: Option<&Accounts>, req: &Request, reply: &mut Reply) {
        reply.header("Cache-Control", "private, no-store");
        reply.header("X-Content-Type-Options", "nosniff");
        if let Err((code, msg)) = self.run(accounts, req, reply) {
            reply.bytes(code, "text/plain; charset=utf-8", msg.as_bytes());
        }
    }
    fn run(&self, accounts: Option<&Accounts>, req: &Request, reply: &mut Reply) -> Result<()> {
        if !req.secure || require_same_origin(req, &[]).is_err() {
            return Err((403, "Use the household HTTPS site"));
        }
        let accounts = accounts.ok_or((503, "Mail storage unavailable"))?;
        let store = self
            .store
            .as_ref()
            .ok_or((503, "Mail storage unavailable"))?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs());
        let route = req.path.strip_prefix("/mail-api/").unwrap_or("");
        if route == "login" && req.method == "POST" {
            #[derive(Deserialize)]
            struct Login {
                name: String,
                password: String,
            }
            if req.body.len() > 2048 {
                return Err((400, "Invalid login"));
            }
            let form: Login =
                serde_json::from_slice(req.body).map_err(|_| (400, "Invalid login"))?;
            let owner = accounts
                .resolve(&form.name)
                .filter(|id| accounts.verify(id, form.password.as_bytes()))
                .ok_or((401, "Check your name and password"))?;
            accounts.record_name(&owner).map_err(disk)?;
            let mut state = self.logins.lock().unwrap();
            state.sessions.revoke(req);
            let id = state
                .owners
                .iter()
                .position(|v| v == &owner)
                .unwrap_or_else(|| {
                    state.owners.push(owner.clone());
                    state.owners.len() - 1
                });
            let token = state.sessions.create(id as u32, now).map_err(disk)?;
            reply.header("Set-Cookie", state.sessions.set_cookie(&token, true));
            answer(reply, json!({"owner":owner}));
            return Ok(());
        }
        let owner = {
            let mut state = self.logins.lock().unwrap();
            if route == "logout" && req.method == "POST" {
                state.sessions.revoke(req);
                reply.header("Set-Cookie", state.sessions.clear_cookie(true));
                answer(reply, json!({}));
                return Ok(());
            }
            let Some(id) = state.sessions.check(req, now) else {
                drop(state);
                if route == "shoji"
                    && req.method == "GET"
                    && req.header("X-Homemail-Account").is_empty()
                {
                    reply.wire(req, &crate::shoji::welcome());
                    return Ok(());
                }
                return Err((401, "Sign in"));
            };
            state.owners[id as usize].clone()
        };
        let expected = req.header("X-Homemail-Account");
        if !expected.is_empty() && expected != owner {
            return Err((409, "Account changed in another tab"));
        }
        let q: Query = serde_urlencoded::from_str(req.query).map_err(|_| (400, "Invalid query"))?;
        let _guard = (req.method == "POST").then(|| store.mutation.lock().unwrap());
        let folders = store.folders(&owner);
        let folder = folders.iter().find(|f| f.name == q.folder);
        match (req.method, route) {
            ("GET", "shoji") => {
                let view = crate::shoji::screen(
                    store,
                    &owner,
                    &folders,
                    q.mailbox.as_deref(),
                    q.before,
                    q.uid,
                )?;
                reply.wire(req, &view);
            }
            ("GET", "account") => answer(
                reply,
                json!({"owner":owner,"folders":folders.iter().map(|f|&f.name).collect::<Vec<_>>(),"people":accounts.directory(store.known_accounts()).map_err(disk)?}),
            ),
            ("GET", "sync") => {
                let f = folder.ok_or((404, "Unknown folder"))?;
                let snapshot = store.snapshot(&f.key).map_err(disk)?;
                if q.validity.is_some_and(|v| v != 0 && v != f.validity) {
                    answer(
                        reply,
                        json!({"validity":f.validity,"until":0,"next":null,"items":[]}),
                    );
                    return Ok(());
                }
                let until = q.until.unwrap_or(snapshot.version);
                if q.since > until || until > snapshot.version {
                    return Err((409, "Refresh this folder"));
                }
                let mut items = Vec::new();
                let mut batch = snapshot.rows.iter().filter(|e| {
                    e.uid > q.after
                        && e.changed > q.since
                        && e.changed <= until
                        && ((!e.removed && e.flags & 16 == 0) || q.since != 0)
                });
                let mut last = 0;
                for e in batch.by_ref().take(16) {
                    last = e.uid;
                    if e.removed || e.flags & 16 != 0 {
                        items.push(json!({"uid":e.uid,"removed":true}));
                        continue;
                    }
                    let raw = store.prefix(e, 8196).map_err(disk)?;
                    let (h, _) =
                        mailparse::parse_headers(&raw).map_err(|_| (500, "Invalid message"))?;
                    let field = |k| {
                        h.get_first_value(k)
                            .unwrap_or_default()
                            .chars()
                            .take(256)
                            .collect::<String>()
                    };
                    items.push(json!({"uid":e.uid,"flags":e.flags,"from":field("From"),"to":field("To"),"subject":field("Subject"),"date":field("Date"),"id":field("Message-ID"),"parent":field("In-Reply-To")}));
                }
                answer(
                    reply,
                    json!({"until":until,"validity":f.validity,"next":batch.next().map(|_|last),"items":items}),
                );
            }
            ("GET", "raw") | ("POST", "seen") | ("POST", "move") => {
                let f = folder.ok_or((404, "Unknown folder"))?;
                let snapshot = store.snapshot(&f.key).map_err(disk)?;
                if q.validity.is_some_and(|v| v != f.validity) {
                    return Err((409, "Refresh this folder"));
                }
                let e = snapshot.get(q.uid).ok_or((404, "Message is gone"))?;
                match route {
                    "raw" => {
                        reply.header("Content-Disposition", "attachment; filename=message.eml");
                        reply.bytes(
                            200,
                            "application/octet-stream",
                            &store.contents(e).map_err(disk)?,
                        );
                    }
                    "seen" => {
                        let change = if q.seen.ok_or((400, "Missing read state"))? {
                            FlagChange::Add(1)
                        } else {
                            FlagChange::Remove(1)
                        };
                        store.flags(&f.key, e.uid, change).map_err(disk)?;
                        answer(reply, json!({}));
                    }
                    _ => {
                        let dest = folders
                            .iter()
                            .find(|f| f.name == q.to)
                            .ok_or((404, "Unknown destination"))?;
                        if f.key != dest.key {
                            store
                                .edit(Edit::Transfer {
                                    from: f.key.clone(),
                                    to: Some(dest.key.clone()),
                                    uids: vec![e.uid],
                                    remove: true,
                                })
                                .map_err(disk)?;
                        }
                        answer(reply, json!({}));
                    }
                }
            }
            ("POST", "send") | ("POST", "draft") => {
                if req.body.len() > crate::message::MAX_MESSAGE {
                    return Err((413, "Message exceeds 64 KiB"));
                }
                if q.token.len() != 36
                    || !q.token.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
                {
                    return Err((400, "Invalid retry key"));
                }
                let id = format!("{owner}:{}", q.token);
                let mut hash = Sha256::new();
                for part in [
                    route.as_bytes(),
                    q.to.as_bytes(),
                    &q.previous.to_le_bytes(),
                    req.body,
                ] {
                    hash.update((part.len() as u64).to_le_bytes());
                    hash.update(part);
                }
                let digest = format!("{:x}", hash.finalize());
                if let Some(receipt) = store.receipt(&id) {
                    let (old, uid) = receipt.split_once('.').ok_or((500, "Invalid receipt"))?;
                    if old != digest {
                        return Err((409, "Retry key already used"));
                    }
                    answer(reply, json!({"uid":uid.parse::<u32>().unwrap_or(0)}));
                    return Ok(());
                }
                let drafts = standard_key(&owner, "Drafts");
                let box_ = store.snapshot(&drafts).map_err(disk)?;
                if q.previous != 0 && box_.get(q.previous).is_none_or(|e| e.flags & 16 != 0) {
                    return Err((409, "Draft has changed on another device"));
                }
                let (mut keys, uid) = if route == "draft" {
                    crate::message::validate_from(req.body, |from| {
                        accounts.resolve(from).as_ref() == Some(&owner)
                    })
                    .map_err(|m| (400, m))?;
                    (
                        vec![drafts.clone(), "#9".into()],
                        box_.rows.len() as u32 + 1,
                    )
                } else {
                    let recipients =
                        q.to.split(',')
                            .map(|v| v.trim().to_owned())
                            .collect::<Vec<_>>();
                    if mailparse::parse_headers(req.body)
                        .is_ok_and(|(h, _)| h.get_first_header("Bcc").is_some())
                    {
                        return Err((400, "Blind recipients belong in the delivery envelope"));
                    }
                    let mut keys = Store::envelope(accounts, &owner, &recipients, req.body)
                        .map_err(|e| match e {
                            DeliveryError::Content(m) => (400, m),
                            DeliveryError::Storage(e) => disk(e),
                        })?;
                    keys.push(format!("@seen={}", standard_key(&owner, "Sent")));
                    keys.push(standard_key(&owner, "Sent"));
                    (keys, 0)
                };
                keys.push(format!("?{id}:{digest}.{uid}"));
                if q.previous != 0 {
                    keys.push(format!("~remove:{drafts}:{}", q.previous))
                }
                store.append_message(&keys, req.body, None).map_err(disk)?;
                answer(reply, json!({"uid":uid}));
            }
            _ => return Err((404, "Unknown mail operation")),
        }
        Ok(())
    }
}
