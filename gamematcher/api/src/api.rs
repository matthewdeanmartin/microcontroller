//! The Game Matcher HTTP API (`spec/04-api.md`). Every route answers in the
//! format the client negotiates; the UI uses JSON.
//!
//! Auth is the `gm_session` cookie. Every non-GET request must come from
//! the board's own pages (`require_same_origin`). Every change is committed
//! to flash before the response is sent; if the commit fails the change is
//! rolled back and the client gets 500. A commit writes only the records the
//! change touched (`records.rs`).
mod accounts;
mod bot;
mod feeds;
mod games;
mod mail_routes;
mod plans;
mod shoji;

use crate::announce::{self, News};
use crate::comments;
use crate::ics;
use crate::identity;
use crate::mail;
use crate::messages::*;
use crate::outbound::{self, MailSetup as MailConfig, Outbox};
use crate::pin::{self, Guard, GuardLimits};
use crate::records::RecordStore;
use crate::screen::{self, cards::Context, BmpStream, Frame};
use crate::state::{self, Limits, State};
use crate::views;
use miniframework::kv::Kv;
use miniframework::oauth::{OAuth, Poll};
use miniframework::ops::{Check, Status as CheckStatus};
use miniframework::session::require_same_origin;
use miniframework::wire::{self, Format, Schema};
use miniframework::{uptime_ms, wall_ms, ApiError, Message, Reply, Request, Service};
use std::sync::{Arc, Mutex, MutexGuard};

/// A hash that never matches, verified for unknown emails so a miss costs
/// the same time as a wrong PIN.
const DUMMY_PIN: &str = "pbkdf2-sha256$1000$00000000000000000000000000000000$0000000000000000000000000000000000000000000000000000000000000000";

/// Unix seconds, or `None` while the board's clock is unset.
fn wall() -> Option<u64> {
    wall_ms().map(|ms| ms / 1000)
}

struct Inner {
    state: State,
    records: RecordStore,
    guard: Guard,
    /// Records that failed to load at boot (left on flash).
    quarantined: Vec<String>,
    /// This boot converted the schema-1 snapshot.
    migrated: bool,
    /// Monotonic ms of the last flush of touch-only changes.
    last_flush: u64,
}

pub struct App {
    inner: Mutex<Inner>,
    /// Origins besides the board's own allowed to send unsafe requests
    /// (the Angular dev server).
    pub dev_origins: Vec<String>,
    pub setup_code: Option<&'static str>,
    pub build: &'static str,
    /// The same store the snapshot lives in; comment threads are blobs here.
    kv: Arc<dyn Kv>,
    /// "Sign in with Mastodon" (absent until [`App::attach_oauth`]).
    oauth: Option<Arc<OAuth>>,
    /// The household's Mastodon bot (absent until [`App::attach_outbox`]).
    outbox: Option<Arc<Outbox>>,
    public_outbox: Option<Arc<Outbox>>,
    /// The board's own address, for links in bot posts
    /// (`http://gamematcher.local`).
    pub origin: String,
    /// The household's UTC offset at an instant (seconds); the board asks
    /// newlib with its TZ string, the desktop uses a fixed offset.
    pub utc_offset: fn(u64) -> i64,
    /// Which card the board's screen shows (for `/api/v1/display/frame.bmp`).
    pub display_page: std::sync::atomic::AtomicUsize,
    /// Outstanding "forgot PIN" codes (RAM only: a reboot just means
    /// asking again).
    resets: Mutex<Vec<Reset>>,
    #[cfg(feature = "gate")]
    pub gate: Arc<crate::gate::Gate>,
}

/// A "forgot PIN" code sent to an account's email.
struct Reset {
    account: u32,
    code: String,
    /// Monotonic ms.
    sent: u64,
    tries: u32,
}

/// Codes work this long, and are resent at most this often.
const RESET_VALID_MS: u64 = 15 * 60_000;
const RESET_RESEND_MS: u64 = 60_000;
const RESET_TRIES: u32 = 5;

/// Who is calling.
struct Caller {
    id: u32,
    admin: bool,
}

impl App {
    /// Loads the state's records from `kv` (migrating the schema-1 snapshot
    /// on first boot). Refuses, rather than starting empty, when `meta` is
    /// unreadable.
    pub fn open(kv: Arc<dyn Kv>, limits: Limits) -> Result<Self, Box<dyn std::error::Error>> {
        Self::open_with(kv, limits, GuardLimits::default())
    }

    pub fn open_with(
        kv: Arc<dyn Kv>,
        limits: Limits,
        guard: GuardLimits,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let opened = RecordStore::open(kv.clone(), limits)?;
        Ok(Self {
            inner: Mutex::new(Inner {
                state: opened.state,
                records: opened.store,
                guard: Guard::new(guard),
                quarantined: opened.quarantined,
                migrated: opened.migrated,
                last_flush: 0,
            }),
            dev_origins: Vec::new(),
            kv,
            oauth: None,
            outbox: None,
            public_outbox: None,
            origin: "http://gamematcher.local".into(),
            utc_offset: |_| 0,
            display_page: Default::default(),
            resets: Mutex::new(Vec::new()),
            setup_code: None,
            build: "dev",
            #[cfg(feature = "gate")]
            gate: Arc::new(crate::gate::Gate::default()),
        })
    }

