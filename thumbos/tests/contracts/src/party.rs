//! Exercise Party’s real server-owned screens without a board or network.
use miniframework::{Reply, Request, Service, kv::MemKv};
use serde_json::{Value, json};
use std::sync::Arc;
pub fn verify(dir: &std::path::Path) {
    let app = party::App::open(
        Arc::new(MemKv::default()),
        party::Limits {
            pin_rounds: 2,
            ..party::Limits::board()
        },
    )
    .unwrap();
    let mut cookie = String::new();
    let mut call = |method: &str, path: &str, data: Value| {
        let mut headers = vec![
            ("Host".into(), "party.local".into()),
            ("Origin".into(), "https://party.local".into()),
            ("Content-Type".into(), "application/json".into()),
            ("Accept".into(), "application/json".into()),
        ];
        if !cookie.is_empty() {
            headers.push(("Cookie".into(), cookie.clone()));
        }
        let body = if data.is_null() {
            vec![]
        } else {
            serde_json::to_vec(&data).unwrap()
        };
        let req = Request::new(method, path, &headers, &body, true);
        let (mut bytes, mut spare) = (vec![], vec![]);
        let mut reply = Reply::new(&mut bytes, &mut spare, 262144);
        app.handle(&req, &mut reply);
        let value: Value = serde_json::from_slice(reply.body()).unwrap();
        assert!(
            (200..300).contains(&reply.status()),
            "{path} returned {} {}",
            reply.status(),
            value["message"]
        );
        if let Some((_, s)) = reply
            .headers()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
        {
            cookie = s.split(';').next().unwrap().into();
        }
        value
    };
    let root = party::shoji::LINKS
        .iter()
        .find(|a| a.0 == "shoji")
        .unwrap()
        .1;
    let guest = call("GET", root, Value::Null);
    assert_eq!(guest["schema"], "shoji.ui/1");
    let mut screens = vec![guest];
    call(
        "POST",
        "/api/v1/setup",
        json!({"display_name":"Local Test","email":"guest@home","pin":"1384"}),
    );
    call("POST", "/api/v1/auth/logout", json!({}));
    if std::env::args().any(|s| s == "mail") {
        let actions: Vec<Value> =
            serde_json::from_slice(&std::fs::read(dir.join("actions.json")).unwrap()).unwrap();
        assert_eq!(actions.len(), 4);
        let mut result = Value::Null;
        for action in actions {
            result = call(
                action["method"].as_str().unwrap(),
                action["target"].as_str().unwrap(),
                action["body"].clone(),
            );
        }
        assert_eq!(result["mine"]["status"], "going");
        println!("Party replayed sign-in, club, event and RSVP from Shoji forms.");
        return;
    }
    let login = call("GET", &format!("{root}?page=account"), Value::Null);
    let form = login["controls"].as_array().unwrap();
    let submit = form.last().unwrap();
    call(
        submit["method"].as_str().unwrap(),
        submit["target"].as_str().unwrap(),
        json!({"login":"Local Test","pin":"1384"}),
    );
    screens.push(login);
    let group = call(
        "POST",
        "/api/v1/groups",
        json!({"name":"Astronomy Club","kind":"club","visibility":"public","join":"open","about":"Watch the sky"}),
    );
    let id = &group["id"];
    let start = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 604800;
    let event = call(
        "POST",
        &format!("/api/v1/groups/{id}/events"),
        json!({"kind":"party","title":"Viewing night","start":start,"place":"Park","where_kind":"place","visibility":"group","status":"scheduled","capacity":20}),
    );
    let e = &event["event"]["id"];
    for route in [
        "upcoming".into(),
        "mine".into(),
        "past".into(),
        "joined".into(),
        "clubs".into(),
        "newclub".into(),
        "account".into(),
        "notices".into(),
        format!("club&id={id}"),
        format!("members&id={id}"),
        format!("newevent&id={id}"),
        format!("event&id={e}"),
        format!("answer&id={e}"),
    ] {
        let view = call("GET", &format!("{root}?page={route}"), Value::Null);
        assert_eq!(view["schema"], "shoji.ui/1");
        assert!(!view["account"].as_str().unwrap().is_empty());
        screens.push(view);
    }
    let submit = screens.last().unwrap()["controls"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    let changed = call(
        submit["method"].as_str().unwrap(),
        submit["target"].as_str().unwrap(),
        json!({"status":"going","rev_seen":event["event"]["rev"],"note":"See you there"}),
    );
    assert_eq!(changed["mine"]["status"], "going");
    screens.push(call(
        "GET",
        &format!("{root}?page=guests&id={e}"),
        Value::Null,
    ));
    std::fs::write(
        dir.join("screens.json"),
        serde_json::to_vec(&screens).unwrap(),
    )
    .unwrap();
    println!(
        "Party served {} screens and accepted a disposable RSVP.",
        screens.len()
    );
}
