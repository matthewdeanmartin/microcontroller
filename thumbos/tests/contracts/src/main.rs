use mastobots::{
    api::{self, Ctx, Platform},
    http::Request,
    service::Service,
    store::MemStore,
};
mod party;
mod town;
fn main() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("SHOJI_CONTRACT_DIR").expect("Run make contracts"),
    );
    party::verify(&dir);
    if std::env::args().any(|s| s == "mail") {
        let bytes = std::fs::read(dir.join("message.eml")).unwrap();
        homemail::message::validate(&bytes, "test@home.local").unwrap();
        println!("Home Mail accepted Shoji MIME message.");
        return;
    }
    town::verify(&dir);
    let mut svc = Service::open(MemStore::default(), mastobots::bots::all()).unwrap();
    let ctx = Ctx {
        platform: || Platform {
            target: "test",
            ..Default::default()
        },
        tls: None,
    };
    let tok = svc.sessions.start(1000);
    let mut run = |verb: &str, path: &str, body: &str| {
        let mut r = Request::new(verb, path).with_header("Authorization", &format!("Bearer {tok}"));
        r.body = body.as_bytes().to_vec();
        let v = api::handle(&mut svc, &ctx, &r, Some(1790000000000), 1000);
        assert_eq!(v.status, 200);
        v.json_body()
    };
    let roster = run("GET", "/api/v1/bots", "");
    let v = roster.as_array().unwrap();
    let mut keys = std::collections::BTreeSet::new();
    let mut fields = 0;
    for b in v {
        for f in b["settings"].as_array().unwrap() {
            keys.insert(f["kind"].as_str().unwrap());
            fields += 1;
        }
        let path = format!("/api/v1/bots/{}", b["id"].as_str().unwrap());
        let one = run("GET", &path, "");
        assert_eq!(one["id"], b["id"]);
        let saved = run("PATCH", &path, r#"{"enabled":false}"#);
        assert_eq!(saved["enabled"], false);
    }
    println!(
        "{} bots, {} settings, {} bytes, kinds {:?}",
        v.len(),
        fields,
        roster.to_string().len(),
        keys
    );
    std::fs::write(dir.join("roster.json"), roster.to_string()).unwrap();
}
