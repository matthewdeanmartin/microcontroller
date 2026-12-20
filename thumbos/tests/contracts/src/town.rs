//! Only an in-memory Mastomini instance. No sockets, accounts or disk store.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use mastomini::{
    api::{Ctx, handle},
    domain::{Config, Service},
    http::Request,
    store::mem::MemStore,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
pub fn verify(dir: &std::path::Path) {
    let ctx = Ctx::new("https://mastomini.test");
    let mut svc = Service::open(
        MemStore::default(),
        Config {
            host: ctx.host().into(),
            password_rounds: 1,
        },
    )
    .unwrap();
    let mut now = 1790000000000;
    let mut token = String::new();
    let mut call = |path: &str, v: Value, bearer: &str| {
        now += 1;
        let mut req = if v.is_null() {
            Request::new("GET", path)
        } else {
            Request::new("POST", path).with_body("application/json", v.to_string())
        };
        if !bearer.is_empty() {
            req = req.with_header("Authorization", &format!("Bearer {bearer}"));
        }
        let r = handle(&mut svc, &ctx, &req, Some(now));
        assert!(
            (200..300).contains(&r.status),
            "{path} returned {}",
            r.status
        );
        r
    };
    call(
        "/api/mastomini/v1/provision",
        json!({"username":"test","password":"testpassword","title":"Home"}),
        &token,
    );
    let redirect = "urn:ietf:wg:oauth:2.0:oob";
    let app = call(
        "/api/v1/apps",
        json!({"client_name":"Shoji TownSquare","redirect_uris":redirect,"scopes":"read write"}),
        &token,
    )
    .json_body();
    let verifier = URL_SAFE_NO_PAD.encode([123u8; 32]);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let auth = call(
        "/oauth/authorize",
        json!({"client_id":app["client_id"],"redirect_uri":redirect,"scope":"read write","code_challenge":challenge,"code_challenge_method":"S256","response_type":"code","username":"test","password":"testpassword","decision":"approve"}),
        &token,
    );
    let html = String::from_utf8(auth.body).unwrap();
    let code = html
        .split_once("<code id=\"code\">")
        .unwrap()
        .1
        .split_once("</code>")
        .unwrap()
        .0;
    let auth=call("/oauth/token",json!({"client_id":app["client_id"],"code_verifier":verifier,"grant_type":"authorization_code","code":code,"redirect_uri":redirect}),&token).json_body();
    token = auth["access_token"].as_str().unwrap().into();
    let user = call("/api/v1/accounts/verify_credentials", Value::Null, &token).json_body();
    assert_eq!(user["acct"], "test");
    let post = call(
        "/api/v1/statuses",
        json!({"status":"Offline sample","visibility":"public"}),
        &token,
    )
    .json_body();
    let id = post["id"].as_str().unwrap();
    let paths = [
        "home".into(),
        "local".into(),
        "saved".into(),
        "compose".into(),
        format!("post&id={id}"),
        format!("reply&id={id}"),
    ];
    let mut pages = vec![];
    for path in paths {
        let doc = call(&format!("/api/v1/shoji?page={path}"), Value::Null, &token).json_body();
        assert_eq!(doc["account"], "test");
        assert_eq!(doc["schema"], "shoji.ui/1");
        pages.push(doc);
    }
    assert!(pages[0].to_string().contains("Offline sample"));
    std::fs::write(
        dir.join("town-screens.json"),
        serde_json::to_vec(&pages).unwrap(),
    )
    .unwrap();
    call(
        "/api/v1/statuses",
        json!({"status":"A reply","in_reply_to_id":id,"visibility":"unlisted"}),
        &token,
    );
    for action in ["favourite", "unfavourite", "reblog", "unreblog"] {
        call(
            &format!("/api/v1/statuses/{id}/{action}"),
            json!({}),
            &token,
        );
    }
    let thread = call(
        &format!("/api/v1/statuses/{id}/context"),
        Value::Null,
        &token,
    )
    .json_body();
    assert!(!thread["descendants"].as_array().unwrap().is_empty());
    for p in [
        "timelines/home?limit=15",
        "timelines/public?limit=15",
        "notifications?limit=15",
        "notifications/unread_count",
    ] {
        call(&format!("/api/v1/{p}"), Value::Null, &token);
    }
    call(
        &format!(
            "/api/v1/accounts/{}/statuses?limit=15",
            user["id"].as_str().unwrap()
        ),
        Value::Null,
        &token,
    );
    call(
        "/api/v1/markers",
        json!({"notifications":{"last_read_id":"1"}}),
        &token,
    );
    call("/oauth/revoke", json!({"token":token}), &token);
    println!("Mastomini approved PKCE, timeline and social actions in memory.");
}
