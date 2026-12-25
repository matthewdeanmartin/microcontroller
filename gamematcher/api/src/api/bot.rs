//! The bot: direct messages out, replies in.
use super::*;

impl App {
    /// Keep each network's recipients in its own direct-message group.
    pub(super) fn comment_dms(
        &self,
        state: &State,
        id: u32,
        author: u32,
        text: &str,
    ) -> Vec<(bool, String, u32)> {
        let Ok(p) = state.plan(id) else { return vec![] };
        let mut result = Vec::new();
        for (bot, public) in [
            (self.outbox.as_deref(), false),
            (self.public_outbox.as_deref(), true),
        ] {
            let Some(bot) = bot else { continue };
            let mentions: Vec<String> = state
                .engaged(id)
                .into_iter()
                .filter(|id| *id != author)
                .filter_map(|id| state.account(id).filter(|a| !a.disabled)?.mastodon.as_ref())
                .filter(|m| {
                    self.bot_for(&m.host)
                        .is_some_and(|destination| std::ptr::eq(destination, bot))
                })
                .map(|m| m.handle.clone())
                .collect();
            if !mentions.is_empty() {
                result.push((
                    public,
                    announce::comment_dm(state, p, author, text, &mentions, &self.origin),
                    mentions.len() as u32,
                ));
            }
        }
        result
    }

    /// `/api/v1/admin/bot[/digest]`
    pub(super) fn bot_route(
        &self,
        method: &str,
        rest: &str,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
        now: u64,
        public: bool,
    ) -> Result<(), ApiError> {
        self.admin(req)?;
        let o = if public {
            self.public_outbox
                .as_deref()
                .ok_or_else(|| ApiError::bad_request("Public bot unavailable in this build"))?
        } else {
            self.outbox()?
        };
        match (method, rest) {
            ("GET", "") => {}
            ("POST", "") => o.begin_setup(outbound::setup_from(&req.decode::<BotSetup>()?)?)?,
            ("PATCH", "") => {
                let s: BotSettings = req.decode()?;
                o.settings(s.visibility.as_deref(), s.digest, s.digest_time.as_deref())?;
                if let Some(enabled) = s.replies {
                    o.reply_settings(enabled)?;
                }
            }
            ("DELETE", "") => o.remove(),
            ("POST", action) if action.starts_with("/retry/") => {
                o.retry(parse_id(&action[7..], "No such delivery")?, now)?;
            }
            ("POST", "/digest") => {
                if o.handle().is_none() {
                    return Err(ApiError::new(409, "no_bot", "Set up the bot first"));
                }
                let offset = (self.utc_offset)(now);
                let text =
                    announce::digest_for(&self.lock().state, &self.origin, now, offset, public)
                        .ok_or_else(|| {
                            ApiError::new(
                                409,
                                "nothing_planned",
                                "Nothing is planned, so there's nothing to post",
                            )
                        })?;
                o.enqueue("digest", text, None, now);
            }
            _ => return Err(no_route()),
        }
        reply.wire(req, &o.view());
        Ok(())
    }

    pub(super) fn bot_for(&self, host: &str) -> Option<&Outbox> {
        let bots = [self.outbox.as_deref(), self.public_outbox.as_deref()];
        bots.into_iter()
            .flatten()
            .find(|o| o.host().is_some_and(|h| h.eq_ignore_ascii_case(host)))
            .or_else(|| {
                if host.ends_with(".local") {
                    None
                } else {
                    bots.into_iter()
                        .flatten()
                        .find(|o| o.federated() && o.handle().is_some())
                }
            })
    }

    /// Drain the worker's durable inbox without doing network I/O on the main task.
    pub(super) fn receive_replies(&self, now: u64) {
        for (bot, public) in [
            (self.outbox.as_deref(), false),
            (self.public_outbox.as_deref(), true),
        ] {
            let Some(bot) = bot else { continue };
            let Some(host) = bot.host() else { continue };
            for mention in bot.pending_replies() {
                let result = self.mutate_optional(|inner| {
                    let s = &mut inner.state;
                    // A remote instance's numeric account id is not its home id.
                    // Only accept identities native to this bot's instance.
                    if mention.account.acct.contains('@') {
                        return Ok(None);
                    }
                    let Some(account) = s
                        .accounts
                        .iter()
                        .find(|a| {
                            !a.disabled
                                && a.mastodon.as_ref().is_some_and(|m| {
                                    m.host.eq_ignore_ascii_case(&host)
                                        && m.subject == mention.account.id
                                })
                        })
                        .cloned()
                    else {
                        return Ok(None);
                    };
                    let previous = if public {
                        &account.last_public_reply
                    } else {
                        &account.last_house_reply
                    };
                    let source = format!("{}|{}|", host, bot.handle().unwrap_or_default());
                    let previous = previous.strip_prefix(&source).unwrap_or("");
                    if !crate::replies::newer(&mention.id, previous) {
                        return Ok(None);
                    }
                    let Some(status) = &mention.status else {
                        return Ok(None);
                    };
                    let parent = status
                        .in_reply_to_id
                        .as_deref()
                        .and_then(|id| bot.reply_plan(id));
                    let Some((overall, explicit)) = crate::replies::command(&status.content) else {
                        return Ok(None);
                    };
                    if parent.is_some() && explicit.is_some() && parent != explicit {
                        return Ok(None);
                    }
                    let Some(plan) = explicit.or(parent) else {
                        return Ok(None);
                    };
                    let Ok(p) = s.plan(plan) else { return Ok(None) };
                    if public
                        && !p.announce_public
                        && p.host != account.id
                        && !p.responses.iter().any(|r| r.account == account.id)
                    {
                        return Ok(None);
                    }
                    if !crate::plans::active(p) {
                        return Ok(None);
                    }
                    let existing = p.responses.iter().find(|r| r.account == account.id);
                    let mut response = ResponseInput {
                        overall: overall.clone(),
                        times: existing.map(|r| r.times.clone()).unwrap_or_default(),
                        games: existing.map(|r| r.games.clone()).unwrap_or_default(),
                        note: existing.map(|r| r.note.clone()).unwrap_or_default(),
                    };
                    if let Some(time) = p.chosen_time {
                        response.times.retain(|a| a.time != time);
                        response.times.push(TimeAnswer {
                            time,
                            answer: match overall.as_str() {
                                "in" => "yes",
                                "out" => "no",
                                _ => "if_needed",
                            }
                            .into(),
                        });
                    }
                    s.respond(account.id, plan, &response, now)?;
                    let a = s.account_mut(account.id)?;
                    let processed = format!("{source}{}", mention.id);
                    if public {
                        a.last_public_reply = processed;
                    } else {
                        a.last_house_reply = processed;
                    }
                    Ok(Some((account.mastodon.unwrap().handle, overall, plan)))
                });
                match result {
                    Ok(confirmation) => {
                        // State commits before advancing the inbox. Replay after a crash
                        // is harmless because the account's last processed id is durable.
                        bot.acknowledge_reply(&mention.id);
                        if let Some((handle, answer, plan)) = confirmation {
                            bot.enqueue(
                                "dm",
                                format!("{handle} Saved: {answer} for plan #{plan}."),
                                Some("direct"),
                                now,
                            );
                        }
                    }
                    Err(e) => {
                        log::warn!("incoming RSVP: {}", e.message);
                        break; // Leave pending for a storage retry.
                    }
                }
            }
        }
    }
}