    /// Turns on Mastodon sign-in. The caller runs `oauth.run_once()` in a
    /// loop on a worker thread (outbound HTTPS must not block serving).
    pub fn attach_oauth(&mut self, oauth: Arc<OAuth>) {
        self.oauth = Some(oauth);
        self.sync_providers();
    }

    /// Turns on the household bot. The caller runs `outbox.run_once(now)`
    /// on the same worker thread as OAuth.
    pub fn attach_outbox(&mut self, outbox: Arc<Outbox>) {
        self.outbox = Some(outbox);
    }

    pub fn attach_public_outbox(&mut self, outbox: Arc<Outbox>) {
        self.public_outbox = Some(outbox);
    }

    fn outbox(&self) -> Result<&Outbox, ApiError> {
        self.outbox
            .as_deref()
            .ok_or_else(|| ApiError::new(409, "no_outbox", "This build has no outbound Mastodon"))
    }

    /// Announce only to the networks selected by the host.
    fn announce_plan(&self, id: u32, news: News, now: u64) {
        let inner = self.lock();
        let Ok(p) = inner.state.plan(id) else { return };
        for (outbox, enabled) in [
            (&self.outbox, p.announce),
            (&self.public_outbox, p.announce_public),
        ] {
            if !enabled {
                continue;
            }
            if let Some(o) = outbox {
                let text = announce::plan_post(
                    &inner.state,
                    p,
                    news,
                    &self.origin,
                    now,
                    (self.utc_offset)(now),
                );
                let footer = format!(
                    "
Reply in, maybe or out to this post, or mention me with: in {}
{}/plans/{}",
                    p.id, self.origin, p.id
                );
                let text = format!(
                    "{}{}",
                    announce::fit(&text, 500usize.saturating_sub(footer.chars().count())),
                    footer
                );
                o.enqueue("post", text, None, now);
            }
        }
    }

    /// The morning digest, if it's time and anything is planned.
    fn digest_if_due(&self, state: &State, now: u64) {
        let offset = (self.utc_offset)(now);
        let local = screen::clock::Local::at(now, offset);
        let today = format!("{:04}-{:02}-{:02}", local.year, local.month, local.day);
        let hhmm = format!("{:02}:{:02}", local.hour, local.minute);
        for (bot, public) in [
            (self.outbox.as_deref(), false),
            (self.public_outbox.as_deref(), true),
        ] {
            if let Some(o) = bot {
                if o.digest_due(&today, &hhmm) {
                    if let Some(text) =
                        announce::digest_for(state, &self.origin, now, offset, public)
                    {
                        o.enqueue("digest", text, None, now);
                    }
                }
            }
        }
    }

    fn sync_providers(&self) {
        if let Some(oauth) = &self.oauth {
            let providers = self
                .lock()
                .state
                .providers
                .iter()
                .map(identity::to_provider)
                .collect();
            oauth.set_providers(providers);
        }
    }

    fn oauth(&self) -> Result<&OAuth, ApiError> {
        self.oauth.as_deref().ok_or_else(|| {
            ApiError::new(
                404,
                "no_oauth",
                "Mastodon sign-in isn't available on this build",
            )
        })
    }

    /// The screen's rotation right now.
    pub fn display_deck(&self) -> Vec<DisplayCard> {
        let now = wall().unwrap_or(0);
        screen::deck::build(&self.lock().state, now)
    }

