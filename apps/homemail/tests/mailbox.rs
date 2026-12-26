use homemail::{accounts::Accounts, imap, store::Store, Web};
use miniframework::{Reply, Request, Service};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::Arc,
    thread,
};
struct Client {
    socket: BufReader<TcpStream>,
}
impl Client {
    fn new(accounts: Arc<Accounts>, store: Arc<Store>, who: &str, pw: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            imap::session(s, &accounts, &store).unwrap();
        });
        let mut c = Self {
            socket: BufReader::new(TcpStream::connect(addr).unwrap()),
        };
        let mut greeting = String::new();
        c.socket.read_line(&mut greeting).unwrap();
        assert!(greeting.starts_with("* OK"));
        c.ok(&format!("LOGIN {who} {pw}"));
        c
    }
    fn cmd(&mut self, command: &str) -> String {
        write!(self.socket.get_mut(), "t {command}\r\n").unwrap();
        let mut response = String::new();
        loop {
            let mut line = String::new();
            assert_ne!(self.socket.read_line(&mut line).unwrap(), 0);
            response.push_str(&line);
            if line.starts_with("t ") {
                return response;
            }
        }
    }
    fn ok(&mut self, command: &str) -> String {
        let s = self.cmd(command);
        assert!(s.lines().last().unwrap().starts_with("t OK"), "{s}");
        s
    }
}
#[test]
fn expunge_does_not_retarget_a_cached_sequence_number() {
    let dir = tempfile::tempdir().unwrap();
    let a = Arc::new(Accounts::open(&dir.path().join("accounts")).unwrap());
    let pw = a.add_generated("alice").unwrap();
    let b = a.add_generated("bob").unwrap();
    let store = Arc::new(Store::open(&dir.path().join("mail")).unwrap());
    for subject in ["first", "second"] {
        store
            .deliver(
                &a,
                "alice",
                &["alice".into()],
                format!("From: alice@home.local\r\nSubject: {subject}\r\n\r\nhello\r\n").as_bytes(),
            )
            .ok()
            .unwrap();
    }
    let mut one = Client::new(a.clone(), store.clone(), "alice", &pw);
    let mut two = Client::new(a.clone(), store.clone(), "alice", &pw);
    one.ok("SELECT INBOX");
    two.ok("SELECT INBOX");
    one.ok("CREATE Family");
    one.ok("UID MOVE 1 Family");
    assert!(!two.ok("FETCH 1 FLAGS").contains("FETCH ("));
    assert!(two.ok("FETCH 2 FLAGS").contains("* 2 FETCH (UID 2"));
    assert!(two.ok("NOOP").contains("* 1 EXPUNGE"));
    assert!(two.ok("FETCH 1 FLAGS").contains("* 1 FETCH (UID 2"));
    assert!(two.ok("STATUS INBOX (UIDNEXT)").contains("UIDNEXT 3"));
    one.ok("RENAME Family Holiday");
    one.ok("UNSUBSCRIBE Holiday");
    assert!(!one.ok("LSUB \"\" *").contains("Holiday"));
    one.ok("SUBSCRIBE Holiday");
    one.ok("SELECT Holiday");
    one.ok("UID COPY 1 Trash");
    one.ok("UID STORE 1 +FLAGS (\\Deleted)");
    assert!(one.ok("EXPUNGE").contains("* 1 EXPUNGE"));
    one.ok("DELETE Holiday");
    one.ok("CREATE Holiday");
    assert!(one.ok("SELECT Holiday").contains("* 0 EXISTS"));
    let mut bob = Client::new(a.clone(), store.clone(), "bob", &b);
    assert!(bob.ok("SELECT Trash").contains("* 0 EXISTS"));
    assert!(bob.cmd("SELECT Holiday").contains("t NO"));
    for client in [&mut one, &mut two, &mut bob] {
        client.ok("LOGOUT");
    }
}
struct Browser<'a> {
    web: &'a Web,
    cookie: String,
}
impl Browser<'_> {
    fn request(&mut self, m: &str, route: &str, body: &[u8]) -> (u16, Vec<u8>) {
        let uri = format!("/mail-api/{route}");
        let headers = vec![
            ("Origin".into(), "https://home".into()),
            ("Host".into(), "home".into()),
            ("Cookie".into(), self.cookie.clone()),
            ("Accept".into(), "application/json".into()),
        ];
        let req = Request::new(m, &uri, &headers, body, true);
        let (mut buf, mut scratch) = (vec![], vec![]);
        let mut r = Reply::new(&mut buf, &mut scratch, 131072);
        self.web.handle(&req, &mut r);
        if let Some((_, v)) = r.headers().iter().find(|(k, _)| k == "Set-Cookie") {
            self.cookie = v.split(';').next().unwrap().into();
        }
        (r.status(), r.body().to_vec())
    }
    fn login(&mut self, id: &str, pw: &str) {
        assert_eq!(
            self.request(
                "POST",
                "login",
                &serde_json::to_vec(&json!({"name":id,"password":pw})).unwrap()
            )
            .0,
            200
        );
    }
    fn list(&mut self, route: &str) -> Value {
        let (code, body) = self.request("GET", route, &[]);
        assert_eq!(code, 200);
        serde_json::from_slice(&body).unwrap()
    }
}
#[test]
fn durable_web_retry_and_paged_cross_client_sync() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::open(&dir.path().join("accounts")).unwrap());
    let alice = accounts.add_generated("alice").unwrap();
    let bob = accounts.add_generated("bob").unwrap();
    let path = dir.path().join("mail");
    let send = "send?to=bob&token=12345678-0000-0000-0000-000000000001";
    let message = b"From: alice@home.local\r\nTo: bob@home.local\r\n\r\nhello\r\n";
    {
        let store = Arc::new(Store::open(&path).unwrap());
        let web = Web::with_store(Some(accounts.clone()), Some(store));
        let mut a = Browser {
            web: &web,
            cookie: String::new(),
        };
        a.login("alice", &alice);
        assert_eq!(a.request("POST", send, message).0, 200);
    }
    let store = Arc::new(Store::open(&path).unwrap());
    let web = Web::with_store(Some(accounts.clone()), Some(store.clone()));
    let mut a = Browser {
        web: &web,
        cookie: String::new(),
    };
    a.login("alice", &alice);
    assert_eq!(a.request("POST", send, message).0, 200);
    assert_eq!(a.request("POST", send, b"different").0, 409);
    assert_eq!(
        a.list("sync?folder=Sent")["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(a.request("GET", "raw?folder=INBOX&uid=1", &[]).0, 404);
    let mut b = Browser {
        web: &web,
        cookie: String::new(),
    };
    b.login("bob", &bob);
    assert_eq!(
        b.list("sync?folder=INBOX")["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for _ in 0..19 {
        store
            .deliver(&accounts, "alice", &["bob".into()], message)
            .ok()
            .unwrap();
    }
    let first = b.list("sync?folder=INBOX");
    let cutoff = first["until"].as_u64().unwrap();
    let next = first["next"].as_u64().unwrap();
    assert_eq!(next, 16);
    assert_eq!(
        b.request("POST", "move?folder=INBOX&uid=19&to=Trash", b"")
            .0,
        200
    );
    store
        .deliver(&accounts, "alice", &["bob".into()], message)
        .ok()
        .unwrap();
    let last = b.list(&format!("sync?folder=INBOX&after={next}&until={cutoff}"));
    assert_eq!(last["items"].as_array().unwrap().len(), 3);
    let delta = b.list(&format!("sync?folder=INBOX&since={cutoff}"));
    assert_eq!(delta["items"][0], json!({"uid":19,"removed":true}));
    assert_eq!(delta["items"][1]["uid"], 21);
}

#[test]
fn fetches_nested_mime_sections_and_ranges() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::open(&dir.path().join("accounts")).unwrap());
    let pw = accounts.add_generated("alice").unwrap();
    let store = Arc::new(Store::open(&dir.path().join("mail")).unwrap());
    let raw = b"From: alice@home.local\r\nSubject: Attached letter\r\nContent-Type: message/rfc822\r\n\r\nFrom: bob@home.local\r\nSubject: Letter\r\n\r\nabcdef\r\n";
    store
        .deliver(&accounts, "alice", &["alice".into()], raw)
        .ok()
        .unwrap();
    let mut c = Client::new(accounts, store, "alice", &pw);
    c.ok("SELECT INBOX");
    let data=c.ok("UID FETCH 1 (BODYSTRUCTURE BODY.PEEK[1.HEADER.FIELDS (Subject)] BODY.PEEK[1.1]<1.3> BODY.PEEK[3])");
    assert!(data.contains("BODYSTRUCTURE (\"message\" \"rfc822\""));
    assert!(data.contains("Subject: Letter\r\n\r\n"));
    assert!(data.contains("BODY[1.1]<1> {3}\r\nbcd"));
    assert!(data.contains("BODY[3] NIL"));
    c.ok("LOGOUT");
}

