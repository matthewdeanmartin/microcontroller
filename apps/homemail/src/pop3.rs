use crate::{
    accounts::Accounts,
    smtp::line,
    store::{Edit, Store},
};
use std::io::{self, BufReader, BufWriter, Read, Write};

/// Offsets address immutable message bodies even if IMAP moves one during retrieval.
pub(crate) struct Message {
    pub uid: u32,
    pub offset: u64,
    pub size: usize,
    pub octets: usize,
    pub deleted: bool,
}

fn lines(raw: &[u8]) -> impl Iterator<Item = &[u8]> {
    raw.split_inclusive(|&b| b == b'\n').map(|l| {
        l.strip_suffix(b"\r\n")
            .or_else(|| l.strip_suffix(b"\n"))
            .unwrap_or(l)
    })
}
pub(crate) fn octets(raw: &[u8]) -> usize {
    lines(raw).map(|l| l.len() + 2).sum()
}

fn send_body(out: &mut impl Write, raw: &[u8], limit: Option<usize>) -> io::Result<()> {
    let mut headers = true;
    let mut remaining = limit.unwrap_or(usize::MAX);
    for l in lines(raw) {
        if !headers {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
        }
        if l.starts_with(b".") {
            out.write_all(b".")?;
        }
        out.write_all(l)?;
        out.write_all(b"\r\n")?;
        if l.is_empty() {
            headers = false;
        }
    }
    out.write_all(b".\r\n")
}

fn number(s: &str) -> Option<usize> {
    if !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn transaction(
    out: &mut impl Write,
    cmd: &str,
    arg: Option<&str>,
    messages: &mut [Message],
    store: &Store,
) -> io::Result<()> {
    let listing = matches!(cmd, "LIST" | "UIDL");
    if arg.is_none() {
        match cmd {
            "STAT" => {
                let (count, bytes) = messages
                    .iter()
                    .filter(|m| !m.deleted)
                    .fold((0usize, 0u64), |(n, b), m| (n + 1, b + m.octets as u64));
                return write!(out, "+OK {count} {bytes}\r\n");
            }
            "RSET" => {
                for m in messages {
                    m.deleted = false;
                }
                return out.write_all(b"+OK reset\r\n");
            }
            "NOOP" => return out.write_all(b"+OK\r\n"),
            "LIST" | "UIDL" => {
                out.write_all(b"+OK\r\n")?;
                for (i, m) in messages.iter().enumerate().filter(|(_, m)| !m.deleted) {
                    listing_line(out, cmd, i + 1, m)?;
                }
                return out.write_all(b".\r\n");
            }
            _ => (),
        }
    }
    let mut args = arg.unwrap_or("").split_ascii_whitespace();
    let id = args.next().and_then(number).unwrap_or(0);
    let limit = if cmd == "TOP" {
        args.next().and_then(number)
    } else {
        None
    };
    if args.next().is_some() || (cmd == "TOP" && limit.is_none()) {
        return out.write_all(b"-ERR invalid arguments\r\n");
    }
    let Some(m) = id
        .checked_sub(1)
        .and_then(|i| messages.get_mut(i))
        .filter(|m| !m.deleted)
    else {
        return out.write_all(b"-ERR no such message or invalid command\r\n");
    };
    if listing {
        out.write_all(b"+OK ")?;
        return listing_line(out, cmd, id, m);
    }
    match cmd {
        "DELE" => {
            m.deleted = true;
            out.write_all(b"+OK marked\r\n")
        }
        "RETR" | "TOP" => {
            let raw = store.read_at(m.offset, m.size)?;
            out.write_all(b"+OK\r\n")?;
            send_body(out, &raw, limit)
        }
        _ => out.write_all(b"-ERR unknown command\r\n"),
    }
}

fn listing_line(out: &mut impl Write, cmd: &str, id: usize, m: &Message) -> io::Result<()> {
    if cmd == "UIDL" {
        write!(out, "{id} hm-{}\r\n", m.uid)
    } else {
        write!(out, "{id} {}\r\n", m.octets)
    }
}

// The single POP worker owns the maildrop for the duration of this session.
pub fn session<S: Read + Write>(stream: S, accounts: &Accounts, store: &Store) -> io::Result<()> {
    let mut input = BufReader::new(stream);
    input.get_mut().write_all(b"+OK homemail ready\r\n")?;
    let mut user = None;
    let mut maildrop: Option<(String, Vec<Message>)> = None;
    let mut failures = 0;
    while let Some(raw) = line(&mut input, 512)? {
        let mut out = BufWriter::with_capacity(2048, input.get_mut());
        let Ok(text) = std::str::from_utf8(&raw[..raw.len() - 2]) else {
            out.write_all(b"-ERR invalid command\r\n")?;
            out.flush()?;
            continue;
        };
        let (cmd, arg) = text
            .split_once(' ')
            .map_or((text, None), |(c, a)| (c, Some(a)));
        let cmd = cmd.to_ascii_uppercase();
        match (cmd.as_str(), arg) {
            ("CAPA", None) => out.write_all(b"+OK capabilities\r\nUSER\r\nTOP\r\nUIDL\r\n.\r\n")?,
            ("QUIT", None) => {
                if let Some((from, messages)) = maildrop.take() {
                    let uids: Vec<_> = messages
                        .into_iter()
                        .filter(|m| m.deleted)
                        .map(|m| m.uid)
                        .collect();
                    if !uids.is_empty() {
                        let _lock = store.mutation.lock().unwrap();
                        if let Err(e) = store.edit(Edit::Transfer {
                            from,
                            to: None,
                            uids,
                            remove: true,
                        }) {
                            out.write_all(b"-ERR maildrop update failed\r\n")?;
                            out.flush()?;
                            return Err(e);
                        }
                    }
                }
                out.write_all(b"+OK goodbye\r\n")?;
                return out.flush();
            }
            _ if maildrop.is_some() => {
                let (_, messages) = maildrop.as_mut().unwrap();
                transaction(&mut out, &cmd, arg, messages, store)?;
            }
            ("USER", Some(name)) if !name.is_empty() => {
                user = Some(name.to_owned());
                out.write_all(b"+OK send password\r\n")?;
            }
            ("PASS", Some(password)) => {
                let owner = user
                    .take()
                    .and_then(|u| accounts.resolve(&u))
                    .filter(|u| accounts.verify(u, password.as_bytes()));
                if let Some(owner) = owner {
                    let messages = store.maildrop(&owner)?;
                    maildrop = Some((owner, messages));
                    out.write_all(b"+OK maildrop ready\r\n")?;
                } else {
                    failures += 1;
                    out.write_all(b"-ERR login failed\r\n")?;
                    if failures == 3 {
                        return out.flush();
                    }
                }
            }
            _ => out.write_all(b"-ERR authenticate with USER and PASS\r\n")?,
        }
        out.flush()?;
    }
    Ok(())
}
