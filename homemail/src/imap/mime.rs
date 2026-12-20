use super::{commands::quoted, matches_set, Entry};
use imap_codec::imap_types::{core::AString, search::SearchKey as K};
use mailparse::{MailHeaderMap, ParsedMail};
fn text_match(text: &str, value: &AString) -> bool {
    text.to_lowercase()
        .contains(&String::from_utf8_lossy(value.as_ref()).to_lowercase())
}
fn body_matches(mail: &ParsedMail, value: &AString) -> bool {
    if mail.subparts.is_empty() {
        mail.ctype.mimetype.starts_with("text/")
            && mail.get_body().is_ok_and(|s| text_match(&s, value))
    } else {
        mail.subparts.iter().any(|m| body_matches(m, value))
    }
}
pub(super) fn search(k: &K, e: &Entry, m: &ParsedMail, seq: u32, last: u32, last_uid: u32) -> bool {
    let header = |key: &str, v: &AString| {
        m.headers
            .get_all_values(key)
            .iter()
            .any(|h| text_match(h, v))
    };
    let date = m
        .headers
        .get_first_value("Date")
        .and_then(|v| mailparse::dateparse(&v).ok())
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|d| d.date_naive());
    let received = chrono::DateTime::from_timestamp(e.received, 0).map(|d| d.date_naive());
    match k {
        K::And(keys) => keys
            .as_ref()
            .iter()
            .all(|k| search(k, e, m, seq, last, last_uid)),
        K::Not(k) => !search(k, e, m, seq, last, last_uid),
        K::Or(a, b) => search(a, e, m, seq, last, last_uid) || search(b, e, m, seq, last, last_uid),
        K::All | K::Old => true,
        K::Keyword(k) => e.keywords.iter().any(|v| v.eq_ignore_ascii_case(k.inner())),
        K::Unkeyword(k) => !e.keywords.iter().any(|v| v.eq_ignore_ascii_case(k.inner())),
        K::New | K::Recent => false,
        K::Uid(set) => matches_set(set, e.uid, last_uid),
        K::SequenceSet(set) => matches_set(set, seq, last),
        K::Seen => e.flags & 1 != 0,
        K::Unseen => e.flags & 1 == 0,
        K::Deleted => e.flags & 16 != 0,
        K::Undeleted => e.flags & 16 == 0,
        K::Flagged => e.flags & 4 != 0,
        K::Unflagged => e.flags & 4 == 0,
        K::Answered => e.flags & 2 != 0,
        K::Unanswered => e.flags & 2 == 0,
        K::Draft => e.flags & 8 != 0,
        K::Undraft => e.flags & 8 == 0,
        K::Larger(n) => e.size > *n as usize,
        K::Smaller(n) => e.size < *n as usize,
        K::Before(d) => received.is_some_and(|v| v < *d.as_ref()),
        K::SentBefore(d) => date.is_some_and(|v| v < *d.as_ref()),
        K::On(d) => received == Some(*d.as_ref()),
        K::SentOn(d) => date == Some(*d.as_ref()),
        K::Since(d) => received.is_some_and(|v| v >= *d.as_ref()),
        K::SentSince(d) => date.is_some_and(|v| v >= *d.as_ref()),
        K::Header(h, v) => header(&String::from_utf8_lossy(h.as_ref()), v),
        K::Subject(v) => header("Subject", v),
        K::To(v) => header("To", v),
        K::From(v) => header("From", v),
        K::Bcc(v) => header("Bcc", v),
        K::Cc(v) => header("Cc", v),
        K::Body(v) => body_matches(m, v),
        K::Text(v) => {
            m.headers
                .iter()
                .any(|h| text_match(&format!("{}: {}", h.get_key(), h.get_value()), v))
                || body_matches(m, v)
        }
    }
}
fn wire_string(s: &str) -> String {
    if s.bytes().all(|b| (32..127).contains(&b)) {
        quoted(s)
    } else {
        format!("{{{}}}\r\n{s}", s.len())
    }
}
fn params(map: &std::collections::BTreeMap<String, String>) -> String {
    if map.is_empty() {
        "NIL".into()
    } else {
        format!(
            "({})",
            map.iter()
                .map(|(k, v)| format!("{} {}", wire_string(k), wire_string(v)))
                .collect::<Vec<_>>()
                .join(" ")
        )
    }
}
pub(super) fn envelope(m: &ParsedMail) -> String {
    let field = |name| {
        m.headers
            .get_first_value(name)
            .map_or_else(|| "NIL".into(), |v| wire_string(&v))
    };
    let list = |name| {
        let mut out = Vec::new();
        let single = |a: &mailparse::SingleInfo| {
            let (user, host) = a.addr.rsplit_once('@').unwrap_or((&a.addr, ""));
            format!(
                "({} NIL {} {})",
                a.display_name
                    .as_ref()
                    .map_or_else(|| "NIL".into(), |v| wire_string(v)),
                wire_string(user),
                wire_string(host)
            )
        };
        for h in m.headers.get_all_headers(name) {
            if let Ok(addrs) = mailparse::addrparse_header(h) {
                for a in addrs.iter() {
                    match a {
                        mailparse::MailAddr::Single(a) => out.push(single(a)),
                        mailparse::MailAddr::Group(g) => {
                            out.push(format!("(NIL NIL {} NIL)", wire_string(&g.group_name)));
                            out.extend(g.addrs.iter().map(single));
                            out.push("(NIL NIL NIL NIL)".into());
                        }
                    }
                }
            }
        }
        if out.is_empty() {
            "NIL".into()
        } else {
            format!("({})", out.join(""))
        }
    };
    let from = list("From");
    let fallback = |name| {
        if m.headers.get_first_header(name).is_some() {
            list(name)
        } else {
            from.clone()
        }
    };
    format!(
        "({} {} {} {} {} {} {} {} {} {})",
        field("Date"),
        field("Subject"),
        from,
        fallback("Sender"),
        fallback("Reply-To"),
        list("To"),
        list("Cc"),
        list("Bcc"),
        field("In-Reply-To"),
        field("Message-ID")
    )
}
pub(super) fn structure(m: &ParsedMail, extended: bool, depth: u8) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let (ty, sub) = m
        .ctype
        .mimetype
        .split_once('/')
        .unwrap_or(("application", "octet-stream"));
    let param = params(&m.ctype.params);
    let mut out = if m.subparts.is_empty() {
        let field = |h| {
            m.headers
                .get_first_value(h)
                .map_or("NIL".into(), |s| wire_string(&s))
        };
        let enc = m
            .headers
            .get_first_value("Content-Transfer-Encoding")
            .unwrap_or_else(|| "7BIT".into());
        let (_, body) = parts(m.raw_bytes);
        let mut leaf = format!(
            "{} {} {param} {} {} {} {}",
            wire_string(ty),
            wire_string(sub),
            field("Content-ID"),
            field("Content-Description"),
            wire_string(&enc),
            body.len()
        );
        if m.ctype.mimetype.eq_ignore_ascii_case("message/rfc822") {
            let inner = m.get_body_raw().ok()?;
            let nested = mailparse::parse_mail(&inner).ok()?;
            leaf.push_str(&format!(
                " {} {} {}",
                envelope(&nested),
                structure(&nested, extended, depth + 1)?,
                inner.iter().filter(|&&b| b == b'\n').count()
            ));
        }
        if ty.eq_ignore_ascii_case("text") {
            leaf.push_str(&format!(
                " {}",
                body.iter().filter(|&&b| b == b'\n').count()
            ));
        }
        if extended {
            leaf.push_str(" NIL");
        }
        leaf
    } else {
        let mut multi = format!(
            "{} {}",
            m.subparts
                .iter()
                .map(|p| structure(p, extended, depth + 1))
                .collect::<Option<String>>()?,
            wire_string(sub)
        );
        if extended {
            multi.push(' ');
            multi.push_str(&param);
        }
        multi
    };
    if extended {
        if m.headers.get_first_header("Content-Disposition").is_some() {
            let d = m.get_content_disposition();
            let name = match d.disposition {
                mailparse::DispositionType::Attachment => "attachment",
                mailparse::DispositionType::Inline => "inline",
                _ => "extension",
            };
            out.push_str(&format!(" ({} {})", quoted(name), params(&d.params)));
        } else {
            out.push_str(" NIL");
        }
    }
    Some(format!("({out})"))
}
fn parts(raw: &[u8]) -> (&[u8], &[u8]) {
    let i = raw
        .windows(4)
        .position(|p| p == b"\r\n\r\n")
        .map_or(raw.len(), |i| i + 4);
    raw.split_at(i)
}
use imap_codec::imap_types::fetch::{Part, Section};