    /// A card ready to draw. `origin` is what QR codes point at.
    pub fn display_frame(
        &self,
        card: DisplayCard,
        page: usize,
        pages: usize,
        online: bool,
        origin: &str,
        name: &str,
    ) -> Frame {
        let now = wall().unwrap_or(0);
        Frame::new(
            card,
            Context {
                now,
                offset: (self.utc_offset)(now),
                page,
                pages,
                online,
                origin: origin.to_string(),
                name: name.to_string(),
                qr: None,
            },
        )
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Writes the records that changed since the last commit.
    fn commit(inner: &mut Inner) -> Result<(), ApiError> {
        let failed = |e: std::io::Error| {
            log::error!("state commit failed: {e}");
            ApiError::new(500, "storage_failed", "Could not save; nothing changed")
        };
        let changes = inner.records.changes(&inner.state).map_err(failed)?;
        if changes.writes.is_empty() {
            return Ok(());
        }
        inner.records.write(changes).map_err(failed)?;
        inner.state.commits += 1;
        inner.state.saved();
        Ok(())
    }

    /// Runs `f` on the state and commits; any error leaves the state as it was.
    fn mutate<R>(&self, f: impl FnOnce(&mut Inner) -> Result<R, ApiError>) -> Result<R, ApiError> {
        let mut inner = self.lock();
        let sp = inner.state.savepoint();
        let result = f(&mut inner).and_then(|r| Self::commit(&mut inner).map(|_| r));
        if result.is_err() {
            inner.state.rollback(sp);
        }
        self.drop_threads(&mut inner);
        self.flush_mail(&mut inner);
        result
    }

    /// Invalid/unlinked incoming messages must not wear flash with empty commits.
    fn mutate_optional<R>(
        &self,
        f: impl FnOnce(&mut Inner) -> Result<Option<R>, ApiError>,
    ) -> Result<Option<R>, ApiError> {
        let mut inner = self.lock();
        let sp = inner.state.savepoint();
        let result = f(&mut inner).and_then(|r| {
            if r.is_some() {
                Self::commit(&mut inner)?;
            }
            Ok(r)
        });
        if result.is_err() {
            inner.state.rollback(sp);
        }
        self.drop_threads(&mut inner);
        self.flush_mail(&mut inner);
        result
    }

    /// Housekeeping, called from the board's main loop: persists session
    /// touches at most once a minute (flash wear).
    pub fn tick(&self) {
        if let Some(now) = wall() {
            self.receive_replies(now);
        }
        let now = uptime_ms();
        let mut inner = self.lock();
        if now.saturating_sub(inner.last_flush) < 60_000 {
            return;
        }
        inner.last_flush = now;
        if let Some(w) = wall() {
            self.digest_if_due(&inner.state, w);
        }
        // Locked-in plans whose time has passed become done (needs a clock).
        let plans_moved = wall().is_some_and(|w| {
            let done = inner.state.advance_plans(w);
            inner.state.send_reminders(w) || done
        });
        let commits = inner.state.commits;
        inner.records.save_commits(commits);
        if !plans_moved && !inner.state.sessions.dirty() {
            return;
        }
        inner.state.sessions.prune(wall());
        if let Err(e) = Self::commit(&mut inner) {
            log::warn!("housekeeping commit: {}", e.message);
        }
        self.drop_threads(&mut inner);
        self.flush_mail(&mut inner);
    }

    fn status(&self, req: &Request<'_>) -> Status {
        let inner = self.lock();
        Status {
            app: "gamematcher".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            build: self.build.into(),
            setup_needed: inner.state.accounts.is_empty(),
            signup_open: !inner.state.signup_closed,
            clock_synced: wall().is_some(),
            setup_code_required: self.setup_code.is_some(),
            secure: req.secure,
            providers: if inner.state.accounts.is_empty() || self.oauth.is_none() {
                Vec::new()
            } else {
                inner
                    .state
                    .providers
                    .iter()
                    .map(|p| ProviderButton {
                        id: p.id,
                        name: p.name.clone(),
                    })
                    .collect()
            },
            bot: self
                .outbox
                .as_ref()
                .and_then(|o| o.handle())
                .unwrap_or_default(),
            mail: self.outbox.as_ref().is_some_and(|o| o.mail_ready()),
            public_bot: self
                .public_outbox
                .as_ref()
                .and_then(|o| o.handle())
                .unwrap_or_default(),
        }
    }

    fn route(&self, req: &Request<'_>, reply: &mut Reply<'_>) -> Result<(), ApiError> {
        let path = req.path;
        if path == "/auth/callback" && req.method == "GET" {
            // The instance sends the browser back here; continue on the
            // "finishing" page, which polls the ticket.
            let location = match self.oauth().and_then(|o| o.callback(req)) {
                Ok(ticket) => format!("/signin/finishing?t={ticket}"),
                Err(e) => format!(
                    "/signin?error={}",
                    miniframework::fetch::percent_encode(&e.message)
                ),
            };
            reply.bytes(302, "text/plain; charset=utf-8", b"");
            reply.header("Location", location);
            reply.header("Cache-Control", "no-store");
            return Ok(());
        }
        if let Some(rest) = path.strip_prefix("/cal/") {
            if req.method == "GET" {
                self.feed_route(rest, reply)?;
            }
            return Ok(());
        }
        if !path.starts_with("/api/v1/") {
            return Ok(());
        }
        require_same_origin(req, &self.dev_origins)?;
        let now = wall().unwrap_or(0);
        match (req.method, path) {
            ("GET", shoji_ui::PATH) => reply.wire(req, &self.shoji(req)?),
            ("GET", "/api/v1/status") => reply.wire(req, &self.status(req)),

            ("POST", "/api/v1/setup") => {
                let new: NewAccount = req.decode()?;
                if let Some(code) = self.setup_code {
                    if new.setup_code != code {
                        return Err(ApiError::new(403, "wrong_setup_code", "Wrong setup code"));
                    }
                }
                let me = self.mutate(|inner| {
                    let id = inner
                        .state
                        .setup(&new.email, &new.display_name, &new.pin, now)?;
                    Self::sign_in(inner, id, req, reply)?;
                    Self::me(&inner.state, id)
                })?;
                log::info!("first-run setup: admin account {} created", me.id);
                reply.wire_status(req, 201, &me);
            }

            ("POST", "/api/v1/auth/signup") => {
                let new: NewAccount = req.decode()?;
                let me = self.mutate(|inner| {
                    let id = inner
                        .state
                        .signup(&new.email, &new.display_name, &new.pin, now)?;
                    Self::sign_in(inner, id, req, reply)?;
                    Self::me(&inner.state, id)
                })?;
                reply.wire_status(req, 201, &me);
            }

            ("POST", "/api/v1/auth/pin-reset") => {
                let body: PinResetStart = req.decode()?;
                self.start_reset(&body.email)?;
                reply.wire(req, &Done { ok: true });
            }

            ("POST", "/api/v1/auth/pin-reset/confirm") => {
                let body: PinResetConfirm = req.decode()?;
                let me = self.finish_reset(&body, req, reply)?;
                reply.wire(req, &me);
            }

            ("POST", "/api/v1/invite") => {
                let c = self.caller(req)?;
                let to = Self::addresses(&req.decode()?)?;
                let o = self.mailer()?;
                let emails: Vec<mail::Email> = {
                    let inner = self.lock();
                    if inner.state.signup_closed && !c.admin {
                        return Err(ApiError::new(
                            403,
                            "signup_closed",
                            "Sign-up is closed; ask an admin to add them",
                        ));
                    }
                    to.iter()
                        .map(|a| mail::site_invite(&inner.state, c.id, a, &self.origin))
                        .collect()
                };
                let sent = emails
                    .into_iter()
                    .filter(|e| o.email(e.clone(), now))
                    .count() as u32;
                reply.wire(req, &Sent { sent });
            }

            ("POST", "/api/v1/auth/pin") => {
                let body: PinSignIn = req.decode()?;
                let me = self.pin_sign_in(&body, req, reply)?;
                reply.wire(req, &me);
            }

            ("POST", "/api/v1/auth/logout") => {
                let all = req.param("all").is_some_and(|v| v != "0");
                let caller = self.caller(req).ok();
                self.mutate(|inner| {
                    match (all, caller) {
                        (true, Some(c)) => {
                            inner.state.sessions.revoke_subject(c.id);
                        }
                        _ => {
                            inner.state.sessions.revoke(req);
                        }
                    }
                    Ok(())
                })?;
                reply.header(
                    "Set-Cookie",
                    self.lock().state.sessions.clear_cookie(req.secure),
                );
                reply.wire(req, &Done { ok: true });
            }

            ("POST", "/api/v1/auth/oauth/start") => {
                let start: OAuthStart = req.decode()?;
                let intent = if start.link {
                    format!("link:{}", self.caller(req)?.id)
                } else {
                    format!("login:{}", start.provider)
                };
                self.lock().state.provider(start.provider)?;
                let host = req.header("Host").trim();
                let origin = format!("{}://{host}", if req.secure { "https" } else { "http" });
                let oauth = self.oauth()?;
                let ticket = oauth.start(&start.provider.to_string(), &origin, intent)?;
                reply.header("Set-Cookie", oauth.cookie(&ticket, req.secure));
                reply.wire(req, &OAuthTicket { ticket });
            }

            ("DELETE", "/api/v1/me/mastodon") => {
                let c = self.caller(req)?;
                self.mutate(|inner| inner.state.unlink_identity(c.id))?;
                reply.wire(req, &Done { ok: true });
            }

            ("GET", "/api/v1/admin/providers") => {
                self.admin(req)?;
                let list = views::providers(&self.lock().state);
                reply.wire(req, &list);
            }

            ("POST", "/api/v1/admin/providers") => {
                self.admin(req)?;
                let input: ProviderInput = req.decode()?;
                self.mutate(|inner| inner.state.add_provider(&input))?;
                self.sync_providers();
                let list = views::providers(&self.lock().state);
                reply.wire_status(req, 201, &list);
            }

            ("GET", "/api/v1/display") => {
                // For remote displays: the cards, first names only.
                let deck = DisplayDeck {
                    cards: self.display_deck(),
                    generated: wall().unwrap_or(0),
                };
                reply.wire(req, &deck);
            }

            ("GET", "/api/v1/display/frame.bmp") => {
                // Exactly what the board's screen draws, rendered a strip at a
                // time as it's sent: `?card=N`, or the card showing now.
                let cards = self.display_deck();
                let shown = self.display_page.load(std::sync::atomic::Ordering::Relaxed);
                let page = req.param_num::<usize>("card")?.unwrap_or(shown) % cards.len();
                let host = req.header("Host").trim();
                let origin = format!("{}://{host}", if req.secure { "https" } else { "http" });
                let pages = cards.len();
                let card = cards.into_iter().nth(page).expect("page is in range");
                let frame = self.display_frame(card, page, pages, true, &origin, host);
                reply.stream(
                    200,
                    "image/bmp",
                    screen::BMP_LEN,
                    Box::new(BmpStream::new(frame)),
                );
                reply.header("Cache-Control", "no-store");
            }

            ("GET", "/api/v1/me/summary") => {
                let c = self.caller(req)?;
                let inner = self.lock();
                let st = &inner.state;
                let awaiting = st
                    .plans
                    .iter()
                    .filter(|p| {
                        p.status == crate::plans::OPEN
                            && !p.responses.iter().any(|r| r.account == c.id)
                    })
                    .count() as u32;
                let latest = st
                    .account(c.id)
                    .and_then(|a| a.notifications.first())
                    .map_or(0, |n| n.id);
                reply.wire(
                    req,
                    &Summary {
                        unread: st.unread(c.id),
                        awaiting,
                        latest,
                    },
                );
            }

            ("GET", "/api/v1/notifications") => {
                let c = self.caller(req)?;
                let list = views::notifications(&self.lock().state, c.id);
                reply.wire(req, &list);
            }

            ("POST", "/api/v1/notifications/read") => {
                let c = self.caller(req)?;
                let mark: MarkRead = req.decode()?;
                let changed = self.lock().state.mark_read(c.id, mark.up_to);
                if changed {
                    // Read flags aren't worth a flash write of their own.
                    self.mutate(|_| Ok(()))?;
                }
                reply.wire(req, &Done { ok: true });
            }

            ("GET", "/api/v1/me/feed") => {
                let c = self.caller(req)?;
                let enabled = self
                    .lock()
                    .state
                    .account(c.id)
                    .is_some_and(|a| !a.feed_hash.is_empty());
                reply.wire(
                    req,
                    &FeedUrl {
                        enabled,
                        ..Default::default()
                    },
                );
            }

            ("POST" | "DELETE", "/api/v1/me/feed") => {
                let c = self.caller(req)?;
                let token = (req.method == "POST").then(new_token).transpose()?;
                self.mutate(|inner| {
                    inner.state.account_mut(c.id)?.feed_hash =
                        token.as_deref().map(hash_hex).unwrap_or_default();
                    Ok(())
                })?;
                reply.wire(
                    req,
                    &feed_url(req, token.as_deref().map(|t| format!("/cal/{t}.ics"))),
                );
            }

            ("GET", "/api/v1/admin/house-feed") => {
                self.admin(req)?;
                let enabled = !self.lock().state.house_feed_hash.is_empty();
                reply.wire(
                    req,
                    &FeedUrl {
                        enabled,
                        ..Default::default()
                    },
                );
            }

            ("POST" | "DELETE", "/api/v1/admin/house-feed") => {
                self.admin(req)?;
                let token = (req.method == "POST").then(new_token).transpose()?;
                self.mutate(|inner| {
                    inner.state.house_feed_hash =
                        token.as_deref().map(hash_hex).unwrap_or_default();
                    Ok(())
                })?;
                reply.wire(
                    req,
                    &feed_url(req, token.as_deref().map(|t| format!("/cal/house/{t}.ics"))),
                );
            }

            ("GET", "/api/v1/me") => {
                let c = self.caller(req)?;
                let me = Self::me(&self.lock().state, c.id)?;
                reply.wire(req, &me);
            }

            ("PATCH", "/api/v1/me") => {
                let c = self.caller(req)?;
                let update: MeUpdate = req.decode()?;
                let me = self.mutate(|inner| {
                    if let Some(name) = &update.display_name {
                        let name = state::normalize_name(name)?;
                        inner.state.account_mut(c.id)?.display_name = name;
                    }
                    if let Some(on) = update.email_notify {
                        inner.state.account_mut(c.id)?.email_off = !on;
                    }
                    Self::me(&inner.state, c.id)
                })?;
                reply.wire(req, &me);
            }

            ("PUT", "/api/v1/me/pin") => {
                let c = self.caller(req)?;
                let change: PinChange = req.decode()?;
                self.mutate(|inner| {
                    inner
                        .state
                        .change_pin(c.id, &change.current, &change.new_pin)
                })?;
                reply.wire(req, &Done { ok: true });
            }

            ("GET", "/api/v1/users") => {
                self.caller(req)?;
                let inner = self.lock();
                let users = inner
                    .state
                    .accounts
                    .iter()
                    .filter(|a| !a.disabled)
                    .map(|a| UserSummary {
                        id: a.id,
                        display_name: a.display_name.clone(),
                        role: state::role(a).into(),
                    })
                    .collect();
                reply.wire(req, &UserList { users });
            }

            ("GET", "/api/v1/admin/users") => {
                self.admin(req)?;
                let mono = uptime_ms();
                let mut inner = self.lock();
                let Inner { state, guard, .. } = &mut *inner;
                let users = state
                    .accounts
                    .iter()
                    .map(|a| {
                        let session_seen = state
                            .sessions
                            .records()
                            .iter()
                            .filter(|r| r.subject == a.id)
                            .map(|r| r.last_seen)
                            .max()
                            .unwrap_or(0);
                        AdminUser {
                            id: a.id,
                            email: a.email.clone(),
                            display_name: a.display_name.clone(),
                            role: state::role(a).into(),
                            disabled: a.disabled,
                            has_pin: !a.pin.is_empty(),
                            sessions: state.sessions.count(a.id) as u32,
                            created: a.created,
                            last_seen: a.last_seen.max(session_seen),
                            locked_secs: guard.wait(Some(a.id), mono).div_ceil(1000) as u32,
                            mastodon: a
                                .mastodon
                                .as_ref()
                                .map(|m| m.handle.clone())
                                .unwrap_or_default(),
                        }
                    })
                    .collect();
                reply.wire(req, &AdminUserList { users });
            }

            (method, _) if path.starts_with("/api/v1/admin/mail") => {
                let rest = &path["/api/v1/admin/mail".len()..];
                self.mail_route(method, rest, req, reply, now)?;
            }

            ("GET", "/api/v1/admin/delivery") => {
                self.admin(req)?;
                reply.wire(
                    req,
                    &DeliveryStatus {
                        household: self.outbox.as_ref().map(|o| o.view()).unwrap_or_default(),
                        public: self
                            .public_outbox
                            .as_ref()
                            .map(|o| o.view())
                            .unwrap_or_default(),
                        mail: self
                            .outbox
                            .as_ref()
                            .map(|o| o.mail_view())
                            .unwrap_or_default(),
                    },
                );
            }

            (method, _) if path.starts_with("/api/v1/admin/public-bot") => {
                let rest = &path["/api/v1/admin/public-bot".len()..];
                self.bot_route(method, rest, req, reply, now, true)?;
            }

            (method, _) if path.starts_with("/api/v1/admin/bot") => {
                let rest = &path["/api/v1/admin/bot".len()..];
                self.bot_route(method, rest, req, reply, now, false)?;
            }

            ("GET", "/api/v1/admin/settings") => {
                self.admin(req)?;
                let open = !self.lock().state.signup_closed;
                reply.wire(req, &Settings { signup_open: open });
            }

            ("PATCH", "/api/v1/admin/settings") => {
                self.admin(req)?;
                let update: SettingsUpdate = req.decode()?;
                let open = self.mutate(|inner| {
                    if let Some(open) = update.signup_open {
                        inner.state.signup_closed = !open;
                    }
                    Ok(!inner.state.signup_closed)
                })?;
                reply.wire(req, &Settings { signup_open: open });
            }

            ("GET", "/api/v1/admin/storage") => {
                self.admin(req)?;
                let inner = self.lock();
                reply.wire(
                    req,
                    &StorageInfo {
                        generation: inner.state.commits,
                        snapshot_bytes: 0,
                        commits: inner.state.commits,
                        accounts: inner.state.accounts.len() as u32,
                        max_accounts: inner.state.limits.accounts as u32,
                        sessions: inner.state.sessions.records().len() as u32,
                        max_sessions: inner.state.limits.sessions as u32,
                        loaded_slot: 0,
                        fallback_used: false,
                        records: inner.records.records(),
                        last_commit_bytes: inner.records.last_commit_bytes,
                        max_commit_bytes: inner.records.max_commit_bytes,
                        quarantined: inner.quarantined.clone(),
                        migrated: inner.migrated,
                    },
                );
            }

            #[cfg(feature = "gate")]
            ("GET", "/api/v1/gate") => reply.wire(req, &self.gate.stats()),
            #[cfg(feature = "gate")]
            ("POST", "/api/v1/gate") => {
                let secs = req.param_num::<u64>("secs")?.unwrap_or(300).min(3600);
                self.gate.start(secs);
                reply.wire_status(req, 202, &self.gate.stats());
            }

            (method, _) if path.starts_with("/api/v1/admin/users/") => {
                let id: u32 = path["/api/v1/admin/users/".len()..]
                    .parse()
                    .map_err(|_| ApiError::not_found("No such account"))?;
                if method != "PATCH" {
                    return Err(ApiError::new(405, "method", "Use PATCH"));
                }
                let actor = self.admin(req)?;
                let u: AdminUserUpdate = req.decode()?;
                self.mutate(|inner| {
                    inner.state.admin_update(actor.id, id, &u)?;
                    if u.pin.is_some() {
                        inner.guard.clear(id);
                    }
                    Ok(())
                })?;
                reply.wire(req, &Done { ok: true });
            }

            ("GET", "/api/v1/games") => {
                let c = self.caller(req)?;
                let archived = req.param("archived").is_some_and(|v| v != "0");
                let list = views::games(&self.lock().state, c.id, archived);
                reply.wire(req, &list);
            }

            ("POST", "/api/v1/games") => {
                let c = self.caller(req)?;
                let input: GameInput = req.decode()?;
                let added = self.mutate(|inner| {
                    let id = inner.state.add_game(c.id, &input, now)?;
                    let game = inner.state.game(id).expect("just added");
                    Ok(views::game(&inner.state, game, c.id))
                });
                match added {
                    Ok(view) => reply.wire_status(req, 201, &view),
                    Err(e) => {
                        // Lets the UI jump to the game that already exists.
                        let existing = input
                            .title
                            .as_deref()
                            .and_then(|t| self.lock().state.game_titled(t, 0).map(|g| g.id));
                        if let (Some(id), "duplicate_title") = (existing, e.code) {
                            reply.header("X-Existing-Id", id.to_string());
                        }
                        return Err(e);
                    }
                }
            }

            ("GET", "/api/v1/plans") => {
                let c = self.caller(req)?;
                let status = req
                    .param("status")
                    .map_or_else(|| "open,on".to_string(), |s| s.into_owned());
                if !views::valid_statuses(&status) {
                    return Err(ApiError::bad_request(
                        "status: open, on, done, cancelled (comma separated)",
                    ));
                }
                let list = views::plans(&self.lock().state, c.id, &status);
                reply.wire(req, &list);
            }

            ("POST", "/api/v1/plans") => {
                let c = self.caller(req)?;
                let input: PlanInput = req.decode()?;
                let view = self.mutate(|inner| {
                    let id = inner
                        .state
                        .create_series(c.id, &input, now, self.utc_offset)?;
                    Ok(views::plan(&inner.state, inner.state.plan(id)?, c.id))
                })?;
                let ids = if view.series.is_empty() {
                    vec![view.id]
                } else {
                    view.series.clone()
                };
                for id in ids {
                    self.announce_plan(id, News::New, now);
                }
                reply.wire_status(req, 201, &view);
            }

            (method, _) if path.starts_with("/api/v1/games/") => {
                self.game_route(method, &path["/api/v1/games/".len()..], req, reply, now)?;
            }

            (method, _) if path.starts_with("/api/v1/plans/") => {
                self.plan_route(method, &path["/api/v1/plans/".len()..], req, reply, now)?;
            }

            ("GET", _) if path.starts_with("/api/v1/auth/oauth/") => {
                let ticket = &path["/api/v1/auth/oauth/".len()..];
                let status = self.oauth_status(req, reply, ticket)?;
                reply.wire(req, &status);
            }

            (method, _) if path.starts_with("/api/v1/admin/providers/") => {
                let id = parse_id(
                    &path["/api/v1/admin/providers/".len()..],
                    "No such instance",
                )?;
                self.admin(req)?;
                match method {
                    "PATCH" => {
                        let input: ProviderInput = req.decode()?;
                        self.mutate(|inner| inner.state.edit_provider(id, &input))?;
                    }
                    "DELETE" => self.mutate(|inner| inner.state.delete_provider(id))?,
                    _ => return Err(no_route()),
                }
                self.sync_providers();
                let list = views::providers(&self.lock().state);
                reply.wire(req, &list);
            }

            (method, _) if path.starts_with("/api/v1/admin/games/") => {
                let parts: Vec<&str> = path["/api/v1/admin/games/".len()..].split('/').collect();
                let id = parse_id(parts[0], "No such game")?;
                self.admin(req)?;
                match (method, &parts[1..]) {
                    ("POST", ["merge"]) => {
                        let merge: Merge = req.decode()?;
                        self.mutate(|inner| inner.state.merge_games(id, merge.into))?;
                        reply.wire(req, &Done { ok: true });
                    }
                    ("DELETE", []) => {
                        let deleted = self.mutate(|inner| inner.state.delete_game(id))?;
                        // ok=false: a plan uses it, so it was archived instead.
                        reply.wire(req, &Done { ok: deleted });
                    }
                    _ => return Err(no_route()),
                }
            }

            _ => {}
        }
        Ok(())
    }
}

impl Service for App {
    fn handle(&self, req: &Request<'_>, reply: &mut Reply<'_>) {
        if let Err(e) = self.route(req, reply) {
            reply.fail(req, &e);
        }
    }

