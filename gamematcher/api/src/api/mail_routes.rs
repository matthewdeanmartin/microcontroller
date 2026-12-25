//! Mail: invitations, PIN resets and the outbox.
use super::*;

impl App {
    /// Queues email and private Mastodon deliveries from the last change.
    pub(super) fn flush_mail(&self, inner: &mut Inner) {
        let pending = std::mem::take(&mut inner.state.mail);
        let (Some(o), Some(now)) = (&self.outbox, wall()) else {
            return;
        };
        if pending.is_empty() {
            return;
        }
        let offset = (self.utc_offset)(now);
        for n in &pending {
            let Some(account) = inner.state.account(n.to).filter(|a| !a.disabled) else {
                continue;
            };
            if o.mail_ready() && !account.email_off {
                if let Some(email) = mail::notification(&inner.state, n, &self.origin, now, offset)
                {
                    o.email(email, now);
                }
            }
            if matches!(
                n.kind.as_str(),
                crate::notify::REMINDER | crate::notify::CHANGED
            ) {
                if let Some(m) = account.mastodon.as_ref() {
                    let destination = self.bot_for(&m.host);
                    if let Some(destination) = destination.filter(|_| m.handle.starts_with('@')) {
                        if let Ok(p) = inner.state.plan(n.plan) {
                            let label = if n.kind == crate::notify::REMINDER {
                                "Starting soon"
                            } else {
                                "Plan updated"
                            };
                            let text = format!(
                                "{}
{label}: {}
{}
{}",
                                m.handle,
                                p.title,
                                mail::times(p, now, offset),
                                mail::plan_link(&self.origin, p)
                            );
                            destination.enqueue("dm", text, Some("direct"), now);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn mailer(&self) -> Result<&Outbox, ApiError> {
        self.outbox
            .as_deref()
            .filter(|o| o.mail_ready())
            .ok_or_else(|| ApiError::new(409, "no_mail", "Email isn't set up on this board"))
    }

    /// Checked addresses from an invite form.
    pub(super) fn addresses(input: &InviteEmails) -> Result<Vec<String>, ApiError> {
        let list: Vec<String> = input
            .emails
            .iter()
            .flat_map(|e| e.split([',', ';', '\n', ' ']))
            .map(|e| e.trim().to_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        if list.is_empty() || list.len() > mail::MAX_INVITES {
            return Err(ApiError::bad_request(format!(
                "Up to {} email addresses",
                mail::MAX_INVITES
            )));
        }
        if let Some(bad) = list.iter().find(|e| !mail::valid_address(e)) {
            return Err(ApiError::bad_request(format!(
                "{bad} doesn't look like an email address"
            )));
        }
        Ok(list)
    }

    /// Mails a "forgot PIN" code if `email` is an account's (and says
    /// nothing either way, so the form can't be used to test addresses).
    pub(super) fn start_reset(&self, email: &str) -> Result<(), ApiError> {
        let o = self.mailer()?;
        let mono = uptime_ms();
        let Some((id, name, address)) = self
            .lock()
            .state
            .by_email(email)
            .filter(|a| !a.disabled)
            .map(|a| (a.id, a.display_name.clone(), a.email.clone()))
        else {
            return Ok(());
        };
        let mut resets = self.resets.lock().unwrap_or_else(|e| e.into_inner());
        resets.retain(|r| mono.saturating_sub(r.sent) < RESET_VALID_MS);
        if resets
            .iter()
            .any(|r| r.account == id && mono.saturating_sub(r.sent) < RESET_RESEND_MS)
        {
            return Ok(());
        }
        let mut bytes = [0u8; 4];
        getrandom::getrandom(&mut bytes)
            .map_err(|_| ApiError::new(500, "no_randomness", "No random source"))?;
        let code = format!("{:06}", u32::from_le_bytes(bytes) % 1_000_000);
        if o.email(
            mail::pin_code(&name, &address, &code, &self.origin),
            wall().unwrap_or(0),
        ) {
            resets.retain(|r| r.account != id);
            resets.push(Reset {
                account: id,
                code,
                sent: mono,
                tries: 0,
            });
        }
        Ok(())
    }

    /// Checks an emailed code and sets the new PIN; signs in on success.
    pub(super) fn finish_reset(
        &self,
        body: &PinResetConfirm,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
    ) -> Result<Me, ApiError> {
        let wrong = || {
            ApiError::new(
                401,
                "wrong_code",
                "That code is wrong or too old; ask for a new one",
            )
        };
        let id = self
            .lock()
            .state
            .by_email(&body.email)
            .map(|a| a.id)
            .ok_or_else(wrong)?;
        state::check_pin(&body.pin)?;
        {
            let mono = uptime_ms();
            let mut resets = self.resets.lock().unwrap_or_else(|e| e.into_inner());
            let i = resets
                .iter()
                .position(|r| r.account == id && mono.saturating_sub(r.sent) < RESET_VALID_MS)
                .ok_or_else(wrong)?;
            if !same_hex(&resets[i].code, body.code.trim()) {
                resets[i].tries += 1;
                if resets[i].tries >= RESET_TRIES {
                    resets.remove(i);
                }
                return Err(wrong());
            }
            resets.remove(i);
        }
        let me = self.mutate(|inner| {
            inner.state.reset_pin(id, &body.pin)?;
            inner.guard.clear(id);
            Self::sign_in(inner, id, req, reply)?;
            Self::me(&inner.state, id)
        })?;
        log::info!("account {id} set a new PIN with an emailed code");
        Ok(me)
    }

    /// `/api/v1/admin/mail[/test]`
    pub(super) fn mail_route(
        &self,
        method: &str,
        rest: &str,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
        now: u64,
    ) -> Result<(), ApiError> {
        let admin = self.admin(req)?;
        let o = self.outbox()?;
        match (method, rest) {
            ("GET", "") => {}
            ("POST", "") => {
                let s: MailSetup = req.decode()?;
                o.begin_mail_setup(MailConfig {
                    api_key: s.api_key,
                    sender_email: s.sender_email,
                    sender_name: s.sender_name,
                    built_in: false,
                })?;
            }
            ("DELETE", "") => o.remove_mail(),
            ("POST", "/test") => {
                let (name, address) = {
                    let inner = self.lock();
                    let a = inner
                        .state
                        .account(admin.id)
                        .ok_or_else(|| ApiError::unauthorized("Sign in first"))?;
                    (a.display_name.clone(), a.email.clone())
                };
                if address.is_empty() {
                    return Err(ApiError::bad_request(
                        "Your account has no email address to send to",
                    ));
                }
                let email = mail::Email {
                    to: address,
                    to_name: name.clone(),
                    subject: "Game Matcher can send email".into(),
                    text: format!("Hi {name},\n\nThis is the board's test email. Invites, \"forgot PIN\" codes and plan news will come like this.\n\n-- \nGame Matcher at home ({})", self.origin),
                };
                if !self.mailer()?.email(email, now) {
                    return Err(ApiError::new(
                        429,
                        "mail_limit",
                        "Today's email allowance is used up",
                    ));
                }
            }
            _ => return Err(no_route()),
        }
        reply.wire(req, &o.mail_view());
        Ok(())
    }
}
