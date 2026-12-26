use base64::{engine::general_purpose::STANDARD, Engine};
use homemail::{
    accounts::Accounts,
    message::{validate, MAX_ATTACHMENT, MAX_MESSAGE},
    store::Store,
};
use std::{
    fs,
    io::{self, Cursor, Read, Write},
};

#[test]
fn limits_are_inclusive() {
    let mut raw = b"From: a@home.local\r\n\r\n".to_vec();
    raw.resize(MAX_MESSAGE, b'a');
    assert!(validate(&raw, "a@home.local").is_ok());
    raw.push(b'b');
    assert!(validate(&raw, "a@home.local").is_err());
    for n in [MAX_ATTACHMENT, MAX_ATTACHMENT + 1] {
        let part = STANDARD.encode(vec![0; n]);
        let mail=format!("From: a@home.local\r\nContent-Type: multipart/mixed; boundary=test\r\n\r\n--test\r\nContent-Type: image/png\r\nContent-Disposition: inline\r\nContent-Transfer-Encoding: base64\r\n\r\n{part}\r\n--test--\r\n");
        assert_eq!(
            validate(mail.as_bytes(), "a@home.local").is_ok(),
            n == MAX_ATTACHMENT
        );
    }
}
struct Conversation {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
}
impl Read for &mut Conversation {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.input.read(b)
    }
}
impl Write for &mut Conversation {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.output.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
#[test]
fn smtp_delivery_recovers_every_torn_suffix() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Accounts::open(&dir.path().join("accounts")).unwrap();
    for name in ["a", "b", "c"] {
        accounts
            .add(&format!("{name}@home.local"), "test password")
            .unwrap()
    }
    let path = dir.path().join("mail.log");
    let store = Store::open(&path).unwrap();
    let token = STANDARD.encode(b"\0a@home.local\0test password");
    let dialog=format!("EHLO laptop\r\nAUTH PLAIN {token}\r\nMAIL FROM:<a@home.local>\r\nRCPT TO:<b@home.local>\r\nRCPT TO:<someone@external.test>\r\nRCPT TO:<c@home.local>\r\nDATA\r\nFrom: Alice <a@home.local>\r\n\r\n..test\r\n.\r\nQUIT\r\n");
    let mut conn = Conversation {
        input: Cursor::new(dialog.into_bytes()),
        output: vec![],
    };
    homemail::smtp::session(&mut conn, &accounts, &store).unwrap();
    let responses = String::from_utf8(conn.output).unwrap();
    assert!(responses.contains("550 unknown household recipient"));
    assert!(responses.contains("250 delivered"));
    drop(store);
    let record = fs::read(&path).unwrap();
    let envelope_len = u16::from_le_bytes(record[8..10].try_into().unwrap()) as usize;
    let envelope = std::str::from_utf8(&record[10..10 + envelope_len]).unwrap();
    let (recipients, time) = envelope.rsplit_once("\n@time=").unwrap();
    assert_eq!(recipients, "b@home.local\nc@home.local");
    assert!(time.parse::<i64>().unwrap() > 0);
    assert_eq!(
        &record[10 + envelope_len..record.len() - 4],
        b"From: Alice <a@home.local>\r\n\r\n.test\r\n"
    );
    for cut in 0..=record.len() {
        fs::write(&path, [record.as_slice(), &record[..cut]].concat()).unwrap();
        drop(Store::open(&path).unwrap());
        assert_eq!(
            fs::metadata(&path).unwrap().len() as usize,
            record.len() * if cut == record.len() { 2 } else { 1 }
        );
    }
}
#[test]
fn imap_codec_covers_mailbox_operations() {
    use imap_codec::{decode::Decoder, CommandCodec};
    for command in [
        "LIST \"\" \"*\"",
        "SELECT INBOX",
        "UID FETCH 1:* (FLAGS BODY.PEEK[HEADER])",
        "UID STORE 1 +FLAGS (\\Seen)",
        "UID COPY 1 Trash",
        "EXPUNGE",
        "UID SEARCH ALL",
        "APPEND Sent {3}\r\nabc",
    ] {
        assert!(
            CommandCodec::default()
                .decode(format!("a1 {command}\r\n").as_bytes())
                .is_ok(),
            "{command}"
        );
    }
}

