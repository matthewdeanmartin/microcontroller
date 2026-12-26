use crate::store::{Edit, Entry, FlagChange, Folder, Mailbox as Snapshot, Store, STANDARD};
use imap_codec::imap_types::{
    command::CommandBody as Cmd,
    extensions::binary::LiteralOrLiteral8,
    fetch::{MacroOrMessageDataItemNames as Items, MessageDataItemName as Item},
    flag::{Flag, StoreResponse, StoreType},
    mailbox::{ListMailbox, Mailbox},
    sequence::{SeqOrUid, Sequence, SequenceSet},
    status::StatusDataItemName as Status,
};
use std::io::{self, Write};
const FLAGS: [&str; 5] = ["\\Seen", "\\Answered", "\\Flagged", "\\Draft", "\\Deleted"];
pub(super) struct Selected {
    key: String,
    readonly: bool,
    known: Vec<(u32, u64)>,
    available: String,
}
fn name<'a>(m: &'a Mailbox<'_>) -> &'a [u8] {
    match m {
        Mailbox::Inbox => b"INBOX",
        Mailbox::Other(v) => v.as_ref(),
    }
}
fn bits(flags: &[Flag]) -> Option<u8> {
    flags.iter().try_fold(0, |n, f| {
        Some(
            n | match f {
                Flag::Seen => 1,
                Flag::Answered => 2,
                Flag::Flagged => 4,
                Flag::Draft => 8,
                Flag::Keyword(_) => 0,
                Flag::Deleted => 16,
                _ => return None,
            },
        )
    })
}
fn names(flags: u8, keywords: &[String]) -> String {
    FLAGS
        .iter()
        .enumerate()
        .filter_map(|(i, s)| (flags & (1 << i) != 0).then_some(*s))
        .chain(keywords.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}
fn matches_set(set: &SequenceSet, n: u32, last: u32) -> bool {
    let value = |x: &SeqOrUid| match x {
        SeqOrUid::Value(v) => v.get(),
        SeqOrUid::Asterisk => last,
    };
    set.0.as_ref().iter().any(|s| match s {
        Sequence::Single(x) => n == value(x),
        Sequence::Range(x, y) => {
            let (a, b) = (value(x), value(y));
            (a.min(b)..=a.max(b)).contains(&n)
        }
    })
}
fn list_matches(pattern: &[u8], name: &[u8]) -> bool {
    // A percent wildcard stops at the hierarchy delimiter.
    let mut positions = vec![false; name.len() + 1];
    positions[0] = true;
    let name = hierarchy::folded(name);
    for c in hierarchy::folded(pattern) {
        if matches!(c, b'%' | b'*') {
            for i in 1..positions.len() {
                positions[i] |= positions[i - 1] && (c == b'*' || name[i - 1] != b'/');
            }
        } else {
            for i in (1..positions.len()).rev() {
                positions[i] = positions[i - 1] && name[i - 1] == c;
            }
            positions[0] = false;
        }
    }
    positions[name.len()]
}
#[path = "commands.rs"]
mod commands;
#[path = "hierarchy.rs"]
mod hierarchy;
pub(super) use commands::{command, idle_update};
#[path = "mime.rs"]
mod mime;
use mime::{envelope, search, section_data, structure};
fn fetch(
    w: &mut impl Write,
    store: &Store,
    s: &Selected,
    seq: u32,
    e: &Entry,
    items: &[Item],
) -> io::Result<bool> {
    let mut flags = e.flags;
    let mut fields = Vec::new();
    let mut data = None;
    // Bound the complete response before collecting any requested MIME literals.
    if items
        .iter()
        .filter(|i| {
            matches!(
                i,
                Item::BodyExt { .. } | Item::Rfc822 | Item::Rfc822Header | Item::Rfc822Text
            )
        })
        .count()
        > 4
    {
        return Ok(false);
    }
    for item in items {
        match item {
            Item::Uid | Item::Flags => (),
            Item::Envelope => {
                if data.is_none() {
                    data = Some(store.contents(e)?);
                }
                let mail =
                    mailparse::parse_mail(data.as_deref().unwrap()).map_err(io::Error::other)?;
                fields.push(format!("ENVELOPE {}", envelope(&mail)).into_bytes());
            }
            Item::BodyStructure | Item::Body => {
                if data.is_none() {
                    data = Some(store.contents(e)?);
                }
                let mail =
                    mailparse::parse_mail(data.as_deref().unwrap()).map_err(io::Error::other)?;
                let extended = matches!(item, Item::BodyStructure);
                fields.push(
                    format!(
                        "{} {}",
                        if extended { "BODYSTRUCTURE" } else { "BODY" },
                        match structure(&mail, extended, 0) {
                            Some(s) => s,
                            None => return Ok(false),
                        }
                    )
                    .into_bytes(),
                );
            }
            Item::InternalDate => {
                let date = chrono::DateTime::from_timestamp(e.received, 0).unwrap_or_default();
                fields.push(
                    format!(
                        "INTERNALDATE \"{}\"",
                        date.format("%d-%b-%Y %H:%M:%S +0000")
                    )
                    .into_bytes(),
                );
            }
            Item::Rfc822Size => fields.push(format!("RFC822.SIZE {}", e.size).into_bytes()),
            Item::BodyExt { .. } | Item::Rfc822 | Item::Rfc822Header | Item::Rfc822Text => {
                if data.is_none() {
                    data = Some(store.contents(e)?);
                }
                let raw = data.as_deref().unwrap();
                let split = raw
                    .windows(4)
                    .position(|s| s == b"\r\n\r\n")
                    .map(|i| i + 4)
                    .unwrap_or(raw.len());
                let (header, text) = raw.split_at(split);
                let (label, mut part, partial, seen) = match item {
                    Item::Rfc822 => ("RFC822".into(), raw.to_vec(), None, true),
                    Item::Rfc822Text => ("RFC822.TEXT".into(), text.to_vec(), None, true),
                    Item::Rfc822Header => ("RFC822.HEADER".into(), header.to_vec(), None, false),
                    Item::BodyExt {
                        section,
                        partial,
                        peek,
                    } => {
                        let (name, part) = section_data(raw, section.as_ref());
                        let Some(part) = part else {
                            fields.push(
                                format!(
                                    "BODY[{name}]{} NIL",
                                    partial
                                        .map_or(String::new(), |(start, _)| format!("<{start}>"))
                                )
                                .into_bytes(),
                            );
                            continue;
                        };
                        (format!("BODY[{name}]"), part, *partial, !peek)
                    }
                    _ => unreachable!(),
                };
                let mut label = label;
                if let Some((start, count)) = partial {
                    label.push_str(&format!("<{start}>"));
                    let start = (start as usize).min(part.len());
                    part = part[start..][..(count.get() as usize).min(part.len() - start)].to_vec();
                }
                let mut field = format!("{label} {{{}}}\r\n", part.len()).into_bytes();
                field.append(&mut part);
                fields.push(field);
                if seen && !s.readonly {
                    flags |= 1;
                }
            }
            _ => return Ok(false),
        }
    }
    if flags != e.flags {
        store.flags(&s.key, e.uid, FlagChange::Add(1))?;
    }
    write!(w, "* {} FETCH (UID {}", seq, e.uid)?;
    if items.contains(&Item::Flags) || flags != e.flags {
        write!(w, " FLAGS ({})", names(flags, &e.keywords))?;
    }
    for field in fields {
        w.write_all(b" ")?;
        w.write_all(&field)?;
    }
    w.write_all(b")\r\n")?;
    Ok(true)
}
