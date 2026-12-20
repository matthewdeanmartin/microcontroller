use homemail::{accounts::Accounts, Web};
use miniframework::{Reply, Request, Service};
use std::sync::Arc;

#[test]
fn four_characters_can_be_all_the_same_kind() {
    use homemail::accounts::password_long_enough;
    for password in ["    ", "1111", "aaaa", "!!!!", "🐱🐱🐱🐱"] {
        assert!(password_long_enough(password));
    }
    assert!(!password_long_enough("🐱🐱🐱"));
}

#[test]
fn only_the_first_valid_same_origin_form_can_set_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::open(dir.path()).unwrap());
    let existing = accounts.add_generated("alice@home.local").unwrap();
    let web = Web::new(Some(accounts.clone()));
    let submit = |origin: &str, body: &[u8]| {
        let headers = vec![
            ("Host".into(), "homemail.local".into()),
            ("Origin".into(), origin.into()),
            (
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ),
        ];
        let req = Request::new("POST", "/setup", &headers, body, true);
        let (mut buf, mut spare) = (vec![], vec![]);
        let mut reply = Reply::new(&mut buf, &mut spare, 4096);
        web.handle(&req, &mut reply);
        reply.status()
    };
    let data = b"address=owner&password=+%2B%C3%A9%21&confirm=+%2B%C3%A9%21";
    let origin = "https://homemail.local";
    assert_eq!(submit("https://other.test", data), 403);
    assert_eq!(submit(origin, b"address=x"), 400);
    assert_eq!(
        submit(
            origin,
            b"address=owner&password=%C3%A9%C3%A9%C3%A9&confirm=%C3%A9%C3%A9%C3%A9"
        ),
        400
    );
    assert_eq!(
        submit(
            origin,
            b"address=matt%40example.org&password=password&confirm=password"
        ),
        400
    );
    assert_eq!(
        submit(
            origin,
            b"address=alice%40home.local&password=password&confirm=password"
        ),
        409
    );
    std::fs::write(dir.path().join("owner.tmp"), b"incomplete").unwrap();
    assert_eq!(submit(origin, data), 201);
    assert_eq!(submit(origin, data), 409);
    let reopened = Accounts::open(dir.path()).unwrap();
    assert!(reopened.has_owner().unwrap());
    assert!(reopened.exists("owner@home.local"));
    assert!(reopened.verify("owner", " +é!".as_bytes()));
    assert!(reopened.verify("owner@home.local", " +é!".as_bytes()));
    assert!(reopened.verify("alice@home.local", existing.as_bytes()));
}

#[test]
fn short_names_keep_the_original_mailbox_and_verifier() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().unwrap();
    let accounts = Accounts::open(dir.path()).unwrap();
    let password = accounts.add_generated("matt").unwrap();
    let path = |name: &str| {
        dir.path()
            .join(format!("{:x}", Sha256::digest(name.as_bytes())))
    };
    std::fs::rename(path("matt@home.local"), path("matt@home.test")).unwrap();
    for name in ["Matt", "matt@home.local", "matt@home.test"] {
        assert!(accounts.verify(name, password.as_bytes()));
        assert_eq!(accounts.resolve(name).as_deref(), Some("matt@home.test"));
    }
    assert!(accounts.add_generated("matt@home.local").is_err());
    assert!(!accounts.verify("matt", b"wrong even after a successful login"));
    let replacement = accounts.add_generated("other").unwrap();
    std::fs::copy(path("other@home.local"), path("matt@home.test")).unwrap();
    assert!(!accounts.verify("matt", password.as_bytes()));
    assert!(accounts.verify("matt", replacement.as_bytes()));
    assert!(!accounts.exists("matt@example.org"));
}
