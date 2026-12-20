use crate::{accounts::Accounts, smtp::line};
use base64::{engine::general_purpose::STANDARD, Engine};
use imap_codec::{
    decode::Decoder,
    imap_types::{auth::AuthMechanism, command::CommandBody},
    CommandCodec,
};
use std::io::{self, BufRead, BufReader, Read, Write};

mod connections;
mod mailbox;
use crate::store::Store;
pub use connections::Connections;

pub fn session<S: Read + Write>(stream: S, accounts: &Accounts, store: &Store) -> io::Result<()> {
    run(stream, accounts, store, None)
}
pub fn pooled_session<S: Read + Write>(
    stream: S,
    accounts: &Accounts,
    store: &Store,
    pool: &Connections,
) -> io::Result<()> {
    run(stream, accounts, store, Some(pool))
}
fn run<S: Read + Write>(
    stream: S,
    accounts: &Accounts,
    store: &Store,
    pool: Option<&Connections>,
) -> io::Result<()> {
    let mut io = BufReader::new(connections::Input {
        stream,
        pool,
        boundary: false,
        idle: false,
    });
    io.get_mut().write_all(b"* OK homemail\r\n")?;
    let codec = CommandCodec::default();
    let mut authenticated = None;
    let mut failures = 0;
    let mut selected = None;
    loop {
        io.get_mut().boundary = true;
        let ready = io.fill_buf().map(|data| !data.is_empty());
        io.get_mut().boundary = false;
        match ready {
            Ok(true) => (),
            Ok(false) => break,
            Err(e) if e.kind() == io::ErrorKind::TimedOut => {
                io.get_mut().write_all(b"* BYE reconnect to continue\r\n")?;
                io.get_mut().flush()?;
                break;
            }
            Err(e) => return Err(e),
        }
        let Some(mut raw) = line(&mut io, 4096)? else {
            break;
        };
        // Thunderbird can use the UTF8 APPEND wrapper when filing a sent copy.
        let mut wrapped = false;
        if raw
            .split(|b| *b == b' ')
            .nth(1)
            .is_some_and(|v| v.eq_ignore_ascii_case(b"APPEND"))
        {
            if let Some(i) = raw
                .windows(9)
                .rposition(|v| v.eq_ignore_ascii_case(b" UTF8 (~{"))
            {
                if raw[i + 9..]
                    .strip_suffix(b"}\r\n")
                    .is_some_and(|v| !v.is_empty() && v.iter().all(u8::is_ascii_digit))
                {
                    raw.drain(i + 1..i + 8);
                    wrapped = true;
                }
            }
        }
        if let Err(imap_codec::decode::CommandDecodeError::LiteralFound { tag, length, mode }) =
            codec.decode(&raw)
        {
            use imap_codec::imap_types::core::LiteralMode;
            if mode != LiteralMode::Sync {
                io.get_mut()
                    .write_all(b"* BYE unexpected non-synchronizing literal\r\n")?;
                break;
            }
            if authenticated.is_none() || length as usize > crate::message::MAX_MESSAGE {
                write!(io.get_mut(), "{} NO literal refused\r\n", tag.inner())?;
                continue;
            }
            io.get_mut().write_all(b"+ ready\r\n")?;
            let start = raw.len();
            raw.resize(start + length as usize + 2, 0);
            io.read_exact(&mut raw[start..start + length as usize])?;
            if wrapped {
                let mut close = [0];
                io.read_exact(&mut close)?;
                if close[0] != b')' {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
            io.read_exact(&mut raw[start + length as usize..])?;
        }
        let Ok(([], cmd)) = codec.decode(&raw) else {
            let tag = raw.split(|b| *b == b' ').next().unwrap_or_default();
            let tag = std::str::from_utf8(tag)
                .ok()
                .and_then(|t| imap_codec::imap_types::core::Tag::try_from(t).ok());
            write!(
                io.get_mut(),
                "{} BAD malformed command\r\n",
                tag.as_ref().map_or("*", |t| t.inner())
            )?;
            continue;
        };
        let mut response_code = None;
        let answer = match cmd.body {
            CommandBody::Capability => {
                io.get_mut().write_all(if pool.is_some() {
                    b"* CAPABILITY IMAP4rev1 AUTH=PLAIN SASL-IR MOVE UNSELECT UIDPLUS IDLE\r\n"
                } else {
                    b"* CAPABILITY IMAP4rev1 AUTH=PLAIN SASL-IR MOVE UNSELECT UIDPLUS\r\n"
                })?;
                "OK capability"
            }
            CommandBody::Noop if selected.is_none() => "OK noop",
            CommandBody::Logout => {
                write!(
                    io.get_mut(),
                    "* BYE closing\r\n{} OK logout\r\n",
                    cmd.tag.inner()
                )?;
                break;
            }
            CommandBody::Login { .. } | CommandBody::Authenticate { .. }
                if authenticated.is_some() =>
            {
                "BAD already authenticated"
            }
            CommandBody::Login { username, password } => {
                authenticated = std::str::from_utf8(username.as_ref())
                    .ok()
                    .and_then(|id| accounts.resolve(id))
                    .filter(|id| accounts.verify(id, password.declassify().as_ref()));
                if authenticated.is_some() {
                    "OK authenticated"
                } else {
                    failures += 1;
                    "NO [AUTHENTICATIONFAILED] login failed"
                }
            }
            CommandBody::Authenticate {
                mechanism: AuthMechanism::Plain,
                initial_response,
            } => {
                let payload = if let Some(value) = initial_response {
                    Some(value.declassify().to_vec())
                } else {
                    io.get_mut().write_all(b"+ \r\n")?;
                    let Some(value) = line(&mut io, 4096)? else {
                        break;
                    };
                    if value == b"*\r\n" {
                        write!(
                            io.get_mut(),
                            "{} BAD authentication cancelled\r\n",
                            cmd.tag.inner()
                        )?;
                        continue;
                    }
                    STANDARD.decode(&value[..value.len() - 2]).ok()
                };
                authenticated = payload.and_then(|bytes| accounts.authenticate_plain(&bytes));
                if authenticated.is_some() {
                    "OK authenticated"
                } else {
                    failures += 1;
                    "NO [AUTHENTICATIONFAILED] login failed"
                }
            }
            _ if authenticated.is_none() => "NO authenticate first",
            CommandBody::Idle if pool.is_some() => {
                io.get_mut().idle = true;
                let done = idle(
                    &mut io,
                    store,
                    authenticated.as_deref().unwrap(),
                    &mut selected,
                )?;
                io.get_mut().idle = false;
                match done {
                    Some(true) => "OK idle completed",
                    Some(false) => "BAD expected DONE",
                    None => break,
                }
            }
            body => {
                let mut writer = io::BufWriter::with_capacity(2048, io.get_mut());
                let result = mailbox::command(
                    &mut writer,
                    store,
                    authenticated.as_deref().unwrap(),
                    &mut selected,
                    body,
                    &mut response_code,
                )?;
                writer.flush()?;
                result
            }
        };
        if let Some(code) = response_code {
            write!(io.get_mut(), "{} OK {code} completed\r\n", cmd.tag.inner())?
        } else {
            write!(io.get_mut(), "{} {}\r\n", cmd.tag.inner(), answer)?;
        }
        if failures >= 3 {
            io.get_mut().write_all(b"* BYE authentication limit\r\n")?;
            break;
        }
    }
    Ok(())
}

fn idle<S: Read + Write>(
    io: &mut BufReader<connections::Input<S>>,
    store: &Store,
    owner: &str,
    selected: &mut Option<mailbox::Selected>,
) -> io::Result<Option<bool>> {
    io.get_mut().write_all(b"+ idling\r\n")?;
    io.get_mut().flush()?;
    let start = std::time::Instant::now();
    let mut revision = None;
    let mut line = Vec::new();
    loop {
        let now = store.revision();
        if revision != Some(now) {
            if !mailbox::idle_update(io.get_mut(), store, owner, selected)? {
                io.get_mut()
                    .write_all(b"* BYE selected mailbox was deleted\r\n")?;
                return Ok(None);
            }
            io.get_mut().flush()?;
            revision = Some(now);
        }
        match io.fill_buf() {
            Ok([]) => return Ok(None),
            Ok(buf) => {
                let n = buf
                    .iter()
                    .position(|&c| c == b'\n')
                    .map_or(buf.len(), |i| i + 1);
                if line.len() + n > 4096 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                line.extend_from_slice(&buf[..n]);
                io.consume(n);
                if line.ends_with(b"\n") {
                    return Ok(Some(line.eq_ignore_ascii_case(b"DONE\r\n")));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && start.elapsed().as_secs() < 1800 => {
                continue
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                io.get_mut().write_all(b"* BYE reconnect to continue\r\n")?;
                io.get_mut().flush()?;
                return Ok(None);
            }
            Err(e) => return Err(e),
        }
    }
}
