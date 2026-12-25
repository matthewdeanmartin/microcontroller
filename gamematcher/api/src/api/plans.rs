//! Game plans: their routes and discussion threads.
use super::*;

impl App {
    /// Deletes the comment blobs of plans that left the past-plans ring.
    pub(super) fn drop_threads(&self, inner: &mut Inner) {
        for plan in inner.state.dropped_threads.drain(..) {
            if let Err(e) = self.kv.remove(&comments::key(plan)) {
                log::warn!("removing comments of plan {plan}: {e}");
            }
        }
    }

    pub(super) fn load_thread(&self, plan: u32) -> StoredThread {
        self.kv
            .get(&comments::key(plan))
            .and_then(|bytes| wire::decode(Format::CborInt, &bytes).ok())
            .unwrap_or_default()
    }

    pub(super) fn save_thread(&self, plan: u32, thread: &StoredThread) -> Result<(), ApiError> {
        let key = comments::key(plan);
        let result = if thread.comments.is_empty() {
            self.kv.remove(&key)
        } else {
            let bytes = wire::to_vec(Format::CborInt, thread).map_err(ApiError::from)?;
            self.kv.set(&key, &bytes)
        };
        result.map_err(|e| {
            log::error!("saving comments of plan {plan}: {e}");
            ApiError::new(500, "storage_failed", "Could not save the comment")
        })
    }

    /// `/api/v1/plans/{id}[/response|lock|reopen|cancel|host]`
    pub(super) fn plan_route(
        &self,
        method: &str,
        rest: &str,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
        now: u64,
    ) -> Result<(), ApiError> {
        let parts: Vec<&str> = rest.split('/').collect();
        let id = parse_id(parts[0], "No such plan")?;
        let c = self.caller(req)?;
        match (method, &parts[1..]) {
            ("GET", []) => {
                let inner = self.lock();
                reply.wire(req, &views::plan(&inner.state, inner.state.plan(id)?, c.id));
                return Ok(());
            }
            ("GET", ["calendar.ics"]) => {
                let inner = self.lock();
                let plan = inner.state.plan(id)?;
                let body = ics::plan_file(&inner.state, plan);
                reply.bytes(200, "text/calendar; charset=utf-8", body.as_bytes());
                reply.header(
                    "Content-Disposition",
                    format!("attachment; filename=\"game-plan-{id}.ics\""),
                );
                return Ok(());
            }
            ("GET", ["comments"]) => {
                let after = req.param_num::<u32>("after")?.unwrap_or(0);
                let thread = self.load_thread(id);
                let inner = self.lock();
                inner.state.plan(id)?;
                let list = views::comments(&inner.state, id, &thread, c.id, after, now);
                reply.wire(req, &list);
                return Ok(());
            }
            ("POST", ["comments"]) => {
                let input: CommentInput = req.decode()?;
                let dm = self.mutate(|inner| {
                    let mut thread = self.load_thread(id);
                    inner
                        .state
                        .add_comment(&mut thread, c.id, id, &input.text, now)?;
                    self.save_thread(id, &thread)?;
                    Ok(if input.dm {
                        self.comment_dms(&inner.state, id, c.id, &input.text)
                    } else {
                        vec![]
                    })
                })?;
                let sent_dms = dm
                    .into_iter()
                    .map(|(public, text, count)| {
                        let bot = if public {
                            self.public_outbox.as_deref()
                        } else {
                            self.outbox.as_deref()
                        };
                        if bot.is_some_and(|o| o.enqueue("dm", text, Some("direct"), now)) {
                            count
                        } else {
                            0
                        }
                    })
                    .sum();
                let thread = self.load_thread(id);
                // Answer with the newest page, which ends with the new comment.
                let skip = thread.comments.len().saturating_sub(views::COMMENT_PAGE);
                let after = if skip == 0 {
                    0
                } else {
                    thread.comments[skip - 1].id
                };
                let mut list = views::comments(&self.lock().state, id, &thread, c.id, after, now);
                list.sent_dms = sent_dms;
                reply.wire_status(req, 201, &list);
                return Ok(());
            }
            ("POST", ["invite"]) => {
                let to = Self::addresses(&req.decode()?)?;
                let o = self.mailer()?;
                let emails: Vec<mail::Email> = {
                    let inner = self.lock();
                    let p = inner.state.plan(id)?;
                    if !matches!(p.status.as_str(), "open" | "on") {
                        return Err(ApiError::new(409, "closed", "This plan is over"));
                    }
                    let offset = (self.utc_offset)(now);
                    to.iter()
                        .map(|a| {
                            mail::plan_invite(&inner.state, p, c.id, a, &self.origin, now, offset)
                        })
                        .collect()
                };
                let sent = emails
                    .into_iter()
                    .filter(|e| o.email(e.clone(), now))
                    .count() as u32;
                reply.wire(req, &Sent { sent });
                return Ok(());
            }
            (_, ["comments", cid]) => {
                let cid = parse_id(cid, "No such comment")?;
                self.mutate(|inner| {
                    let mut thread = self.load_thread(id);
                    match method {
                        "PATCH" => {
                            let input: CommentInput = req.decode()?;
                            inner.state.edit_comment(
                                &mut thread,
                                c.id,
                                id,
                                cid,
                                &input.text,
                                now,
                            )?
                        }
                        "DELETE" => inner.state.delete_comment(&mut thread, c.id, id, cid)?,
                        _ => return Err(no_route()),
                    }
                    self.save_thread(id, &thread)
                })?;
                reply.wire(req, &Done { ok: true });
                return Ok(());
            }
            _ => {}
        }
        let (view, news) = self.mutate(|inner| {
            let s = &mut inner.state;
            let _was_announced = s.plan(id)?.announce;
            let news = match (method, &parts[1..]) {
                ("PATCH", []) => {
                    s.edit_plan(c.id, id, &req.decode()?, now)?;
                    // Ticking "post to Mastodon" later posts it then.
                    Some(News::Updated)
                }
                ("PUT", ["response"]) => {
                    s.respond(c.id, id, &req.decode()?, now)?;
                    None
                }
                ("POST", ["lock"]) => {
                    s.lock_plan(c.id, id, &req.decode()?, now)?;
                    Some(News::Locked)
                }
                ("POST", ["reopen"]) => {
                    s.reopen_plan(c.id, id, now)?;
                    None
                }
                ("POST", ["cancel"]) => {
                    s.cancel_plan(c.id, id, now)?;
                    Some(News::Cancelled)
                }
                ("PUT", ["report"]) => {
                    s.report_plan(c.id, id, &req.decode()?, now)?;
                    None
                }
                ("POST", ["host"]) => {
                    let to: HandOver = req.decode()?;
                    s.hand_over(c.id, id, to.user, now)?;
                    None
                }
                _ => return Err(no_route()),
            };
            Ok((views::plan(s, s.plan(id)?, c.id), news))
        })?;
        if let Some(news) = news {
            self.announce_plan(id, news, now);
        }
        reply.wire(req, &view);
        Ok(())
    }
}