#[test]
fn keywords_and_nested_archives_survive_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::open(&dir.path().join("accounts")).unwrap());
    let pw = accounts.add_generated("alice").unwrap();
    let path = dir.path().join("mail");
    {
        let store = Arc::new(Store::open(&path).unwrap());
        let mut one = Client::new(accounts.clone(), store.clone(), "alice", &pw);
        let mut two = Client::new(accounts.clone(), store, "alice", &pw);
        one.ok("CREATE School/2026");
        let root = one.ok("LIST \"\" %");
        assert!(root.contains("(\\Noselect) \"/\" \"School\"") && !root.contains("School/2026"));
        one.ok("CREATE &AMk-");
        one.ok("CREATE &Amk-");
        assert!(!one.ok("LIST \"\" &AMk-").contains("&Amk-"));
        one.ok("SELECT INBOX");
        two.ok("SELECT INBOX");
        for uid in 1..=3 {
            let raw = "From: alice@home.local\r\nSubject: Test\r\n\r\nhi\r\n";
            let response = one.ok(&format!(
                "APPEND INBOX ($Label1) {{{}}}\r\n{raw}",
                raw.len()
            ));
            assert!(response.contains("[APPENDUID") && response.contains(&format!(" {uid}]")));
        }
        two.ok("NOOP");
        one.ok("UID STORE 1 +FLAGS (Homework)");
        let update = two.ok("NOOP");
        assert!(update.contains("FETCH") && update.contains("homework"));
        assert!(two
            .ok("UID SEARCH KEYWORD $LABEL1")
            .contains("* SEARCH 1 2 3"));
        let status = one.ok("STATUS School/2026 (UIDVALIDITY)");
        let validity = status
            .split("UIDVALIDITY ")
            .nth(1)
            .unwrap()
            .split(')')
            .next()
            .unwrap();
        let copied = one.ok("UID COPY 2:3 School/2026");
        assert!(copied.contains(&format!("t OK [COPYUID {validity} 2:3 1:2]")));
        let moved = one.ok("UID MOVE 1 School/2026");
        assert!(moved.contains(&format!("* OK [COPYUID {validity} 1 3]")));
        assert!(moved.find("[COPYUID").unwrap() < moved.find("EXPUNGE").unwrap());
        one.ok("UID STORE 2:3 +FLAGS (\\Deleted)");
        one.ok("UID EXPUNGE 2");
        assert!(one.ok("UID SEARCH DELETED").contains("* SEARCH 3"));
        one.ok("RENAME School Archive");
        one.ok("LOGOUT");
        two.ok("LOGOUT");
    }
    let mut reopened = Client::new(
        accounts,
        Arc::new(Store::open(&path).unwrap()),
        "alice",
        &pw,
    );
    reopened.ok("SELECT Archive/2026");
    let flags = reopened.ok("UID FETCH 3 FLAGS");
    assert!(flags.contains("$label1") && flags.contains("homework"));
    reopened.ok("LOGOUT");
}