    fn schemas(&self) -> Vec<&'static Schema> {
        let schemas = vec![
            Status::SCHEMA,
            NewAccount::SCHEMA,
            PinSignIn::SCHEMA,
            Me::SCHEMA,
            MeUpdate::SCHEMA,
            PinChange::SCHEMA,
            UserList::SCHEMA,
            AdminUserList::SCHEMA,
            AdminUserUpdate::SCHEMA,
            Settings::SCHEMA,
            SettingsUpdate::SCHEMA,
            StorageInfo::SCHEMA,
            Done::SCHEMA,
            GameList::SCHEMA,
            GameDetail::SCHEMA,
            GameView::SCHEMA,
            GameInput::SCHEMA,
            Merge::SCHEMA,
            PlanList::SCHEMA,
            PlanView::SCHEMA,
            PlanInput::SCHEMA,
            PostGameReport::SCHEMA,
            DeliveryStatus::SCHEMA,
            ResponseInput::SCHEMA,
            LockIn::SCHEMA,
            HandOver::SCHEMA,
            CommentList::SCHEMA,
            CommentInput::SCHEMA,
            NotificationList::SCHEMA,
            MarkRead::SCHEMA,
            Summary::SCHEMA,
            FeedUrl::SCHEMA,
            ProviderList::SCHEMA,
            ProviderInput::SCHEMA,
            OAuthStart::SCHEMA,
            OAuthTicket::SCHEMA,
            OAuthStatus::SCHEMA,
            DisplayDeck::SCHEMA,
            BotView::SCHEMA,
            BotSetup::SCHEMA,
            BotSettings::SCHEMA,
            MailView::SCHEMA,
            MailSetup::SCHEMA,
            InviteEmails::SCHEMA,
            Sent::SCHEMA,
            PinResetStart::SCHEMA,
            PinResetConfirm::SCHEMA,
        ];
        #[cfg(feature = "gate")]
        let schemas = [schemas, vec![crate::gate::GateStats::SCHEMA]].concat();
        schemas
    }