#[test]
fn submission_checks_actual_bytes_and_recovers_for_the_next_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Accounts::open(&dir.path().join("accounts")).unwrap();
    let id = "alice@home.local";
    let password = accounts.add_generated(id).unwrap();
    assert!(!accounts.verify(id, b"wrong"));
    let token = STANDARD.encode(format!("\0{id}\0{password}"));
    let mut wire = format!("EHLO phone\r\nAUTH PLAIN {token}\r\n").into_bytes();
    for n in [MAX_MESSAGE + 1, MAX_MESSAGE] {
        wire.extend_from_slice(
            format!("MAIL FROM:<{id}>\r\nRCPT TO:<{id}>\r\nDATA\r\n").as_bytes(),
        );
        let mut body = format!("From: {id}\r\n\r\n").into_bytes();
        while n - body.len() > 900 {
            body.extend_from_slice(&[b'x'; 898]);
            body.extend_from_slice(b"\r\n");
        }
        body.resize(n - 2, b'y');
        body.extend_from_slice(b"\r\n");
        wire.extend_from_slice(&body);
        wire.extend_from_slice(b".\r\n");
    }
    wire.extend_from_slice(b"QUIT\r\n");
    let mut conn = Conversation {
        input: Cursor::new(wire),
        output: vec![],
    };
    let path = dir.path().join("mail.log");
    let store = Store::open(&path).unwrap();
    homemail::smtp::session(&mut conn, &accounts, &store).unwrap();
    let responses = String::from_utf8(conn.output).unwrap();
    assert_eq!(responses.matches("552 message too large").count(), 1);
    assert_eq!(responses.matches("250 delivered").count(), 1);
    drop(store);
    assert_eq!(
        fs::metadata(&path).unwrap().len() as usize,
        12 + 2
            + u16::from_le_bytes(fs::read(&path).unwrap()[8..10].try_into().unwrap()) as usize
            + MAX_MESSAGE
    );
    assert!(!path.with_extension("tmp").exists());
}

#[test]
fn imap_authenticates_the_inferred_username_and_rejects_bad_credentials() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Accounts::open(dir.path()).unwrap();
    let password = accounts.add_generated("matt").unwrap();
    let token = STANDARD.encode(format!("\0matt@homemail.local\0{password}"));
    for attempt in [
        format!("LOGIN matt {password}"),
        format!("AUTHENTICATE PLAIN {token}"),
        format!("AUTHENTICATE PLAIN\r\n{token}"),
    ] {
        let input =
            format!("a1 CAPABILITY\r\na2 LOGIN matt wrong\r\na3 {attempt}\r\na4 LOGOUT\r\n");
        let mut conn = Conversation {
            input: Cursor::new(input.into_bytes()),
            output: vec![],
        };
        homemail::imap::session(
            &mut conn,
            &accounts,
            &Store::open(&dir.path().join("mail.log")).unwrap(),
        )
        .unwrap();
        let replies = String::from_utf8(conn.output).unwrap();
        assert!(replies.contains("IMAP4rev1 AUTH=PLAIN"));
        assert!(replies.contains("a2 NO [AUTHENTICATIONFAILED]"));
        assert!(replies.contains("a3 OK authenticated"));
    }
}

#[test]
fn inbox_and_sent_survive_reopen_and_remain_private() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Accounts::open(&dir.path().join("accounts")).unwrap();
    for owner in ["alice", "bob"] {
        accounts.add(owner, "abcd").unwrap();
    }
    let path = dir.path().join("mail.log");
    let message =
        "From: alice@home.local\r\nTo: bob@home.local\r\nSubject: dinner\r\n\r\nAt six.\r\n";
    let run = |store: &Store, owner: &str, commands: &str| {
        let mut conn = Conversation {
            input: Cursor::new(
                format!("a LOGIN {owner} abcd\r\n{commands}z LOGOUT\r\n").into_bytes(),
            ),
            output: Vec::new(),
        };
        homemail::imap::session(&mut conn, &accounts, store).unwrap();
        String::from_utf8(conn.output).unwrap()
    };
    let store = Store::open(&path).unwrap();
    store
        .deliver(&accounts, "alice", &["bob".into()], message.as_bytes())
        .ok()
        .unwrap();
    let reply = run(
        &store,
        "alice",
        &format!(
            "b APPEND Sent (\\Seen) UTF8 (~{{{}}}\r\n{message})\r\nc SELECT INBOX\r\n",
            message.len()
        ),
    );
    assert!(reply.contains("b OK [APPENDUID 1 1] completed"));
    assert!(reply.contains("* 0 EXISTS"));
    drop(store);
    let store = Store::open(&path).unwrap();
    let reply = run(&store, "bob", "b SELECT INBOX\r\nc UID FETCH 1 (FLAGS BODY.PEEK[HEADER.FIELDS (Subject)])\r\nd UID FETCH 1 (BODY[])\r\ne SELECT Sent\r\n");
    assert!(reply.contains("FLAGS ()"));
    assert!(reply.contains("Subject: dinner\r\n\r\n)"));
    assert!(reply.contains(message));
    assert!(reply.contains("* 0 EXISTS"));
    let reply = run(
        &store,
        "alice",
        "b EXAMINE Sent\r\nc UID FETCH 1 (FLAGS BODY.PEEK[])\r\n",
    );
    assert!(reply.contains("FLAGS (\\Seen)"));
    assert!(reply.contains(message));
    let reply = run(&store, "bob", "b SELECT INBOX\r\nc UID FETCH 1 (FLAGS)\r\n");
    assert!(reply.contains("FLAGS (\\Seen)"));
}
