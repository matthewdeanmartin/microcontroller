use super::*;
pub(super) fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
fn resolve<'a>(folders: &'a [Folder], m: &Mailbox) -> Option<&'a Folder> {
    folders
        .iter()
        .find(|f| hierarchy::folded(name(m)) == hierarchy::folded(f.name.as_bytes()))
}
fn update(w: &mut impl Write, s: &mut Selected, box_: &Snapshot) -> io::Result<()> {
    // Descending sequence numbers stay valid after each expunge.
    for i in (0..s.known.len()).rev() {
        if box_.get(s.known[i].0).is_none() {
            write!(w, "* {} EXPUNGE\r\n", i + 1)?;
            s.known.remove(i);
        }
    }
    let available = available_flags(box_);
    if available != s.available {
        write!(w, "* FLAGS ({available})\r\n")?;
        s.available = available;
    }
    let current: Vec<_> = box_.live().map(|e| (e.uid, e.changed)).collect();
    if current.len() != s.known.len() {
        write!(w, "* {} EXISTS\r\n", current.len())?;
    }
    for (i, ((_, old), (uid, new))) in s.known.iter().zip(&current).enumerate() {
        if old != new {
            write!(w, "* {} FETCH (UID {} FLAGS ({}))\r\n", i + 1, uid, {
                let e = box_.get(*uid).unwrap();
                names(e.flags, &e.keywords)
            })?;
        }
    }
    s.known = current;
    Ok(())
}
pub(in crate::imap) fn command(
    w: &mut impl Write,
    store: &Store,
    owner: &str,
    selected: &mut Option<Selected>,
    cmd: Cmd<'_>,
    response_code: &mut Option<String>,
) -> io::Result<&'static str> {
    let mutation = matches!(
        cmd,
        Cmd::Create { .. }
            | Cmd::Delete { .. }
            | Cmd::Rename { .. }
            | Cmd::Subscribe { .. }
            | Cmd::Unsubscribe { .. }
            | Cmd::Close
            | Cmd::Expunge
            | Cmd::ExpungeUid { .. }
            | Cmd::Copy { .. }
            | Cmd::Move { .. }
            | Cmd::Store { .. }
            | Cmd::Append { .. }
    );
    let _guard = mutation.then(|| store.mutation.lock().unwrap());
    let mut folders = store.folders(owner);
    let lsub = matches!(cmd, Cmd::Lsub { .. });
    let readonly = matches!(cmd, Cmd::Examine { .. });
    let subscribe = matches!(cmd, Cmd::Subscribe { .. });
    let moving = matches!(cmd, Cmd::Move { .. });
    let closing = matches!(cmd, Cmd::Close);
    match cmd {
        Cmd::List {
            reference,
            mailbox_wildcard,
        }
        | Cmd::Lsub {
            reference,
            mailbox_wildcard,
        } => {
            let pat: &[u8] = match &mailbox_wildcard {
                ListMailbox::Token(v) => v.as_ref(),
                ListMailbox::String(v) => v.as_ref(),
            };
            let verb = if lsub { "LSUB" } else { "LIST" };
            if pat.is_empty() {
                write!(w, "* {verb} (\\Noselect) \"/\" \"\"\r\n")?;
            } else {
                let pattern = [name(&reference), pat].concat();
                hierarchy::list(w, &folders, &pattern, lsub)?;
            }
        }
        Cmd::Create { .. }
        | Cmd::Rename { .. }
        | Cmd::Delete { .. }
        | Cmd::Subscribe { .. }
        | Cmd::Unsubscribe { .. } => {
            match cmd {
                Cmd::Create { mailbox } => {
                    let Some(n) = hierarchy::valid(&mailbox) else {
                        return Ok("NO invalid folder name");
                    };
                    if folders.len() >= 128
                        || folders.iter().any(|f| {
                            hierarchy::folded(f.name.as_bytes()) == hierarchy::folded(n.as_bytes())
                        })
                    {
                        return Ok("NO folder exists or limit reached");
                    }
                    let validity = store.next_generation()?;
                    folders.push(Folder {
                        name: n,
                        key: format!("{owner}/:{validity}"),
                        subscribed: true,
                        validity,
                    });
                }
                Cmd::Rename { from, to } => {
                    if let Err(reason) = hierarchy::rename(&mut folders, &from, &to) {
                        return Ok(reason);
                    }
                }
                Cmd::Delete { mailbox } => {
                    let Some(f) = resolve(&folders, &mailbox) else {
                        return Ok("NO unknown mailbox");
                    };
                    if STANDARD.contains(&f.name.as_str()) {
                        return Ok("NO reserved folder");
                    }
                    let key = f.key.clone();
                    folders.retain(|f| f.key != key);
                }
                Cmd::Subscribe { mailbox } | Cmd::Unsubscribe { mailbox } => {
                    let Some(f) = folders.iter_mut().find(|f| {
                        hierarchy::folded(name(&mailbox)) == hierarchy::folded(f.name.as_bytes())
                    }) else {
                        return Ok("NO unknown mailbox");
                    };
                    f.subscribed = subscribe;
                }
                _ => unreachable!(),
            }
            store.edit(Edit::FolderList {
                owner: owner.into(),
                folders,
            })?;
        }
        Cmd::Select { mailbox } | Cmd::Examine { mailbox } => {
            *selected = None;
            let Some(f) = resolve(&folders, &mailbox) else {
                return Ok("NO unknown mailbox");
            };
            let b = store.snapshot(&f.key)?;
            let known: Vec<_> = b.live().map(|e| (e.uid, e.changed)).collect();
            write!(w,"* FLAGS ({})\r\n* {} EXISTS\r\n* 0 RECENT\r\n* OK [UIDVALIDITY {}] stable identifiers\r\n* OK [UIDNEXT {}] next identifier\r\n* OK [PERMANENTFLAGS ({})] flags\r\n",available_flags(&b),known.len(),f.validity,b.rows.len()+1,if readonly{String::new()}else{format!("{} \\*",available_flags(&b))})?;
            *selected = Some(Selected {
                key: f.key.clone(),
                readonly,
                known,
                available: available_flags(&b),
            });
            return Ok(if readonly {
                "OK [READ-ONLY] selected"
            } else {
                "OK [READ-WRITE] selected"
            });
        }
        Cmd::Status {
            mailbox,
            item_names,
        } => {
            let Some(f) = resolve(&folders, &mailbox) else {
                return Ok("NO unknown mailbox");
            };
            let b = store.snapshot(&f.key)?;
            let mut fields = Vec::new();
            for item in item_names.iter() {
                let (n, v) = match item {
                    Status::Messages => ("MESSAGES", b.live().count()),
                    Status::Recent => ("RECENT", 0),
                    Status::UidNext => ("UIDNEXT", b.rows.len() + 1),
                    Status::UidValidity => ("UIDVALIDITY", f.validity as usize),
                    Status::Unseen => ("UNSEEN", b.live().filter(|e| e.flags & 1 == 0).count()),
                    _ => return Ok("NO unsupported status"),
                };
                fields.push(format!("{n} {v}"));
            }
            write!(w, "* STATUS {} ({})\r\n", quoted(&f.name), fields.join(" "))?;
        }
        Cmd::Append {
            mailbox,
            flags,
            message: LiteralOrLiteral8::Literal(data),
            date,
            ..
        } => {
            let Some(f) = resolve(&folders, &mailbox) else {
                return Ok("NO [TRYCREATE] unknown mailbox");
            };
            let flags_in = flags;
            let Some(flags) = bits(&flags_in) else {
                return Ok("NO unsupported flag");
            };
            if crate::message::validate_from(data.as_ref(), |_| true).is_err() {
                return Ok("NO invalid or oversized message");
            }
            let tags = keywords(&flags_in);
            let next = store.next_uid(&f.key)?;
            store.append_message(
                &[
                    f.key.clone(),
                    format!("#{flags}"),
                    format!("@tags={}", tags.join(" ")),
                ],
                data.as_ref(),
                date.map(|d| d.as_ref().timestamp()),
            )?;
            *response_code = Some(format!("[APPENDUID {} {next}]", f.validity));
        }
        Cmd::Unselect if selected.is_some() => *selected = None,
        cmd => {
            let Some(s) = selected.as_mut() else {
                return Ok("BAD select a mailbox first");
            };
            if !folders.iter().any(|f| f.key == s.key) {
                *selected = None;
                return Ok("NO mailbox was deleted");
            }
            let b = store.snapshot(&s.key)?;
            if !matches!(
                cmd,
                Cmd::Fetch { .. }
                    | Cmd::Store { .. }
                    | Cmd::Search { .. }
                    | Cmd::Copy { .. }
                    | Cmd::Move { .. }
                    | Cmd::Close
            ) {
                update(w, s, &b)?;
            } else if !closing {
                // Keep removed slots until EXPUNGE is legal, but announce arrivals immediately.
                let old_len = s.known.len();
                let high = s.known.last().map_or(0, |e| e.0);
                s.known.extend(
                    b.live()
                        .filter(|e| e.uid > high)
                        .map(|e| (e.uid, e.changed)),
                );
                if old_len != s.known.len() {
                    write!(w, "* {} EXISTS\r\n", s.known.len())?;
                }
            }
            let messages: Vec<_> = s
                .known
                .iter()
                .enumerate()
                .filter_map(|(i, (id, _))| Some((i as u32 + 1, b.get(*id)?)))
                .collect();
            let last_seq = s.known.len() as u32;
            let last_uid = s.known.last().map_or(0, |e| e.0);
            let in_set = |set: &SequenceSet, uid: bool, seq: u32, id: u32| {
                if uid {
                    matches_set(set, id, last_uid)
                } else {
                    matches_set(set, seq, last_seq)
                }
            };
            match cmd {
                Cmd::Noop | Cmd::Check => (),
                Cmd::Expunge | Cmd::ExpungeUid { .. } | Cmd::Close => {
                    if s.readonly && !closing {
                        return Ok("NO read-only mailbox");
                    }
                    if !s.readonly {
                        let uids = b
                            .live()
                            .filter(|e| {
                                e.flags & 16 != 0
                                    && match &cmd {
                                        Cmd::ExpungeUid { sequence_set } => {
                                            matches_set(sequence_set, e.uid, last_uid)
                                        }
                                        _ => true,
                                    }
                            })
                            .map(|e| e.uid)
                            .collect::<Vec<_>>();
                        if !uids.is_empty() {
                            store.edit(Edit::Transfer {
                                from: s.key.clone(),
                                to: None,
                                uids,
                                remove: true,
                            })?;
                        }
                    }
                    if closing {
                        *selected = None
                    } else {
                        update(w, s, &store.snapshot(&s.key)?)?;
                    }
                }
                Cmd::Move {
                    sequence_set,
                    mailbox,
                    uid,
                }
                | Cmd::Copy {
                    sequence_set,
                    mailbox,
                    uid,
                } => {
                    if moving && s.readonly {
                        return Ok("NO read-only mailbox");
                    }
                    let Some(f) = resolve(&folders, &mailbox) else {
                        return Ok("NO [TRYCREATE] unknown mailbox");
                    };
                    if moving && s.key == f.key {
                        return Ok("NO already in this mailbox");
                    }
                    let uids: Vec<_> = messages
                        .iter()
                        .filter(|(i, e)| in_set(&sequence_set, uid, *i, e.uid))
                        .map(|(_, e)| e.uid)
                        .collect();
                    if uids.is_empty() {
                        return Ok("OK completed");
                    }
                    let first = store.next_uid(&f.key)?;
                    let last = first
                        .checked_add(uids.len() as u32 - 1)
                        .ok_or(io::ErrorKind::InvalidData)?;
                    let destinations = if first == last {
                        first.to_string()
                    } else {
                        format!("{first}:{last}")
                    };
                    let mapping =
                        format!("[COPYUID {} {} {destinations}]", f.validity, uid_set(&uids));
                    store.edit(Edit::Transfer {
                        from: s.key.clone(),
                        to: Some(f.key.clone()),
                        uids,
                        remove: moving,
                    })?;
                    if moving {
                        write!(w, "* OK {mapping} moved\r\n")?;
                    } else {
                        *response_code = Some(mapping);
                    }
                    update(w, s, &store.snapshot(&s.key)?)?;
                }
                Cmd::Fetch {
                    sequence_set,
                    macro_or_item_names,
                    uid,
                    ..
                } => {
                    let items = match &macro_or_item_names {
                        Items::Macro(m) => m.expand(),
                        Items::MessageDataItemNames(i) => i.clone(),
                    };
                    for (seq, e) in messages {
                        if in_set(&sequence_set, uid, seq, e.uid)
                            && !fetch(w, store, s, seq, e, &items)?
                        {
                            return Ok("NO unsupported fetch item");
                        }
                    }
                }
                Cmd::Store {
                    sequence_set,
                    kind,
                    response,
                    flags,
                    uid,
                    ..
                } if !s.readonly => {
                    let Some(mask) = bits(&flags) else {
                        return Ok("NO unsupported flag");
                    };
                    use crate::store::{FlagMode, FlagPatch};
                    let mode = match kind {
                        StoreType::Replace => FlagMode::Replace,
                        StoreType::Add => FlagMode::Add,
                        StoreType::Remove => FlagMode::Remove,
                    };
                    let patch = FlagPatch {
                        mode,
                        mask,
                        tags: keywords(&flags),
                    };
                    let mut uids = Vec::new();
                    let mut results = Vec::new();
                    for (seq, e) in messages {
                        if !in_set(&sequence_set, uid, seq, e.uid) {
                            continue;
                        }
                        let (new, tags) = patch.apply(e);
                        if tags.iter().map(String::len).sum::<usize>() > 4096 {
                            return Ok("NO keyword limit exceeded");
                        }
                        if new != e.flags || tags != e.keywords {
                            uids.push(e.uid);
                        }
                        results.push((seq, e.uid));
                    }
                    if !uids.is_empty() {
                        store.edit(Edit::MessageFlags {
                            key: s.key.clone(),
                            uids,
                            patch,
                        })?;
                    }
                    let committed = store.snapshot(&s.key)?;
                    let available = available_flags(&committed);
                    if available != s.available {
                        write!(w, "* FLAGS ({available})\r\n")?;
                        s.available = available;
                    }
                    for (seq, id) in results {
                        let entry = committed.get(id).unwrap();
                        s.known[seq as usize - 1].1 = entry.changed;
                        if response == StoreResponse::Answer {
                            write!(
                                w,
                                "* {seq} FETCH (UID {id} FLAGS ({}))\r\n",
                                names(entry.flags, &entry.keywords)
                            )?;
                        }
                    }
                }
                Cmd::Search { criteria, uid, .. } => {
                    let mut found = Vec::new();
                    for (seq, e) in messages {
                        let raw = store.contents(e)?;
                        let Ok(mail) = mailparse::parse_mail(&raw) else {
                            return Ok("NO invalid message");
                        };
                        if criteria
                            .as_ref()
                            .iter()
                            .all(|k| search(k, e, &mail, seq, last_seq, last_uid))
                        {
                            found.push(if uid { e.uid } else { seq });
                        }
                    }
                    write!(w, "* SEARCH")?;
                    for id in found {
                        write!(w, " {id}")?
                    }
                    write!(w, "\r\n")?;
                }
                _ => return Ok("NO unsupported mailbox command"),
            }
        }
    }
    Ok("OK completed")
}