#[test]
fn pop_quit_uses_snapshot_uids_across_an_imap_move_and_delivery() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::open(&dir.path().join("accounts")).unwrap());
    let pw = accounts.add_generated("alice").unwrap();
    let store = Arc::new(Store::open(&dir.path().join("mail")).unwrap());
    let raw = b"From: alice@home.local\r\nSubject: snapshot\r\n\r\nbody\r\n";
    let deliver = || {
        store
            .deliver(&accounts, "alice", &["alice".into()], raw)
            .ok()
            .unwrap()
    };
    deliver();
    deliver();
    let mut imap = Client::new(accounts.clone(), store.clone(), "alice", &pw);
    imap.ok("SELECT INBOX");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (users, mail) = (accounts.clone(), store.clone());
    let worker = thread::spawn(move || {
        homemail::pop3::session(listener.accept().unwrap().0, &users, &mail).unwrap()
    });
    let mut pop = BufReader::new(TcpStream::connect(addr).unwrap());
    let mut line = String::new();
    pop.read_line(&mut line).unwrap();
    let mut send = |cmd: &str| {
        write!(pop.get_mut(), "{cmd}\r\n").unwrap();
        line.clear();
        pop.read_line(&mut line).unwrap();
        line.clone()
    };
    assert!(send("USER alice").starts_with("+OK"));
    assert!(send(&format!("PASS {pw}")).starts_with("+OK"));
    imap.ok("UID MOVE 1 Trash");
    deliver();
    assert!(send("UIDL 1").contains("hm-1"));
    assert!(send("UIDL 3").starts_with("-ERR"));
    assert!(send("DELE 1").starts_with("+OK"));
    assert!(send("DELE 2").starts_with("+OK"));
    let web = Web::with_store(Some(accounts.clone()), Some(store.clone()));
    let mut browser = Browser {
        web: &web,
        cookie: String::new(),
    };
    browser.login("alice", &pw);
    assert_eq!(browser.request("GET", "raw?folder=INBOX&uid=2", b"").0, 200);
    assert!(send("QUIT").starts_with("+OK"));
    worker.join().unwrap();
    assert_eq!(browser.request("GET", "raw?folder=INBOX&uid=2", b"").0, 404);
    assert_eq!(browser.request("GET", "raw?folder=Trash&uid=1", b"").1, raw);
    assert!(imap.ok("UID SEARCH ALL").contains("* SEARCH 3\r\n"));
    imap.ok("LOGOUT");
}

