use super::*;
use crate::style_tests::{frame, sample};

#[test]
fn layouts_fit_and_popups_capture_input() {
    let (mut app, _) = sample();
    let mut v = app.view.as_deref().unwrap().clone();
    let row = v.rows[0].clone();
    v.breadcrumbs.push("Projects".repeat(20));
    for era in [Era::Cow, Era::Turbo, Era::Commander] {
        app.era = era;
        for (w, h) in [(80, 25), (80, 50), (132, 43), (97, 33), (240, 100)] {
            for n in [0, PAGE] {
                v.total = n;
                v.rows = (0..n)
                    .map(|i| {
                        let mut r = row.clone();
                        r.name = format!("{i}-{}", "Åβγ".repeat(40));
                        r
                    })
                    .collect();
                app.selected = v.rows.last().map(|r| r.name.clone()).unwrap_or_default();
                let mut g = Surface::new(w, h);
                let step = app.draw_screen(&mut g, &v);
                assert!(step > 0 && step < h);
                if n > 0 {
                    assert!(
                        g.hits
                            .iter()
                            .any(|(_, a)| *a == Intent::Select(false, n - 1))
                    );
                }
                for (_, key) in app.keys(&v) {
                    assert!((0..w).any(|x| g.at(x, h - 1) == Some(&key)));
                }
                for m in 0..MENUS.len() {
                    app.dos.menu = Some((m, 0));
                    app.draw_popup(&mut g, &v);
                    assert!(g.at(0, h - 1).is_none());
                }
                app.dos.close_menu();
                app.dialog = Some(Dialog::Preview("Contents".into(), "long line ".repeat(800)));
                app.dos.scroll = usize::MAX;
                app.draw_popup(&mut g, &v);
                assert!(app.dos.scroll < 800);
                app.dialog = Some(Dialog::Prompt(
                    Command::new("mkdir"),
                    "New folder".into(),
                    String::new(),
                ));
                assert!(app.draw_popup(&mut g, &v).is_some());
                assert!(
                    g.hits
                        .iter()
                        .all(|(_, a)| matches!(a, Intent::Submit | Intent::Close))
                );
                app.dialog = None;
                app.dos.close_menu();
            }
        }
    }
}

#[test]
fn keyboard_grid_switch_tab_and_editing_use_one_session() {
    let (mut app, tasks) = sample();
    let ctx = Context::default();
    app.choose(&ctx, Era::Commander);
    app.dos.mode = Mode::Standard;
    let press = |app: &mut Desktop, key| {
        for pressed in [true, false] {
            frame(
                &ctx,
                app,
                vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    };
    for key in [Key::F10, Key::ArrowLeft, Key::ArrowDown, Key::Enter] {
        press(&mut app, key);
    }
    assert_eq!(app.dos.mode, Mode::Tall);
    press(&mut app, Key::F5);
    assert!(matches!(app.dialog, Some(Dialog::Error(_))));
    press(&mut app, Key::Escape);
    assert!(tasks.try_recv().is_err());
    press(&mut app, Key::Tab);
    assert!(matches!(
        tasks.try_recv(),
        Ok(Task::Visit { transfer: None, .. })
    ));
    app.busy = false;
    press(&mut app, Key::F7);
    frame(&ctx, &mut app, vec![Event::Text("Archive".into())]);
    press(&mut app, Key::Enter);
    assert!(matches!(tasks.try_recv(), Ok(Task::Action(e)) if e.op=="mkdir" && e.value=="Archive"));
}