fn keywords(flags: &[Flag]) -> Vec<String> {
    let mut tags = flags
        .iter()
        .filter_map(|f| {
            if let Flag::Keyword(k) = f {
                Some(k.inner().to_ascii_lowercase())
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    tags.sort();
    tags.dedup();
    tags
}
fn available_flags(b: &Snapshot) -> String {
    let tags: std::collections::BTreeSet<_> = b.live().flat_map(|e| &e.keywords).collect();
    FLAGS
        .iter()
        .copied()
        .chain(tags.into_iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}
fn uid_set(ids: &[u32]) -> String {
    let mut spans = Vec::new();
    let mut i = 0;
    while i < ids.len() {
        let start = ids[i];
        while i + 1 < ids.len() && ids[i].checked_add(1) == Some(ids[i + 1]) {
            i += 1
        }
        spans.push(if start == ids[i] {
            start.to_string()
        } else {
            format!("{start}:{}", ids[i])
        });
        i += 1;
    }
    spans.join(",")
}
pub(in crate::imap) fn idle_update(
    w: &mut impl Write,
    store: &Store,
    owner: &str,
    s: &mut Option<Selected>,
) -> io::Result<bool> {
    if let Some(s) = s {
        if !store.folders(owner).iter().any(|f| f.key == s.key) {
            return Ok(false);
        }
        update(w, s, &store.snapshot(&s.key)?)?;
    }
    Ok(true)
}