#[test]
fn shoji_navigation_is_read_only_paged_and_scoped_to_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let a = Arc::new(Accounts::open(&dir.path().join("accounts")).unwrap());
    let alice = a.add_generated("alice").unwrap();
    let bob = a.add_generated("bob").unwrap();
    let store = Arc::new(Store::open(&dir.path().join("mail")).unwrap());
    let web = Web::with_store(Some(a.clone()), Some(store.clone()));
    let mut browser = Browser {
        web: &web,
        cookie: String::new(),
    };
    for i in 1..=7 {
        let mime = if i == 6 { "text/html" } else { "text/plain" };
        store.deliver(&a,"alice",&["alice".into()],format!("From: alice@home.local\r\nSubject: letter {i}\r\nContent-Type: {mime}\r\n\r\nhello {i}\r\n").as_bytes()).ok().unwrap();
    }
    let welcome = browser.list("shoji");
    assert_eq!(welcome["account"], "");
    assert!(!welcome.to_string().contains("alice"));
    browser.login("alice", &alice);
    let home = browser.list("shoji");
    let follow = |v: &Value| format!("shoji{}", v["target"].as_str().unwrap());
    let inbox = follow(&home["controls"][0]);
    let page = browser.list(&inbox);
    let rows = &page["controls"];
    assert_eq!(rows[0]["label"], "letter 7");
    assert_eq!(rows[6]["label"], "Older");
    let detail = follow(&rows[0]);
    assert!(browser.list(&detail).to_string().contains("hello 7"));
    assert!(!browser
        .list(&follow(&rows[1]))
        .to_string()
        .contains("hello 6"));
    let older = browser.list(&follow(&rows[6]));
    assert_eq!(older["controls"][0]["label"], "letter 1");
    assert_eq!(browser.list("sync?folder=INBOX")["items"][6]["flags"], 0);
    assert_eq!(browser.request("GET", "shoji?mailbox=stale", &[]).0, 409);
    browser.login("bob", &bob);
    assert_eq!(browser.request("GET", &detail, &[]).0, 409);
    assert_eq!(browser.request("POST", "logout", &[]).0, 200);
    assert_eq!(browser.list(&detail), welcome);
}
