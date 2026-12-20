use crate::accounts::{household_address, password_long_enough, Accounts};
use miniframework::{Reply, Request, Service};
use std::{
    io,
    sync::{Arc, Mutex},
};

pub struct Web {
    accounts: Option<Arc<Accounts>>,
    provisioning: Mutex<()>,
    mail: crate::api::MailApi,
}
impl Web {
    pub fn with_store(
        accounts: Option<Arc<Accounts>>,
        store: Option<Arc<crate::store::Store>>,
    ) -> Self {
        Self {
            accounts,
            provisioning: Mutex::new(()),
            mail: crate::api::MailApi::new(store),
        }
    }
    pub fn new(accounts: Option<Arc<Accounts>>) -> Self {
        Self {
            accounts,
            provisioning: Mutex::new(()),
            mail: crate::api::MailApi::new(None),
        }
    }
}
#[derive(serde::Deserialize)]
struct Form {
    address: String,
    password: String,
    confirm: String,
}

impl Service for Web {
    fn https_required(&self) -> bool {
        true
    }
    fn handle(&self, req: &Request<'_>, reply: &mut Reply<'_>) {
        if req.path.starts_with("/mail-api/") {
            self.mail.handle(self.accounts.as_deref(), req, reply);
            return;
        }
        if req.path != "/setup" {
            return;
        }
        let text = |r: &mut Reply<'_>, status, msg: &str| {
            r.bytes(status, "text/plain; charset=utf-8", msg.as_bytes())
        };
        if !req.secure {
            return text(reply, 403, "Use HTTPS for account setup.");
        }
        let Some(accounts) = &self.accounts else {
            return text(reply, 503, "Mail storage is unavailable.");
        };
        let Ok(_guard) = self.provisioning.try_lock() else {
            return text(reply, 409, "Setup is in progress.");
        };
        match accounts.has_owner() {
            Ok(true) => return text(reply, 409, "The household owner has already been set up."),
            Err(_) => return text(reply, 503, "Account storage is unavailable."),
            Ok(false) => {}
        }
        if req.method == "GET" {
            reply.bytes(
                200,
                "text/html; charset=utf-8",
                include_bytes!("../web/setup.html"),
            );
            return;
        }
        if req.method != "POST" {
            reply.header("Allow", "GET, POST");
            return text(reply, 405, "Use GET or POST.");
        }
        if miniframework::session::require_same_origin(req, &[]).is_err() {
            return text(reply, 403, "Submit the form from this server.");
        }
        if req.header("Content-Type").split(';').next() != Some("application/x-www-form-urlencoded")
        {
            return text(reply, 415, "Use the setup form.");
        }
        if req.body.len() > 4096 {
            return text(reply, 413, "Form too large.");
        }
        let Ok(form) = serde_urlencoded::from_bytes::<Form>(req.body) else {
            return text(reply, 400, "Invalid setup form.");
        };
        if household_address(&form.address).is_none()
            || !password_long_enough(&form.password)
            || form.password.len() > 256
            || form.password != form.confirm
        {
            return text(
                reply,
                400,
                "Enter a name like matt or matt@home.local and matching passwords of at least 4 characters (maximum 256 bytes).",
            );
        }
        match accounts.provision(&form.address, &form.password) {
            Ok(()) => text(
                reply,
                201,
                "Your account is ready. Sign in with your name and password.",
            ),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => text(
                reply,
                409,
                "This address or household owner already exists.",
            ),
            Err(_) => text(
                reply,
                503,
                "Could not save the account. Check mail storage.",
            ),
        }
    }
}
