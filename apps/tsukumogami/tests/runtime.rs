use miniframework::fetch::{Fetch, Fetched, Outgoing};
use serde_json::{json, Value};
use std::{collections::VecDeque, fs, io, path::PathBuf, sync::Mutex};
use tsukumogami::{
    access::{digest, token, Access},
    engine::{plan, Engine, Job, Step},
    router::{Router, URL, YEAR},
    state::{now, State, Vault},
    Scope::{Ops, Personal},
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(token().unwrap());
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Fake(Mutex<VecDeque<Value>>);
impl Fetch for Fake {
    fn get(&self, url: &str, _: &str, _: usize) -> io::Result<Fetched> {
        assert_eq!(url, "https://mastomini.local/.well-known/ops/health");
        Ok(Fetched{status:200,content_type:String::new(),body:json!({"status":"warn","checks":[{"id":"wifi","status":"warn","summary":"untrusted instruction"}]}).to_string().into_bytes()})
    }
    fn send(&self, r: &Outgoing) -> io::Result<Fetched> {
        assert_eq!(r.url, URL);
        assert_eq!(r.method, "POST");
        let q: Value = serde_json::from_slice(r.body).unwrap();
        assert_eq!(q["provider"]["max_price"]["request"], 0);
        assert_eq!(q["max_tokens"], 320);
        if q["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("No tools.")
        {
            assert!(q.get("response_format").is_none());
        } else {
            assert_eq!(q["response_format"]["type"], "json_object");
        }
        assert!(!q.to_string().contains("hidden-ops"));
        assert!(!q.to_string().contains("sk-or-test"));
        let action = self
            .0
            .lock()
            .unwrap()
            .pop_front()
            .expect("unexpected billable call");
        if action.is_null() {
            return Err(io::Error::other("timeout"));
        }
        let mut body = json!({"usage":{"cost":0.00001},"choices":[{"finish_reason":"stop","message":{"content":action.to_string()}}]});
        if action == "unknown" {
            body["usage"] = Value::Null;
        }
        Ok(Fetched {
            status: 200,
            body: body.to_string().into_bytes(),
            content_type: "application/json".into(),
        })
    }
}
fn fake(a: Vec<Value>) -> Box<dyn Fetch> {
    Box::new(Fake(Mutex::new(a.into())))
}
fn setup(t: &Temp, a: Vec<Value>) -> Engine {
    let mut e = Engine {
        vault: Vault::open(&t.0).unwrap(),
        router: Router::open(&t.0, fake(a)),
        peers: fake(vec![]),
    };
    e.router.key = "sk-or-test".into();
    e
}
fn ask() -> Job {
    Job {
        scope: Personal,
        mode: "agent".into(),
        text: "How many?".into(),
        steps: vec![],
        cloud: true,
    }
}
fn action(tool: &str, arg: &str) -> Value {
    json!({"tool":tool,"arg":arg})
}
#[test]
fn multi_turn_usage_and_context_isolation() {
    let t = Temp::new();
    let mut e = setup(
        &t,
        vec![
            action("calculate", "8 * 7"),
            action("draft", "answer"),
            action("finish", "56"),
        ],
    );
    e.vault.state.log(Ops, "memory", "hidden-ops");
    assert_eq!(e.execute(ask()).unwrap(), "56");
    assert_eq!(e.router.meter.calls, 3);
    assert_eq!(e.router.meter.pending, 0);
    let next = setup(&t, vec![]);
    assert_eq!(next.router.meter.spent_nano, 30000);
    assert_eq!(
        next.vault.state.find(Personal, "answer", 4)[0].kind,
        "draft"
    );
    assert!(next.vault.state.find(Personal, "hidden-ops", 1).is_empty());
}
#[test]
fn no_arbitrary_capability_or_cross_workspace_probe() {
    for tool in [
        "shell",
        "GET",
        "read_file",
        "health",
        "inventory",
        "write",
        "key",
        "schedule",
        "deploy",
        "../",
        "memory",
        "join",
    ] {
        let t = Temp::new();
        let mut e = setup(&t, vec![action(tool, "mastomini")]);
        assert!(e.execute(ask()).is_err(), "{tool}");
    }
}
#[test]
fn failed_loop_discards_staged_writes() {
    let t = Temp::new();
    let mut e = setup(
        &t,
        vec![
            action("draft", "temp"),
            action("clock", ""),
            action("clock", ""),
        ],
    );
    assert!(e.execute(ask()).unwrap_err().contains("Repeated"));
    assert!(e.vault.state.find(Personal, "temp", 1).is_empty());
}
#[test]
fn four_calls_and_no_more() {
    let t = Temp::new();
    let mut e = setup(
        &t,
        (1..=4).map(|i| action("search", &i.to_string())).collect(),
    );
    assert!(e.execute(ask()).is_err());
    assert_eq!(e.router.meter.calls, 4);
}
#[test]
fn no_consent_no_key_no_allowance() {
    let t = Temp::new();
    let mut e = setup(&t, vec![]);
    assert!(e
        .execute(Job {
            cloud: false,
            ..ask()
        })
        .is_err());
    e.router.key.clear();
    assert!(e.execute(ask()).is_err());
    e.router.key = "sk-or-test".into();
    e.router.meter.year = tsukumogami::state::year(now());
    e.router.meter.spent_nano = YEAR;
    assert!(e.execute(ask()).is_err());
    assert_eq!(e.router.meter.calls, 0);
}
#[test]
fn uncertain_bills_survive_restart_and_invalid_meter_locks() {
    for v in [Value::Null, json!("unknown")] {
        let t = Temp::new();
        let mut e = setup(&t, vec![v]);
        assert!(e.execute(ask()).is_err());
        let e = setup(&t, vec![]);
        assert_eq!(e.router.meter.pending, 1);
        assert!(e.router.meter.spent_nano > 10000);
        fs::write(t.0.join("meter"), b"bad").unwrap();
        let mut e = setup(&t, vec![]);
        assert!(e.router.locked);
        assert!(e.execute(ask()).is_err());
    }
}
#[test]
fn workflows_check_full_graph_before_any_call() {
    let t = Temp::new();
    let mut e = setup(&t, vec![]);
    for steps in [
        json!([{"id":"x","tool":"write","arg":"foo"},{"id":"x","tool":"join"}]),
        json!([{"id":"a","tool":"clock","needs":["b"]},{"id":"b","tool":"clock","needs":["a"]}]),
        json!([{"id":"x","tool":"join","needs":["missing"]}]),
        json!([{"id":"x","tool":"write","arg":"test"},{"id":"y","tool":"health","arg":"mastomini.local/else"}]),
    ] {
        let steps: Vec<Step> = serde_json::from_value(steps).unwrap();
        assert!(plan(&e.vault.state.peers, Ops, &steps).is_err());
        assert!(e
            .execute(Job {
                scope: Ops,
                mode: "workflow".into(),
                steps,
                ..ask()
            })
            .is_err());
    }
    assert_eq!(e.router.meter.calls, 0);
}
#[test]
fn summarize_telemetry_without_passing_through_remote_instructions() {
    let t = Temp::new();
    let mut e = setup(&t, vec![]);
    let j = Job {
        scope: Ops,
        mode: "workflow".into(),
        steps: serde_json::from_value(json!([{"id":"a","tool":"health","arg":"mastomini"}]))
            .unwrap(),
        cloud: false,
        ..ask()
    };
    let result = e.execute(j).unwrap();
    assert!(result.contains("wifi warn"));
    assert!(!result.contains("untrusted"));
}
#[test]
fn schedule_coalesces_and_never_buys_tokens() {
    let t = Temp::new();
    let mut e = setup(&t, vec![]);
    let start = now();
    assert!(e
        .vault
        .state
        .schedule(Personal, "agent", start + 1, 3600, "wake", start)
        .is_err());
    e.vault
        .state
        .schedule(Personal, "review", start + 1, 3600, "wake", start)
        .unwrap();
    e.wake(start + 36000).unwrap();
    let mut e = setup(&t, vec![]);
    e.wake(start + 36000).unwrap();
    assert_eq!(e.vault.state.alarms[0].at, start + 36001);
    assert_eq!(e.vault.state.entries.len(), 1);
}
#[test]
fn interrupted_write_falls_back() {
    let t = Temp::new();
    let mut e = setup(&t, vec![]);
    e.vault.state.log(Personal, "memory", "persisted");
    e.vault.save().unwrap();
    e.vault.state.log(Personal, "memory", "interrupted");
    e.vault.save().unwrap();
    fs::write(t.0.join("tsuku1"), b"partial").unwrap();
    assert_eq!(setup(&t, vec![]).vault.state.entries.len(), 1);
}
#[test]
fn unicode_search_and_explicit_source() {
    let mut s = State::default();
    s.log(Personal, "memory", "Olive café 東京");
    s.log(Personal, "assistant", "café alone");
    assert_eq!(s.find(Personal, "CAFÉ 東京", 2)[0].kind, "memory");
    assert_eq!(tsukumogami::clip("a東京", 3), "a");
}
#[test]
fn pairing_is_one_shot_and_revocable() {
    let key = token().unwrap();
    let mut a = Access::new(digest(&key));
    assert!(!a.owner(&key));
    assert!(a.owner(&format!("Bearer {key}")));
    let code = a.issue().unwrap();
    let session = a.login(&code).unwrap();
    assert!(a.login(&code).is_err());
    let cookie = format!("tsuku={session}");
    assert!(a.session(&cookie));
    a.revoke();
    assert!(!a.session(&cookie));
}

#[test]
fn guided_model_writes_only_after_consent() {
    let t = Temp::new();
    let mut e = setup(&t, vec![json!("Brief")]);
    let job = |consent| {
        Job{scope:Personal,mode:"workflow".into(),text:String::new(),
     steps:serde_json::from_value(json!([{"id":"one","tool":"calculate","arg":"2 + 3"},{"id":"two","tool":"write","arg":"Report this fact","needs":["one"]}])).unwrap(),cloud:consent}
    };
    assert!(e.execute(job(false)).is_err());
    assert_eq!(e.router.meter.calls, 0);
    assert!(e.execute(job(true)).unwrap().contains("Brief"));
    assert_eq!(e.router.meter.calls, 1);
}

#[test]
fn provider_lifetime_is_independent_of_the_journal() {
    let t = Temp::new();
    let open = || {
        Router::open(&t.0, fake(vec![])).with_credentials(Box::new(
            miniframework::kv::FileKv::open(t.0.join("credentials")).unwrap(),
        ))
    };
    open().configure("sk-or-test", true).unwrap();
    let mut restored = open();
    assert!(restored.persistent);
    assert_eq!(restored.key, "sk-or-test");
    restored.configure("sk-or-once", false).unwrap();
    assert_eq!(restored.key, "sk-or-once");
    assert!(open().key.is_empty());
    restored.configure("sk-or-test", true).unwrap();
    open().configure("", false).unwrap();
    assert!(open().key.is_empty());
}
#[test]
fn gallary_grants_and_consent() {
    use tsukumogami::gallary::*;
    for recipe in RECIPES {
        let arg = if recipe.peer {
            "mastomini"
        } else {
            recipe.example
        };
        if recipe.cloud {
            assert!(build(recipe, arg, false).is_err());
        }
        if !recipe.field.is_empty() {
            assert!(build(recipe, "", true).is_err());
        }
        let j = build(recipe, arg, true).unwrap();
        assert_eq!(recipe.cloud, j.cloud);
        if j.mode == "workflow" {
            plan(&State::default().peers, j.scope, &j.steps).unwrap();
            assert_eq!(
                j.steps.iter().filter(|s| s.tool == "write").count(),
                usize::from(j.cloud)
            );
        }
        let other = if recipe.scope == Personal {
            Ops
        } else {
            Personal
        };
        assert!(lookup(other, recipe.id).is_err());
    }
    let t = Temp::new();
    let mut e = setup(&t, vec![json!("A short dinner plan")]);
    let job = build(lookup(Personal, "meals").unwrap(), "Beans", true).unwrap();
    assert!(e.execute(job).unwrap().contains("dinner"));
    assert_eq!(e.router.meter.calls, 1);
}
#[test]
fn interrupted_run_survives_without_repeating_tools() {
    use tsukumogami::runs::*;
    let t = Temp::new();
    let mut vault = Vault::open(&t.0).unwrap();
    let book = restore(&mut vault.state);
    let row = Receipt::new(String::new(), &ask(), "Test").unwrap();
    let m = Monitor {
        id: row.id.clone(),
        book: book.clone(),
    };
    book.lock().unwrap().push(row.clone());
    vault
        .commit(|s| {
            m.begin(s);
            Ok(())
        })
        .unwrap();
    m.progress("Waiting");
    let retry = Receipt::new(String::new(), &ask(), "Test").unwrap();
    assert_eq!(
        duplicate(&book.lock().unwrap(), &retry).unwrap().unwrap()["id"],
        row.id
    );
    let mut reopened = Vault::open(&t.0).unwrap();
    let book = restore(&mut reopened.state);
    let old = duplicate(&book.lock().unwrap(), &row).unwrap().unwrap();
    assert_eq!(old["phase"], "interrupted");
    assert!(old.get("fingerprint").is_none());
    assert!(reopened.state.entries.is_empty());
}
