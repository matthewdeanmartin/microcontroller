//! Signing in: PINs, sessions and Mastodon.
use super::*;

impl App {
    pub(super) fn caller(&self, req: &Request<'_>) -> Result<Caller, ApiError> {
        let mut inner = self.lock();
        let id = inner
            .state
            .sessions
            .check(req, wall())
            .ok_or_else(|| ApiError::unauthorized("Sign in first"))?;
        match inner.state.account(id) {
            Some(a) if !a.disabled => Ok(Caller { id, admin: a.admin }),
            _ => {
                inner.state.sessions.revoke(req);
                Err(ApiError::unauthorized("Sign in first"))
            }
        }
    }

    pub(super) fn admin(&self, req: &Request<'_>) -> Result<Caller, ApiError> {
        let caller = self.caller(req)?;
        if caller.admin {
            Ok(caller)
        } else {
            Err(ApiError::new(
                403,
                "admin_only",
                "Only an admin can do that",
            ))
        }
    }

    pub(super) fn me(state: &State, id: u32) -> Result<Me, ApiError> {
        let a = state
            .account(id)
            .ok_or_else(|| ApiError::unauthorized("Sign in first"))?;
        Ok(Me {
            id: a.id,
            email: a.email.clone(),
            display_name: a.display_name.clone(),
            role: state::role(a).into(),
            has_pin: !a.pin.is_empty(),
            sessions: state.sessions.count(id) as u32,
            created: a.created,
            email_notify: !a.email.is_empty() && !a.email_off,
            mastodon: a
                .mastodon
                .as_ref()
                .map(|m| m.handle.clone())
                .unwrap_or_default(),
        })
    }

    /// Starts a session for `id` and sets its cookie.
    pub(super) fn sign_in(
        inner: &mut Inner,
        id: u32,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
    ) -> Result<(), ApiError> {
        let now = wall();
        let token = inner
            .state
            .sessions
            .create(id, now)
            .map_err(|_| ApiError::new(500, "no_randomness", "No random source"))?;
        if let (Some(now), Ok(a)) = (now, inner.state.account_mut(id)) {
            a.last_seen = now;
        }
        reply.header(
            "Set-Cookie",
            inner.state.sessions.set_cookie(&token, req.secure),
        );
        Ok(())
    }

    /// Where a Mastodon sign-in stands. When the framework hands over the
    /// identity, this is where it becomes a session (or a link).
    pub(super) fn oauth_status(
        &self,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
        ticket: &str,
    ) -> Result<OAuthStatus, ApiError> {
        let status = |state: &str| OAuthStatus {
            state: state.into(),
            ..Default::default()
        };
        Ok(match self.oauth()?.poll(req, ticket) {
            Poll::Waiting => status("waiting"),
            Poll::Redirect(location) => OAuthStatus {
                location,
                ..status("redirect")
            },
            Poll::Failed(message) => OAuthStatus {
                message,
                ..status("failed")
            },
            Poll::Done(identity, intent) => {
                let now = wall().unwrap_or(0);
                let outcome = if let Some(account) = intent.strip_prefix("link:") {
                    let account: u32 = account.parse().unwrap_or(0);
                    self.mutate(|inner| inner.state.link_identity(account, &identity))
                        .map(|_| "linked")
                } else {
                    let provider: u32 = intent
                        .strip_prefix("login:")
                        .and_then(|p| p.parse().ok())
                        .unwrap_or(0);
                    self.mutate(|inner| {
                        let id = inner.state.sign_in_with(provider, &identity, now)?;
                        Self::sign_in(inner, id, req, reply)
                    })
                    .map(|_| "signed_in")
                };
                match outcome {
                    Ok(result) => {
                        log::info!("Mastodon sign-in: {} ({result})", identity.handle);
                        OAuthStatus {
                            result: result.into(),
                            ..status("done")
                        }
                    }
                    Err(e) => OAuthStatus {
                        message: e.message,
                        ..status("failed")
                    },
                }
            }
        })
    }

    pub(super) fn pin_sign_in(
        &self,
        body: &PinSignIn,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
    ) -> Result<Me, ApiError> {
        let mono = uptime_ms();
        let wrong = || ApiError::new(401, "wrong_pin", "Wrong email or PIN");
        let mut inner = self.lock();
        let account = inner
            .state
            .by_email(&body.email)
            .map(|a| (a.id, a.pin.clone(), a.disabled));
        let wait = inner.guard.wait(account.as_ref().map(|a| a.0), mono);
        if wait > 0 {
            let secs = wait.div_ceil(1000);
            reply.header("Retry-After", secs.to_string());
            return Err(ApiError::new(
                429,
                "locked",
                format!("Too many wrong PINs. Try again in {secs} s"),
            ));
        }
        let Some((id, stored, disabled)) = account else {
            pin::verify(&body.pin, DUMMY_PIN);
            inner.guard.failed(None, mono);
            return Err(wrong());
        };
        if stored.is_empty() || !pin::verify(&body.pin, &stored) {
            inner.guard.failed(Some(id), mono);
            return Err(wrong());
        }
        if disabled {
            return Err(ApiError::new(403, "disabled", "This account is disabled"));
        }
        inner.guard.succeeded(id);
        drop(inner);
        self.mutate(|inner| {
            Self::sign_in(inner, id, req, reply)?;
            Self::me(&inner.state, id)
        })
    }
}
