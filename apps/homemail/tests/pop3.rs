use homemail::{accounts::Accounts, pop3, store::Store};
use std::io::{self, Cursor, Read, Write};
struct Wire {
    commands: Cursor<Vec<u8>>,
    replies: Vec<u8>,
    write_limit: usize,
}
impl Read for Wire {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.commands.read(b)
    }
}
impl Write for Wire {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let remaining = self.write_limit.saturating_sub(self.replies.len());
        if remaining == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.replies.write(&b[..b.len().min(remaining)])
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn call(accounts: &Accounts, store: &Store, commands: &str) -> String {
    let mut wire = Wire {
        commands: Cursor::new(commands.as_bytes().to_vec()),
        replies: vec![],
        write_limit: usize::MAX,
    };
    pop3::session(&mut wire, accounts, store).unwrap();
    String::from_utf8(wire.replies).unwrap()
}

#[test]
fn maildrop_updates_and_wire_encoding() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Accounts::open(&dir.path().join("accounts")).unwrap();
    let pw = " a b ";
    accounts.add("alice", pw).unwrap();
    let bob = accounts.add_generated("bob").unwrap();
    let path = dir.path().join("mail");
    let store = Store::open(&path).unwrap();
    let raw = b"From: alice@home.local\nSubject: hello\n\n.one\n..two";
    let canon = "From: alice@home.local\r\nSubject: hello\r\n\r\n.one\r\n..two\r\n";
    for _ in 0..2 {
        store
            .deliver(&accounts, "alice", &["alice".into(), "bob".into()], raw)
            .ok()
            .unwrap();
    }
    let login = format!("USER alice@home.local\r\nPASS {pw}\r\n");
    let run = |s: &str| call(&accounts, &store, &format!("{login}{s}"));
    assert!(
        call(
            &accounts,
            &store,
            "RETR 1\r\nUSER alice\r\nPASS wrong\r\nSTAT\r\n"
        )
        .matches("-ERR")
        .count()
            == 3
    );
    // Lose the transport partway through RETR, with a deletion pending.
    let mut broken = Wire {
        commands: Cursor::new(format!("{login}DELE 1\r\nRETR 2\r\nQUIT\r\n").into_bytes()),
        replies: vec![],
        write_limit: run("DELE 1\r\n").len() + 20,
    };
    assert_eq!(
        pop3::session(&mut broken, &accounts, &store)
            .unwrap_err()
            .kind(),
        io::ErrorKind::BrokenPipe
    );
    assert!(run("UIDL\r\nRETR 2\r\nQUIT\r\n").contains("1 hm-1\r\n2 hm-2\r\n"));
    let cmds=run("LIST 1\r\nSTAT\r\nUIDL\r\nTOP 1 0\r\nTOP 1 1\r\nRETR 2\r\nDELE 1\r\nRETR 1\r\nQUIT extra\r\n");
    assert!(cmds.contains(&format!(
        "+OK 1 {}\r\n+OK 2 {}",
        canon.len(),
        2 * canon.len()
    )));
    assert!(cmds.contains("1 hm-1\r\n2 hm-2\r\n.\r\n"));
    assert!(cmds.contains("Subject: hello\r\n\r\n.\r\n"));
    assert!(cmds.contains("Subject: hello\r\n\r\n..one\r\n.\r\n"));
    assert!(cmds.contains("..one\r\n...two\r\n.\r\n"));
    assert_eq!(cmds.matches("-ERR").count(), 2);
    assert!(run("DELE 1\r\nRSET\r\nUIDL 1\r\nQUIT\r\n").contains("+OK 1 hm-1"));
    assert!(run("DELE 1\r\nUIDL\r\nQUIT\r\n").contains("+OK\r\n2 hm-2\r\n.\r\n"));
    drop(store);
    let store = Store::open(&path).unwrap();
    let result = call(&accounts, &store, &format!("{login}UIDL\r\nQUIT\r\n"));
    assert!(result.contains("+OK\r\n1 hm-2\r\n.\r\n"));
    assert!(call(
        &accounts,
        &store,
        &format!("USER bob\r\nPASS {bob}\r\nUIDL\r\nQUIT\r\n")
    )
    .contains("1 hm-1\r\n2 hm-2"));
}
