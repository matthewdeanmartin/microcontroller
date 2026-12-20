use crate::{
    accounts::{address, Accounts},
    message::MAX_MESSAGE,
    store::{DeliveryError, Store},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::io::{self, BufRead, BufReader, Read, Write};

pub(crate) fn line<R: BufRead>(io: &mut R, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    io.take((max + 1) as u64).read_until(b'\n', &mut buf)?;
    if buf.is_empty() {
        return Ok(None);
    }
    if buf.len() > max || !buf.ends_with(b"\r\n") {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(buf))
}
fn path<'a>(arg: &'a str, prefix: &str) -> Option<(String, &'a str)> {
    let (head, tail) = arg.split_once('<')?;
    if !head.trim_end().eq_ignore_ascii_case(prefix) {
        return None;
    }
    let (id, params) = tail.split_once('>')?;
    Some((address(id)?, params.trim()))
}
fn authenticate(token: &str, accounts: &Accounts) -> Option<String> {
    let data = STANDARD.decode(token).ok()?;
    accounts.authenticate_plain(&data)
}
pub fn session<S: Read + Write>(stream: S, accounts: &Accounts, store: &Store) -> io::Result<()> {
    let mut io = BufReader::new(stream);
    io.get_mut()
        .write_all(b"220 homemail submission ready\r\n")?;
    let mut greeted = false;
    let mut user = None;
    let mut sending = false;
    let mut recipients = Vec::<String>::new();
    let mut attempts = 0;
    while let Some(raw) = line(&mut io, 2048)? {
        let command = std::str::from_utf8(&raw[..raw.len() - 2]).unwrap_or("");
        let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
        let response = match verb.to_ascii_uppercase().as_str() {
            "QUIT" => {
                io.get_mut().write_all(b"221 goodbye\r\n")?;
                break;
            }
            "NOOP" => "250 OK",
            "EHLO" | "HELO" if !arg.is_empty() => {
                greeted = true;
                sending = false;
                recipients.clear();
                if verb.eq_ignore_ascii_case("EHLO") {
                    "250-homemail\r\n250-SIZE 65536\r\n250 AUTH PLAIN"
                } else {
                    "250 homemail"
                }
            }
            "RSET" => {
                sending = false;
                recipients.clear();
                "250 reset"
            }
            "AUTH" if greeted && user.is_none() => {
                let (mechanism, initial) = arg.split_once(' ').unwrap_or((arg, ""));
                if !mechanism.eq_ignore_ascii_case("PLAIN") {
                    "504 unsupported authentication"
                } else {
                    let token = if initial.is_empty() {
                        io.get_mut().write_all(b"334 \r\n")?;
                        let Some(v) = line(&mut io, 2048)? else { break };
                        String::from_utf8_lossy(&v).trim().to_owned()
                    } else {
                        initial.into()
                    };
                    user = authenticate(&token, accounts);
                    if user.is_some() {
                        "235 authenticated"
                    } else {
                        attempts += 1;
                        if attempts >= 3 {
                            io.get_mut().write_all(b"421 authentication limit\r\n")?;
                            break;
                        }
                        "535 authentication failed"
                    }
                }
            }
            "MAIL" if user.is_none() => "530 authentication required",
            "MAIL" if !sending => {
                if let Some((from, params)) = path(arg, "FROM:") {
                    if accounts.resolve(&from) != user {
                        "553 sender unavailable"
                    } else if !params.is_empty()
                        && !params
                            .to_ascii_uppercase()
                            .strip_prefix("SIZE=")
                            .is_some_and(|n| n.parse::<usize>().is_ok_and(|n| n <= MAX_MESSAGE))
                    {
                        "552 invalid or excessive declared size"
                    } else {
                        sending = true;
                        "250 sender accepted"
                    }
                } else {
                    "501 invalid sender"
                }
            }
            "RCPT" if sending => {
                if let Some((to, "")) = path(arg, "TO:") {
                    if let Some(to) = accounts.resolve(&to) {
                        if recipients.contains(&to) {
                            "250 recipient accepted"
                        } else if recipients.len() == 16 {
                            "452 too many recipients"
                        } else {
                            recipients.push(to);
                            "250 recipient accepted"
                        }
                    } else {
                        "550 unknown household recipient"
                    }
                } else {
                    "501 invalid recipient"
                }
            }
            "DATA" if sending && !recipients.is_empty() && arg.is_empty() => {
                let Ok(mut stage) = store.stage() else {
                    sending = false;
                    recipients.clear();
                    io.get_mut()
                        .write_all(b"451 staging storage unavailable\r\n")?;
                    continue;
                };
                io.get_mut().write_all(b"354 end with a single dot\r\n")?;
                let mut oversized = false;
                let mut storage_failed = false;
                loop {
                    let row = line(&mut io, 1001)?.ok_or(io::ErrorKind::UnexpectedEof)?;
                    if row == b".\r\n" {
                        break;
                    }
                    let bytes = row.strip_prefix(b".").unwrap_or(&row);
                    if !oversized && !storage_failed {
                        match stage.push(bytes) {
                            Ok(fits) => oversized = !fits,
                            Err(_) => storage_failed = true,
                        }
                    }
                }
                sending = false;
                let to = std::mem::take(&mut recipients);
                if oversized {
                    "552 message too large"
                } else if storage_failed {
                    "451 staging storage unavailable"
                } else if let Ok(data) = stage.body() {
                    match store.deliver(accounts, user.as_deref().unwrap(), &to, &data) {
                        Ok(()) => "250 delivered",
                        Err(DeliveryError::Content(_)) => "554 message rejected by content policy",
                        Err(DeliveryError::Storage(_)) => "451 mail storage unavailable",
                    }
                } else {
                    "451 staging storage unavailable"
                }
            }
            _ => "503 command unavailable in this state",
        };
        write!(io.get_mut(), "{response}\r\n")?;
    }
    Ok(())
}