fn numbered_part(raw: &[u8], part: &Part) -> Option<Vec<u8>> {
    let mut bytes = raw.to_vec();
    for (i, n) in part.0.as_ref().iter().enumerate() {
        let current = mailparse::parse_mail(&bytes).ok()?;
        let mut root = i == 0;
        let embedded;
        let node = if !root
            && current
                .ctype
                .mimetype
                .eq_ignore_ascii_case("message/rfc822")
        {
            embedded = current.get_body_raw().ok()?;
            root = true;
            mailparse::parse_mail(&embedded).ok()?
        } else {
            current
        };
        bytes = if root && n.get() == 1 && node.subparts.is_empty() {
            node.raw_bytes.to_vec()
        } else {
            node.subparts.get(n.get() as usize - 1)?.raw_bytes.to_vec()
        };
    }
    Some(bytes)
}
pub(super) fn section_data(raw: &[u8], section: Option<&Section>) -> (String, Option<Vec<u8>>) {
    let Some(section) = section else {
        return (String::new(), Some(raw.to_vec()));
    };
    let number = match section {
        Section::Part(p) | Section::Mime(p) => Some(p),
        Section::Header(p)
        | Section::Text(p)
        | Section::HeaderFields(p, _)
        | Section::HeaderFieldsNot(p, _) => p.as_ref(),
    };
    let mut label = number.map_or(String::new(), |p| {
        p.0.as_ref()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(".")
    });
    let bytes = number.map(|p| numbered_part(raw, p));
    let selected = match &bytes {
        None => Some(raw),
        Some(bytes) => bytes.as_deref(),
    };
    if matches!(section, Section::Part(_)) {
        return (label, selected.map(|b| parts(b).1.to_vec()));
    }
    if !label.is_empty() {
        label.push('.')
    }
    if matches!(section, Section::Mime(_)) {
        label.push_str("MIME");
        return (label, selected.map(|b| parts(b).0.to_vec()));
    }
    let embedded;
    let msg = if number.is_some() {
        embedded = selected
            .and_then(|b| mailparse::parse_mail(b).ok())
            .filter(|m| m.ctype.mimetype.eq_ignore_ascii_case("message/rfc822"))
            .and_then(|m| m.get_body_raw().ok());
        embedded.as_deref()
    } else {
        selected
    };
    match section {
        Section::Text(_) => {
            label.push_str("TEXT");
            (label, msg.map(|b| parts(b).1.to_vec()))
        }
        Section::Header(_) => {
            label.push_str("HEADER");
            (label, msg.map(|b| parts(b).0.to_vec()))
        }
        Section::HeaderFields(_, keys) | Section::HeaderFieldsNot(_, keys) => {
            let invert = matches!(section, Section::HeaderFieldsNot(..));
            let names = keys
                .as_ref()
                .iter()
                .map(|k| {
                    let value = String::from_utf8_lossy(k.as_ref());
                    if value
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    {
                        value.into_owned()
                    } else {
                        wire_string(&value)
                    }
                })
                .collect::<Vec<_>>();
            label.push_str(&format!(
                "HEADER.FIELDS{} ({})",
                if invert { ".NOT" } else { "" },
                names.join(" ")
            ));
            (
                label,
                msg.map(|b| {
                    let mut out = Vec::new();
                    let mut include = false;
                    for line in parts(b).0.split_inclusive(|c| *c == b'\n') {
                        if line == b"\r\n" {
                            break;
                        }
                        if !line.starts_with(b" ") && !line.starts_with(b"\t") {
                            include = line.iter().position(|&c| c == b':').is_some_and(|i| {
                                keys.as_ref()
                                    .iter()
                                    .any(|k| line[..i].eq_ignore_ascii_case(k.as_ref()))
                            }) != invert;
                        }
                        if include {
                            out.extend_from_slice(line)
                        }
                    }
                    out.extend_from_slice(b"\r\n");
                    out
                }),
            )
        }
        _ => unreachable!(),
    }
}
