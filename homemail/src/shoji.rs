//! Read-only mailbox views. Navigation never carries an address or message content.
use crate::store::{Folder, Store};
use mailparse::MailHeaderMap;
use sha2::{Digest, Sha256};
use shoji_ui::Screen;

const TABS: &[(&str, &str)] = &[("Folders", "?page=home")];
const PAGE: usize = 6;
const PREFIX: usize = 8192;

pub fn welcome() -> Screen {
    let mut view = Screen::new("Home Mail", &[("Home", "?page=home")]);
    view.text(
        "Sign in",
        "Open Post Office in Fusuma to read your household mail.",
    );
    view
}

// Standard folders can share a UIDVALIDITY. Bind the cursor to the owner,
// mailbox and generation. Authorization always comes from the current session.
fn cursor(f: &Folder) -> String {
    let mut hash = Sha256::new();
    hash.update(f.key.as_bytes());
    hash.update(f.validity.to_be_bytes());
    format!("{:x}", hash.finalize())
}

fn plain(s: &str, limit: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(limit)
        .collect()
}

pub fn screen(
    store: &Store,
    owner: &str,
    folders: &[Folder],
    mailbox: Option<&str>,
    before: Option<u32>,
    uid: u32,
) -> Result<Screen, (u16, &'static str)> {
    let mut view = Screen::new("Home Mail", TABS);
    view.account = owner.to_owned();
    let Some(id) = mailbox else {
        for f in folders {
            view.go(&plain(&f.name, 80), &format!("?mailbox={}", cursor(f)));
        }
        view.text(
            "Read only",
            "Choose Full desktop to compose, move or mark mail as read.",
        );
        return Ok(view);
    };
    let f = folders
        .iter()
        .find(|f| cursor(f) == id)
        .ok_or((409, "Refresh folders"))?;
    view.heading = plain(&f.name, 80);
    let root = format!("?mailbox={id}");
    let back = before.map_or_else(|| root.clone(), |b| format!("{root}&before={b}"));
    let unavailable = |_| (503, "Mail storage unavailable");
    let snapshot = store.snapshot(&f.key).map_err(unavailable)?;
    let mut rows = snapshot.live().rev().filter(|e| {
        e.flags & 16 == 0 && before.is_none_or(|b| e.uid < b) && (uid == 0 || e.uid == uid)
    });
    let mut last = 0;
    for e in rows.by_ref().take(PAGE) {
        last = e.uid;
        let raw = store.prefix(e, PREFIX).map_err(unavailable)?;
        let (headers, offset) = mailparse::parse_headers(&raw).unwrap_or_default();
        let field = |name| plain(&headers.get_first_value(name).unwrap_or_default(), 96);
        let mut subject = field("Subject");
        if subject.trim().is_empty() {
            subject = "(no subject)".into();
        }
        let from = field("From");
        let time = e.received.max(0) as u64;
        if uid == 0 {
            view.row(&subject, from, time, &format!("{back}&uid={last}"));
            continue;
        }
        view.go("Back to messages", &back);
        view.text("Subject", subject);
        view.text("From", from);
        view.date("Received", time);
        // Avoid recursive MIME processing, HTML and attachments on the S3.
        let text = headers
            .get_first_value("Content-Type")
            .is_none_or(|t| mailparse::parse_content_type(&t).mimetype == "text/plain");
        let inline = headers
            .get_first_value("Content-Disposition")
            .is_none_or(|d| {
                d.split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .eq_ignore_ascii_case("inline")
            });
        let body = (text && inline && offset > 0 && e.size <= PREFIX)
            .then(|| mailparse::parse_mail(&raw).ok()?.get_body().ok())
            .flatten();
        if let Some(body) = body {
            view.text("Preview", plain(&body, 800));
            if body.chars().count() > 800 {
                view.text("More", "Open Full desktop for the rest.");
            }
        } else {
            view.text("Preview", "Open Full desktop for this message.");
        }
        return Ok(view);
    }
    if uid != 0 {
        return Err((404, "Message is gone"));
    }
    if last == 0 {
        view.text("Mail", "No messages");
    }
    if rows.next().is_some() {
        view.go("Older", &format!("{root}&before={last}"));
    }
    if before.is_some() {
        view.go("Newest", &root);
    }
    Ok(view)
}