    fn metrics(&self) -> Vec<(&'static str, f64)> {
        let inner = self.lock();
        vec![
            ("gm_accounts", inner.state.accounts.len() as f64),
            ("gm_sessions", inner.state.sessions.records().len() as f64),
            ("gm_commits", inner.state.commits as f64),
            (
                "gm_last_commit_bytes",
                inner.records.last_commit_bytes as f64,
            ),
            ("gm_max_commit_bytes", inner.records.max_commit_bytes as f64),
            ("gm_games", inner.state.games.len() as f64),
            ("gm_plans", inner.state.plans.len() as f64),
            ("gm_comments", inner.state.comment_total() as f64),
        ]
    }

    fn checks(&self) -> Vec<Check> {
        let inner = self.lock();
        let limits = &inner.state.limits;
        let slot = if inner.quarantined.is_empty() {
            Check::new("store.records", CheckStatus::Ok, "Every record loaded")
        } else {
            Check::new(
                "store.records",
                CheckStatus::Warn,
                format!(
                    "{} record(s) failed to load: {}",
                    inner.quarantined.len(),
                    inner.quarantined.join("; ")
                ),
            )
        };
        vec![
            slot.runbook("storage"),
            Check::usage(
                "store.accounts",
                "Accounts",
                inner.state.accounts.len() as f64,
                limits.accounts as f64,
                80.0,
                95.0,
            ),
            Check::usage(
                "store.games",
                "Games",
                inner.state.games.len() as f64,
                limits.games as f64,
                80.0,
                95.0,
            ),
        ]
    }
}

