use super::*;
struct Session {
    desk: Desk,
    ctx: Context,
    frame: eframe::Frame,
    time: f64,
    size: Vec2,
}
impl Session {
    fn new() -> Self {
        let mut desk = Desk::new();
        desk.initialized = true;
        desk.restoring = false;
        desk.layout = LayoutState::default();
        desk.tiled = false;
        desk.era = Era::W95;
        desk.work = Rect::from_min_size(Pos2::ZERO, vec2(1280., 761.));
        let mut s = Self {
            desk,
            ctx: Context::default(),
            frame: eframe::Frame::_new_kittest(),
            time: 0.,
            size: vec2(1280., 800.),
        };
        s.open("--settings");
        s.open("--notepad");
        s.tick(vec![]);
        s.tick(vec![]);
        s
    }
    fn open(&mut self, flag: &str) {
        self.desk.open(&self.ctx, flag, None);
    }
    fn frame(&mut self, mut raw: RawInput) -> FullOutput {
        self.time += 0.033;
        raw.time = Some(self.time);
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size));
        raw.focused = true;
        let output = self
            .ctx
            .run(raw, |ctx| self.desk.render(ctx, &mut self.frame));
        assert!(self.desk.windows.iter().all(|p| !p.surface.failed));
        output
    }
    fn tick(&mut self, events: Vec<Event>) -> FullOutput {
        self.frame(RawInput {
            events,
            ..Default::default()
        })
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.tick(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                modifiers,
                repeat: false,
            }]);
        }
    }
    fn click(&mut self, pt: Pos2) {
        self.tick(vec![Event::PointerMoved(pt)]);
        for pressed in [true, false] {
            self.tick(vec![Event::PointerButton {
                pos: pt,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
}
#[test]
fn notepad_text_survives_switching_and_vetoes_close() {
    let mut s = Session::new();
    let at = s.desk.windows[1].body().center();
    s.click(at);
    s.tick(vec![Event::Text("A note worth keeping".into())]);
    s.key(Key::Num6, Modifiers::CTRL);
    assert_eq!(s.desk.era, Era::Turbo);
    s.key(Key::F4, Modifiers::CTRL);
    assert_eq!(s.desk.windows.len(), 2, "an unsaved note must veto close");
    let mut raw = RawInput::default();
    raw.viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .events
        .push(ViewportEvent::Close);
    let out = s.frame(raw);
    assert!(
        out.viewport_output[&ViewportId::ROOT]
            .commands
            .iter()
            .any(|c| matches!(c, ViewportCommand::CancelClose))
    );
}
#[test]
fn moves_resizes_minimizes_restores_and_frees_the_closed_view() {
    let mut s = Session::new();
    let old = s.desk.windows[1].rect;
    let at = s.desk.windows[1].cap().center();
    s.desk.press(&s.ctx, at, false);
    s.desk.drag_to(at + vec2(39., 42.));
    s.tick(vec![]);
    let moved = s.desk.windows[1].rect;
    assert!(moved.min.distance(old.min + vec2(39., 42.)) < 1.);
    s.desk.press(&s.ctx, moved.max - vec2(3., 3.), false);
    s.desk.drag_to(moved.max - vec2(93., 63.));
    s.tick(vec![]);
    assert!(s.desk.windows[1].rect.width() < old.width());
    let b = chrome::controls(s.desk.windows[1].cap());
    s.click(b[1].center());
    assert_eq!(s.desk.windows[1].rect, s.desk.work);
    let b = chrome::controls(s.desk.windows[1].cap());
    s.click(b[0].center());
    assert!(s.desk.windows[1].place.minimized);
    s.click(s.desk.bar()[2].rect.center());
    assert!(!s.desk.windows[1].place.minimized);
    let before = s.ctx.tex_manager().read().allocated().len();
    s.key(Key::F4, Modifiers::CTRL);
    assert_eq!(s.desk.windows.len(), 1);
    assert!(s.ctx.tex_manager().read().allocated().len() < before);
}
#[test]
fn all_eras_clip_to_the_desktop_and_only_the_foreground_accepts_input() {
    let mut s = Session::new();
    s.open("--shell");
    for era in Era::ALL {
        s.desk.apply(&s.ctx, Action::Style(era));
        for size in [vec2(800., 520.), vec2(1280., 800.)] {
            s.size = size;
            let out = s.tick(vec![]);
            assert!(out.shapes.len() > 50);
            for w in &s.desk.windows {
                assert!(s.desk.work.expand(1.).contains_rect(w.rect));
                assert_eq!(super::era(&w.surface.ctx), Some(era));
            }
            if era == Era::W1 {
                for (i, a) in s.desk.windows.iter().enumerate() {
                    for b in &s.desk.windows[i + 1..] {
                        assert!(!a.rect.intersects(b.rect));
                    }
                }
            }
        }
    }
    let ids = s.desk.tasks.clone();
    for id in &ids {
        s.key(Key::Tab, Modifiers::CTRL);
        assert_eq!(s.desk.active.as_ref(), Some(id));
    }
    let at = s.desk.windows.last().unwrap().body().center();
    s.tick(vec![Event::PointerMoved(at), Event::Text("z".into())]);
    let foreground = s
        .desk
        .windows
        .iter()
        .filter(|p| {
            p.surface
                .ctx
                .input(|i| i.events.iter().any(|v| matches!(v, Event::Text(_))))
        })
        .count();
    assert_eq!(foreground, 1);
    assert_eq!(
        s.desk
            .windows
            .iter()
            .filter(|p| p.surface.was_pointer)
            .count(),
        1
    );
}
#[test]
fn menu_and_shortcuts_only_launch_registered_clients() {
    let mut s = Session::new();
    s.open("--unknown");
    s.open("--notepad");
    assert_eq!(s.desk.windows.len(), 2);
    s.key(Key::F10, Modifiers::NONE);
    s.key(Key::ArrowRight, Modifiers::NONE);
    for _ in 0..5 {
        s.key(Key::ArrowDown, Modifiers::NONE);
    }
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(s.desk.windows.last().unwrap().flag, "--shell");
    s.key(Key::F5, Modifiers::CTRL);
    assert!(s.desk.tiles());
    s.key(Key::F6, Modifiers::CTRL);
    assert!(!s.desk.tiles());
}
#[test]
fn saved_geometry_is_bounded_on_a_smaller_screen() {
    let p = Placement {
        id: "example".into(),
        pos: [1900., 2000.],
        size: [2500., 2500.],
        minimized: true,
        zoom: false,
    };
    let decoded: Placement = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    let work = Rect::from_min_size(Pos2::ZERO, vec2(900., 600.));
    assert_eq!(decoded.rect(work), work);
    assert!(decoded.minimized);
}

#[test]
fn restores_order_focus_tiling_and_minimized_state_without_starting_jobs() {
    let mut s = Session::new();
    s.open("--shell");
    let hidden = Manager::app_key("--notepad");
    let front = Manager::app_key("--settings");
    s.desk.apply(&s.ctx, Action::Minimize(hidden.clone()));
    s.desk.apply(&s.ctx, Action::Focus(front.clone()));
    s.desk.apply(&s.ctx, Action::Tile);
    let state = LayoutState {
        active: s.desk.active.clone(),
        tiled: s.desk.tiled,
        panes: s.desk.windows.iter().map(|w| w.place.clone()).collect(),
    };
    let file = tempfile::NamedTempFile::new().unwrap();
    serde_json::to_writer(file.as_file(), &state).unwrap();
    let mut second = Session::new();
    second.desk.layout = serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap();
    second.desk.restoring = true;
    second.desk.tiled = second.desk.layout.tiled;
    second.desk.windows.clear();
    second.desk.tasks.clear();
    for flag in ["--settings", "--shell", "--notepad", "--notepad", "--bogus"] {
        second.open(flag);
    }
    second.tick(vec![]);
    assert_eq!(second.desk.active, Some(front));
    assert!(second.desk.tiles());
    assert_eq!(second.desk.windows.len(), 3);
    assert!(
        second.desk.windows[second.desk.index(&hidden).unwrap()]
            .place
            .minimized
    );
    assert_eq!(
        second.desk.windows.iter().map(Pane::id).collect::<Vec<_>>(),
        state
            .panes
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>()
    );
}
#[test]
fn start_menu_never_passes_the_click_to_an_app_below() {
    let mut s = Session::new();
    s.key(Key::F2, Modifiers::CTRL);
    s.key(Key::F10, Modifiers::NONE);
    let target = s
        .desk
        .popup()
        .into_iter()
        .find(|item| matches!(&item.action,Action::Open(key) if key=="--settings"))
        .unwrap()
        .rect
        .center();
    s.click(target);
    assert!(s.desk.menu.is_none());
    assert_eq!(s.desk.active, Some(Manager::app_key("--settings")));
    assert!(s.desk.windows.iter().all(|w| !w.surface.was_pointer));
}
#[test]
fn scaled_child_can_focus_an_editor_and_blocks_accidental_data_loss() {
    let mut s = Session::new();
    s.size = vec2(800., 520.);
    s.key(Key::Num1, Modifiers::CTRL);
    let editor = s.desk.windows[1].body().center();
    s.click(editor);
    s.tick(vec![Event::Text("Keep me".into())]);
    s.key(Key::F4, Modifiers::CTRL);
    assert_eq!(s.desk.windows.len(), 2);
}
#[test]
fn internal_shortcut_and_taskbar_reuse_an_existing_instance() {
    let mut s = Session::new();
    s.key(Key::Num3, Modifiers::CTRL);
    s.key(Key::F1, Modifiers::CTRL);
    assert!(s.desk.windows[1].place.minimized);
    let icon = s.desk.bar()[1].rect.center();
    s.click(icon);
    assert!(!s.desk.windows[1].place.minimized);
    assert!(shortcut(&s.desk.windows[1].surface.ctx, "--settings"));
    s.tick(vec![]);
    assert_eq!(s.desk.windows.len(), 2);
    assert_eq!(s.desk.active, Some(Manager::app_key("--settings")));
}

#[test]
fn household_suite_all_styles_offline() {
    let mut apps = instruments::TOOLS
        .iter()
        .map(|(_, f)| *f)
        .collect::<Vec<_>>();
    apps.extend(["--party", "--bots", "--mail", "--town"]);
    for flag in apps {
        let mut s = Session::new();
        let entries = Settings::default()
            .profiles
            .into_iter()
            .map(|profile| Entry {
                profile,
                state: State::Online("Test".into()),
            })
            .collect::<Vec<_>>();
        s.desk.bus.publish(&entries, false);
        s.open(flag);
        assert_eq!(s.desk.windows.last().unwrap().flag, flag);
        for era in Era::ALL {
            s.desk.apply(&s.ctx, Action::Style(era));
            for size in [vec2(800., 520.), vec2(1280., 800.)] {
                s.size = size;
                let out = s.tick(vec![]);
                assert!(out.shapes.len() > 50, "{flag} {era:?}");
                let w = s.desk.windows.iter().find(|w| w.flag == flag).unwrap();
                assert_eq!(super::era(&w.surface.ctx), Some(era));
                assert!(
                    s.desk.work.expand(1.).contains_rect(w.rect),
                    "{flag} {era:?}"
                );
            }
        }
    }
}
#[test]
fn two_clients_on_one_board_have_independent_windows() {
    let p = Settings::default().profiles;
    let sre = p.iter().find(|p| p.kind == Kind::Sre).unwrap();
    let bots = p.iter().find(|p| p.kind == Kind::Bots).unwrap();
    assert_eq!(bots.origin, sre.origin);
    assert_ne!(bots.key(), sre.key());
}

#[test]
fn board_published_app_launches_under_its_own_name() {
    let mut session = Session::new();
    let mut profile = Settings::default().profiles.pop().unwrap();
    profile.kind = Kind::Published;
    profile.origin = "https://garden.local".into();
    profile.published = "Garden calendar".into();
    session.desk.apply(&session.ctx, Action::Profile(profile));
    session.tick(vec![]);
    let window = session.desk.windows.last().unwrap();
    assert_eq!(window.title, "Garden calendar");
    assert_eq!(window.flag, "--served");
}
