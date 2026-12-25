use super::*;

fn fixture() -> Reader {
    let mut r = Reader::open(std::env::temp_dir().join(random())).unwrap();
    let dir = r.dir.join("card");
    fs::create_dir(&dir).unwrap();
    r.storage(dir, 62_534_975_488);
    r
}
#[test]
fn duplicate_chapter_reflow_sd_reboot_and_archive() {
    let mut r = fixture();
    let first = "Chapter one\n\nThe sky is bright. ".repeat(30);
    let text = format!("{first}Chapter two\n\n{}", "Green stars. ".repeat(80));
    let send = json!({"title":"Bright","offset":0,"finish":true,"text":text});
    assert_eq!(r.import(&send).unwrap()["id"], 3);
    let alt = json!({"title":"Other edition","offset":0,"finish":true,"text":text.to_lowercase().replace(' ',"  ")});
    assert_eq!(r.import(&alt).unwrap()["duplicate"], true);
    assert_eq!(r.shelf.books.len(), 3);
    assert!(r.file(3).starts_with(r.dir.join("card")));
    r.library(
        "chapters",
        &json!({"id":3,"chapters":[[0,"First"],[first.len(),"Second"]]}),
    )
    .unwrap();
    r.control("open", 3).unwrap();
    r.jump_chapter(1).unwrap();
    assert_eq!(r.section(), 1);
    assert_eq!(r.current()[0], "Chapter two");
    let mut style = r.style();
    style.0[2] = 2;
    style.0[8] = 1;
    style.0[9] = 1;
    r.save_style(style, false).unwrap();
    r.motion([10, 7400, 0]);
    assert_ne!(r.layout().rot, 0);
    assert_eq!(r.frame().len(), 153600);
    assert_eq!(r.current()[0], "Chapter two");
    assert!(r
        .library("chapters", &json!({"id":3,"chapters":[[text.len(),"End"]]}))
        .is_err());
    let mut reboot = Reader::open(r.dir.clone()).unwrap();
    assert!(reboot.book().is_none());
    reboot.storage(r.dir.join("card"), 62_534_975_488);
    assert_eq!(reboot.section(), 1);
    assert_eq!(reboot.current()[0], "Chapter two");
    assert_eq!(
        reboot
            .library("export", &json!({"offset":0,"id":3}))
            .unwrap()["data"],
        library::bytes_hex(text.as_bytes())
    );
    fs::remove_dir_all(r.dir).unwrap()
}
#[test]
fn settings_gestures_stats_and_validation() {
    let mut r = fixture();
    r.tap(65, 22);
    assert_eq!(r.settings, Some(0));
    r.tap(16, 55);
    assert_eq!(r.shelf.size, 3);
    r.tap(10, 12);
    r.tap(100, 68);
    r.since = Instant::now() - Duration::from_secs(17);
    r.gesture((199, 120), (43, 120), 240);
    assert_eq!(r.page, 1);
    assert_eq!(r.book().unwrap().stats.turns, 1);
    assert!(r.book().unwrap().stats.words > 0);
    assert!(r.shelf.days.values().sum::<u64>() >= 17);
    r.since = Instant::now() - Duration::from_secs(400);
    r.control("next", 0).unwrap();
    assert_eq!(r.book().unwrap().stats.turns, 1);
    r.gesture((34, 150), (34, 150), 600);
    assert_eq!(r.settings, Some(0));
    let mut bad = r.style();
    bad.0[2] = 999;
    assert!(r.save_style(bad, false).is_err());
    r.settings = None;
    let mut style = r.style();
    style.0[13] = 1;
    r.save_style(style, true).unwrap();
    for _ in 0..2 {
        r.gesture((95, 140), (94, 140), 60)
    }
    assert!(r.layout().full);
    assert_ne!(r.style(), r.shelf.style);
    r.pending = None;
    r.tap(120, 139);
    assert!(!r.layout().full);
    assert_eq!(r.frame().len(), 153600);
    assert!(r.desk(&json!({"key":"wrong","part":"state"})).is_err());
    fs::remove_dir_all(r.dir).unwrap()
}
#[test]
fn cover_rotation_needs_thirty_one_actual_covers() {
    let mut r = fixture();
    let epoch = 1797810551;
    let odd = if tide::day(epoch) % 2 == 1 {
        epoch
    } else {
        epoch + 86400
    };
    r.tide.sync(odd);
    for id in 3..=33 {
        let b = Book {
            id,
            cover: true,
            sd: true,
            ..Default::default()
        };
        fs::write(r.asset(id, "rgb"), vec![255; library::COVER]).unwrap();
        r.shelf.books.push(b);
        if id == 32 {
            r.tide.active = true;
            r.update_idle();
            assert!(r.cover_image.is_empty())
        }
    }
    r.tide.active = true;
    // Desktop uses the actual clock when synchronized. Exercise the date predicate directly.
    assert!(r.cover_day(tide::day(odd)));
    assert!(!r.cover_day(tide::day(odd) + 1));
    r.start_clock();
    assert!(!r.cover_day(tide::day(odd)));
    fs::remove_dir_all(r.dir).unwrap()
}

