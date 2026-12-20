use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

const OVERVIEW: &str = r#"{"boards":[{"host":"kitchen","status":"warn","readings":4,"resets":[{"kind":"brownout","at_ms":60000}],"heap_kib":200,"rssi":-68}],"findings":[{"host":"kitchen","rule":"signal","action":"notify","since_ms":70000,"todo":"Inspect antenna"}],"observations":["Weak signal"]}"#;
const HISTORY: &str = r#"{"hosts":["kitchen"],"days":[{"at_ms":100000,"statuses":"w"}],"events":[{"at_ms":70000,"host":"kitchen","status":"pending","check":"signal","detail":"Weak"}]}"#;
const PENDING: &str = r#"{"pending":{"board":"kitchen","stage":"pending","action":"restart","summary":"Inspect first","evidence":"No readings","not_before_ms":100000,"expires_ms":150000,"code":"do-not-render"}}"#;

fn fixture(routes: Vec<(&'static str, u16, &'static str)>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        for (path, code, response) in routes {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut headers).unwrap(), 0);
            }
            assert!(headers.starts_with(&format!("{path} HTTP/1.1")));
            let headers = headers.to_ascii_lowercase();
            let public = path.ends_with("/login") || path.contains("/issues?");
            assert_eq!(headers.contains("authorization:"), !public);
            if !public {
                assert!(headers.contains("authorization: bearer test-token"));
            }
            if path.ends_with("/login") {
                let mut body = [0; br#"{"password":"fixture"}"#.len()];
                reader.read_exact(&mut body).unwrap();
                assert_eq!(&body, br#"{"password":"fixture"}"#);
            }
            write!(
                stream,
                "HTTP/1.1 {code} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                response.len()
            )
            .unwrap();
        }
    });
    (origin, handle)
}
const LOGIN: (&str, u16, &str) = ("POST /api/v1/login", 200, r#"{"token":"test-token"}"#);

#[test]
fn signed_in_views_render_without_approval_material() {
    let ctx = Context::default();
    setup(&ctx);
    let (tx, _) = std::sync::mpsc::channel();
    let (_, rx) = std::sync::mpsc::channel();
    let mut app = Console {
        base: "https://example.local".into(),
        password: String::new(),
        tab: 0,
        selected: String::new(),
        tx,
        rx,
        busy: false,
        signed_in: true,
        report: Some(Report {
            overview: serde_json::from_str(OVERVIEW).unwrap(),
            history: serde_json::from_str(HISTORY).unwrap(),
            actions: serde_json::from_str(PENDING).unwrap(),
        }),
        issues: Some(Issues {
            issues: vec![Issue {
                id: 7,
                title: "Heap alert".into(),
                priority: "high".into(),
                count: 2,
            }],
            total: 1,
        }),
        status: String::new(),
        fetched: now(),
    };
    for (tab, expected) in [
        "brownout",
        "Inspect antenna",
        "Weak",
        "Inspect first",
        "Heap alert",
    ]
    .iter()
    .enumerate()
    {
        app.tab = tab;
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(815., 490.))),
                ..Default::default()
            },
            |ctx| {
                console(ctx, "Test", "Ready", |ui| app.body(ui));
            },
        );
        let text = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains(expected), "{text}");
        assert!(!text.contains("do-not-render"));
    }
    app.signed_in = false;
}
#[test]
fn read_only_session_and_separate_tracker() {
    let (base, worker) = fixture(vec![
        LOGIN,
        ("GET /api/v1/bots/sre/overview", 200, OVERVIEW),
        ("GET /api/v1/bots/sre/history", 200, HISTORY),
        ("GET /api/v1/bots/sre/actions", 200, PENDING),
        (
            "GET /api/v1/issues?state=open&label=sre&limit=50",
            200,
            r#"{"issues":[{"id":3,"priority":"high","count":1,"title":"Low heap"}],"total":1}"#,
        ),
        ("POST /api/v1/logout", 200, "{}"),
    ]);
    let mut session = Session::login(&base, "fixture".into(), None).unwrap();
    let report = session.report().unwrap();
    assert_eq!(report.overview.boards[0].host, "kitchen");
    assert_eq!(report.history.events[0].status, "pending");
    assert_eq!(report.actions.pending.as_ref().unwrap().stage, "pending");
    assert_eq!(issues(&base).unwrap().issues[0].id, 3);
    assert!(session.logout());
    assert!(session.token.is_empty());
    worker.join().unwrap();
}
#[test]
fn expiry_clears_session_and_rate_limit_is_not_retried() {
    let (base, worker) = fixture(vec![
        LOGIN,
        ("GET /api/v1/bots/sre/overview", 401, "{}"),
        ("POST /api/v1/login", 429, "{}"),
    ]);
    let (tx, rx) = start(Context::default(), base);
    for reason in ["expired", "Too many"] {
        tx.send(Request::Login("fixture".into())).unwrap();
        let Answer::SignedOut(message) = rx.recv_timeout(Duration::from_secs(5)).unwrap() else {
            panic!("Session retained")
        };
        assert!(message.contains(reason));
    }
    worker.join().unwrap();
}
#[test]
#[ignore = "reads only public data on household devices"]
fn live_sre() {
    let base = "https://mastomini-bots.local";
    let client = remote::http_client(base, "SHOJI_SRE_IP", admin::CA).unwrap();
    for resource in ["overview", "actions", "history"] {
        assert_eq!(
            client
                .get(format!("{base}/api/v1/bots/sre/{resource}"))
                .send()
                .unwrap()
                .status(),
            401
        );
    }
    let list = issues("https://ops-api.local").unwrap();
    println!("{} open SRE issues", list.total);
}
