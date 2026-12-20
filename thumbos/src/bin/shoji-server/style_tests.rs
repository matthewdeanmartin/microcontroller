use super::*;
use std::sync::mpsc;
use thumbos::{app::Session, storage::Drive};

pub(super) fn frame(ctx: &Context, app: &mut Desktop, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(870., 585.))),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| app.render(ctx))
}
fn text_center(frame: &FullOutput, label: &str) -> Pos2 {
    frame
        .shapes
        .iter()
        .find_map(|s| {
            if let Shape::Text(t) = &s.shape
                && t.galley.text() == label
            {
                let pos = t.pos + t.galley.size() / 2.;
                assert!(s.clip_rect.contains(pos), "Clipped {label}");
                return Some(pos);
            }
            None
        })
        .unwrap_or_else(|| panic!("Missing {label}"))
}
fn click(ctx: &Context, app: &mut Desktop, label: &str) {
    let pos = text_center(&frame(ctx, app, vec![]), label);
    for pressed in [true, false] {
        frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}
pub(super) fn sample() -> (Desktop, Receiver<Task>) {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = Session::new(Drive::create(tmp.path()).unwrap());
    let Reply::View(v) = session.handle(Command::new("mkdir").with("Documents")) else {
        panic!()
    };
    let (tx, tasks) = mpsc::channel();
    let (_, rx) = mpsc::channel();
    let app = Desktop {
        player: Default::default(),
        copying: None,
        login: None,
        dos: Default::default(),
        era: Era::W95,
        tx,
        rx,
        port: 3110,
        view: Some(Arc::from(v)),
        selected: String::new(),
        search: "draft".into(),
        status: "Ready".into(),
        dialog: None,
        busy: false,
        next_scan: Instant::now(),
        minimized: false,
        wide: false,
    };
    (app, tasks)
}
#[test]
fn only_sd_media_titles_are_routed_to_playback() {
    let (mut app, _) = sample();
    let v = Arc::make_mut(app.view.as_mut().unwrap());
    v.disk.sd = true;
    v.breadcrumbs = vec!["SD card".into(), "Media".into()];
    v.rows[0].name = "clip.MP4".into();
    assert!(!player::playable(v, "clip.MP4"));
    v.rows[0].folder = false;
    assert!(player::playable(v, "clip.MP4"));
    assert!(!player::playable(v, "missing.mp4"));
    v.trash = true;
    assert!(!player::playable(v, "clip.MP4"));
    v.trash = false;
    v.disk.sd = false;
    assert!(!player::playable(v, "clip.MP4"));
    v.disk.sd = true;
    v.breadcrumbs.push("Another folder".into());
    assert!(!player::playable(v, "clip.MP4"));
}
#[test]
fn household_window_keeps_credentials_and_actions_separate() {
    let (mut app, tasks) = sample();
    let ctx = Context::default();
    let documents = app.view.take();
    app.login = Some(Login {
        user: "alice".into(),
        password: "test-only".into(),
        ..Default::default()
    });
    app.era.apply(&ctx);
    let output = frame(&ctx, &mut app, vec![]);
    text_center(&output, "Open manager");
    click(&ctx, &mut app, "Sign in");
    assert!(matches!(tasks.try_recv(),Ok(Task::Login(u,p)) if u=="alice" && p=="test-only"));
    assert!(app.login.as_ref().unwrap().password.is_empty());
    app.view = documents;
    app.busy = false;
    let view = Arc::make_mut(app.view.as_mut().unwrap());
    view.title = "Documents".into();
    view.breadcrumbs = vec!["alice".into()];
    view.rows[0].folder = false;
    view.actions = vec![Action {
        group: "Drive".into(),
        op: "logout".into(),
        label: "Sign out".into(),
        input: String::new(),
        enabled: true,
    }];
    for era in Era::ALL {
        app.choose(&ctx, era);
        let output = frame(&ctx, &mut app, vec![]);
        if !era.dos() {
            text_center(&output, "Files ↗");
        }
        if era == Era::W95 {
            text_center(&output, "Sign out");
            text_center(&output, "ACCOUNT QUOTA");
        }
        assert!(tasks.try_recv().is_err());
    }
}
#[test]
fn live_switch_preserves_file_selection_and_session_at_minimum_width() {
    let (mut app, tasks) = sample();
    let ctx = Context::default();
    app.era.apply(&ctx);
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, "1");
    assert_eq!(app.era, Era::W1);
    click(&ctx, &mut app, "[DOCUMENTS]");
    for (key, era) in [
        (Key::Num2, Era::W2),
        (Key::Num3, Era::W311),
        (Key::Num4, Era::W95),
        (Key::Num5, Era::Cow),
        (Key::Num6, Era::Turbo),
        (Key::Num7, Era::Commander),
        (Key::Num1, Era::W1),
    ] {
        let key_event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::CTRL,
        };
        frame(&ctx, &mut app, vec![key_event(true)]);
        let output = frame(&ctx, &mut app, vec![key_event(false)]);
        assert_eq!(app.era, era);
        assert_eq!(app.search, "draft");
        assert_eq!(app.selected, "Documents");
        if !era.dos() {
            text_center(&output, "Find");
        }
        if let Ok(Task::Action(e)) = tasks.try_recv() {
            panic!("unexpected {e:?}")
        }
    }
    click(&ctx, &mut app, "File");
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, "Open");
    assert!(matches!(tasks.try_recv(),Ok(Task::Action(e)) if e.op=="open" && e.name=="Documents"));
}