#[test]
fn presets_use_bundled_fonts_and_keep_position() {
    let mut r = fixture();
    r.control("open", 1).unwrap();
    r.control("next", 0).unwrap();
    let pos = r.book().unwrap().pos;
    let mut counts = vec![];
    for (i, p) in style::PERSONAS.iter().enumerate() {
        assert!(p.style.valid() && p.style.0[2] < 4);
        assert!(!style::PERSONAS[..i]
            .iter()
            .any(|other| other.style == p.style || other.name == p.name));
        r.settings = Some(0);
        r.tap(181, 21);
        assert_eq!(r.settings, Some(style::PRESETS));
        assert_eq!(r.frame().len(), 153600);
        r.tap(49 + i % 2 * 120, 72 + i / 2 * 60);
        assert_eq!(r.style(), p.style);
        r.tap(7, 23);
        assert_eq!(r.frame().len(), 153600);
        assert_eq!(r.book().unwrap().pos, pos);
        let reloaded = Reader::open(r.dir.clone()).unwrap();
        assert_eq!(reloaded.style(), p.style);
        assert_eq!(reloaded.book().unwrap().pos, pos);
        counts.push(reloaded.pages.len());
    }
    assert!(counts[0] < counts[1]);
    let original = r.style();
    r.save_style(original, true).unwrap();
    r.control("persona", 0).unwrap();
    assert_eq!(r.style(), original);
    assert!(r.control("persona", 8).is_err());
    fs::remove_dir_all(r.dir).unwrap()
}

#[test]
fn large_touch_targets_persist_and_match_the_shelf() {
    let mut r = fixture();
    for n in 3..=5 {
        r.import(&json!({"title":format!("Book {n}"),"offset":0,"finish":true,"text":format!("Test {n}")})).unwrap();
    }
    r.shelf.books[0].title = "Pride and Prejudice".into();
    r.shelf.books[0].meta.author = "Austen, Jane, 1775-1817".into();
    r.shelf.books[1].meta.author = "Austen, Jane, 1775-1817".into();
    r.shelf.books[1].pos = 1;
    fs::create_dir_all(".local").unwrap();
    fs::write(".local/shelf-small.rgb", r.frame()).unwrap();
    r.tap(83, 25);
    r.tap(119, 292);
    assert!(r.shelf.large_buttons);
    fs::write(".local/setup-large.rgb", r.frame()).unwrap();
    r.tap(204, 290);
    assert_eq!(r.settings, Some(1));
    r.tap(36, 26);
    fs::write(".local/shelf-large.rgb", r.frame()).unwrap();
    r.tap(202, 295);
    assert_eq!(r.first, 3);
    r.tap(100, 123);
    assert_eq!(r.shelf.active, Some(1));
    fs::write(".local/read-large.rgb", r.frame()).unwrap();
    r.tap(202, 158);
    let pos = r.book().unwrap().pos;
    r.gesture((73, 50), (76, 51), 70);
    assert!(r.book().is_none());
    r.control("persona", 0).unwrap();
    r.control("open", 1).unwrap();
    assert!(r.layout().full && r.layout().large);
    assert!(r.home_hint.is_some());
    r.gesture((119, 82), (128, 216), 390);
    assert!(r.book().is_none());
    let mut r = Reader::open(r.dir.clone()).unwrap();
    assert!(r.shelf.large_buttons);
    r.control("open", 1).unwrap();
    assert_eq!(r.book().unwrap().pos, pos);
    let mut st = r.style();
    st.0[8] = 2;
    r.save_style(st, true).unwrap();
    r.gesture((196, 154), (76, 155), 380);
    assert!(r.book().is_none());
    r.library("style", &json!({"style":r.shelf.style})).unwrap();
    assert!(r.shelf.large_buttons);
    r.control("buttons", 0).unwrap();
    assert_eq!(r.controls().rows, 4);
    fs::remove_dir_all(r.dir).unwrap()
}