fn parse_id(raw: &str, missing: &str) -> Result<u32, ApiError> {
    raw.parse()
        .map_err(|_| ApiError::not_found(missing.to_string()))
}

fn no_route() -> ApiError {
    ApiError::new(405, "no_route", "No such action here")
}

/// A fresh 128-bit calendar token.
fn new_token() -> Result<String, ApiError> {
    miniframework::session::random_token()
        .map_err(|_| ApiError::new(500, "no_randomness", "No random source"))
}

fn hash_hex(token: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Constant-time comparison of two hex digests.
fn same_hex(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// A feed URL on the origin the caller used (`gamematcher.local` or the
/// board's IP, http or https), or "off" when `path` is None.
fn feed_url(req: &Request<'_>, path: Option<String>) -> FeedUrl {
    let Some(path) = path else {
        return FeedUrl::default();
    };
    let host = req.header("Host").trim();
    let scheme = if req.secure { "https" } else { "http" };
    FeedUrl {
        url: format!("{scheme}://{host}{path}"),
        webcal: format!("webcal://{host}{path}"),
        enabled: true,
    }
}

#[cfg(test)]
mod reminder_delivery_tests {
    use super::*;
    use crate::outbound::{StoredBot, StoredMail};
    use miniframework::fetch::{Fetch, Fetched};
    use miniframework::kv::MemKv;

    struct Offline;
    impl Fetch for Offline {
        fn get(&self, _: &str, _: &str, _: usize) -> std::io::Result<Fetched> {
            panic!("delivery should only queue work");
        }
    }

    #[test]
    fn reminders_queue_individual_direct_messages_and_email_independently() {
        let kv: Arc<dyn Kv> = Arc::new(MemKv::default());
        kv.set(
            "bot",
            &wire::to_vec(
                Format::CborInt,
                &StoredBot {
                    instance: "https://home.local".into(),
                    token: "test".into(),
                    handle: "@games@home.local".into(),
                    anchor: "household-ca".into(),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap();
        kv.set(
            "mail",
            &wire::to_vec(
                Format::CborInt,
                &StoredMail {
                    api_key: "test".into(),
                    sender_email: "games@example.com".into(),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap();
        let fetch = Arc::new(Offline);
        let outbox = Arc::new(Outbox::open(kv.clone(), fetch.clone(), fetch));
        let mut app = App::open(
            kv.clone(),
            Limits {
                pin_rounds: 2,
                ..Limits::board()
            },
        )
        .unwrap();
        app.attach_outbox(outbox.clone());
        let now = wall().unwrap();
        let mut inner = app.lock();
        let s = &mut inner.state;
        let host = s.setup("host@example.com", "Host", "1234", now).unwrap();
        let guest = s.signup("guest@example.com", "Guest", "1234", now).unwrap();
        let maybe = s.signup("maybe@example.com", "Maybe", "1234", now).unwrap();
        for id in [host, guest, maybe] {
            s.account_mut(id).unwrap().mastodon = Some(StoredIdentity {
                host: "home.local".into(),
                handle: format!("@person{id}@home.local"),
                ..Default::default()
            });
        }
        s.account_mut(guest).unwrap().email_off = true;
        let game = s
            .add_game(
                host,
                &GameInput {
                    title: Some("Catan".into()),
                    ..Default::default()
                },
                now,
            )
            .unwrap();
        let plan = s
            .create_plan(
                host,
                &PlanInput {
                    games: Some(vec![game]),
                    times: Some(vec![TimeInput {
                        id: 0,
                        start: now + 900,
                        end: 0,
                    }]),
                    ..Default::default()
                },
                now,
            )
            .unwrap();
        for (id, overall) in [(host, "in"), (guest, "in"), (maybe, "maybe")] {
            s.respond(
                id,
                plan,
                &ResponseInput {
                    overall: overall.into(),
                    ..Default::default()
                },
                now,
            )
            .unwrap();
        }
        let time = s.plan(plan).unwrap().times[0].id;
        s.lock_plan(
            host,
            plan,
            &LockIn {
                time,
                games: vec![],
            },
            now,
        )
        .unwrap();
        s.mail.clear();
        assert!(s.send_reminders(now));
        app.flush_mail(&mut inner);
        let jobs = outbox.view().jobs;
        assert_eq!(jobs.iter().filter(|j| j.kind == "email").count(), 1);
        let dms: Vec<_> = jobs.iter().filter(|j| j.kind == "dm").collect();
        assert_eq!(dms.len(), 2, "host once, attendee once, no maybe");
        assert!(dms
            .iter()
            .any(|j| j.text.starts_with(&format!("@person{guest}@home.local"))));
        drop(inner);
        let stored: crate::outbound::StoredOutbox =
            wire::decode(Format::CborInt, &kv.get("outbox").unwrap()).unwrap();
        assert!(stored
            .jobs
            .iter()
            .filter(|j| j.kind == "dm")
            .all(|j| j.visibility == "direct"));
    }
}

#[cfg(test)]
#[path = "feature_tests.rs"]
mod feature_tests;
