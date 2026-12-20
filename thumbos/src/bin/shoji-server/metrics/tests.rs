use super::*;

fn sample() -> (Monitor, Receiver<Request>, Sender<Answer>) {
    let (tx, requests) = mpsc::channel();
    let (answers, rx) = mpsc::channel();
    let series = (0..64)
        .map(|i| Metric {
            id: i,
            key: format!("counter {i}"),
            measurement: "board".into(),
            field: "rssi".into(),
            tags: if i < 40 {
                "host=first".into()
            } else {
                "host=second".into()
            },
            last_t: now(),
            last_v: -75.,
        })
        .collect();
    let want = Selection {
        key: "counter 39".into(),
        range: 0,
    };
    let history = History {
        from: 0,
        to: 1000,
        step: 0,
        samples: (0..100)
            .map(|i| {
                let v = (i % 3) as f64;
                Bucket {
                    t: i * 10,
                    min: v,
                    max: v,
                    avg: v,
                    n: 1,
                }
            })
            .collect(),
    };
    let page = Some(Snapshot {
        catalog: Arc::new(Catalog { series }),
        selected: want.clone(),
        history,
        received: now(),
        elapsed: Duration::ZERO,
    });
    (
        Monitor {
            origin: "https://test.local".into(),
            page,
            tx,
            rx,
            want,
            err: None,
            busy: false,
            paused: false,
            era: Era::W311,
            dos: Default::default(),
            next: Instant::now() + PERIOD,
        },
        requests,
        answers,
    )
}

#[test]
fn raw_and_rolled_up_history_preserve_extrema_and_time() {
    let trace: Trace =
        serde_json::from_str(r#"{"key":"a","from":1,"to":3,"points":[{"t":1,"v":-72}]}"#).unwrap();
    assert_eq!(trace.readings()[0].avg, -72.);
    let trace:Trace=serde_json::from_str(r#"{"key":"a","from":0,"to":10,"step":5,"buckets":[{"t":0,"avg":15,"min":-5,"max":33,"n":12}]}"#).unwrap();
    let h = History {
        from: 0,
        to: 10,
        samples: trace.readings(),
        step: trace.step,
    };
    assert_eq!(h.bounds(), (-5., 33.));
    assert_eq!(h.fraction(5), 0.5);
    assert_eq!(h.samples[0].n, 12);
    assert_eq!(clock(86_401_000), "00:00:01");
    assert!(stale(now() - 91_000));
    assert!(!stale(now()));
}

#[test]
fn all_layouts_handle_dense_and_empty_lists() {
    let (mut app, requests, _) = sample();
    let ctx = Context::default();
    for era in Era::ALL {
        app.style(&ctx, era);
        for mode in dos::grid::Mode::ALL {
            app.dos.set_grid(mode);
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(870., 585.))),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| app.render(ctx));
            assert!(!out.shapes.is_empty());
        }
    }
    app.page = None;
    app.err = Some("Offline".into());
    let _ = ctx.run(Default::default(), |ctx| app.render(ctx));
    assert!(requests.try_recv().is_err());
}
#[test]
fn pause_minimize_and_fast_navigation() {
    let (mut app, requests, answers) = sample();
    let ctx = Context::default();
    app.next = Instant::now();
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .minimized = Some(true);
    let _ = ctx.run(input, |ctx| app.render(ctx));
    assert!(requests.try_recv().is_err());
    app.pause();
    let _ = ctx.run(Default::default(), |ctx| app.render(ctx));
    assert!(requests.try_recv().is_err());
    app.pause();
    let first = requests.try_recv().unwrap();
    app.source("second");
    app.range(3);
    assert!(requests.try_recv().is_err());
    answers
        .send(Answer {
            requested: first.want,
            result: Err("old request".into()),
        })
        .unwrap();
    app.receive();
    let latest = requests.try_recv().unwrap();
    assert_eq!(latest.want.range, 3);
    assert_eq!(latest.want.key, "counter 40");
    assert!(app.history().is_none());
    answers
        .send(Answer {
            requested: latest.want,
            result: Err("network down".into()),
        })
        .unwrap();
    app.receive();
    assert_eq!(app.state(), "OFFLINE");
    assert_eq!(app.list().len(), 64);
}

#[test]
#[ignore = "read-only HTTPS against the household collector"]
fn live_metrics() -> Result<()> {
    let base = "https://housemetrics.local";
    let client = remote::http_client(base, "SHOJI_HM_IP", CA)?;
    let ctx = Context::default();
    let (mut app, _rx, _tx) = sample();
    for (i, range) in [1, 1, 1, 1, 4].into_iter().enumerate() {
        let start = Instant::now();
        let snapshot = fetch(
            &client,
            base,
            Request {
                want: Selection {
                    key: String::new(),
                    range,
                },
                cached: None,
            },
        )?;
        assert!(!snapshot.history.samples.is_empty());
        let network = snapshot.elapsed;
        let n = snapshot.history.samples.len();
        let step = snapshot.history.step;
        app.want = snapshot.selected.clone();
        app.page = Some(snapshot);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 720.))),
            ..Default::default()
        };
        let frame = ctx.run(input, |ctx| app.graphical(ctx));
        assert!(!frame.shapes.is_empty());
        let _ = ctx.tessellate(frame.shapes, frame.pixels_per_point);
        println!(
            "#{i}  {n} values  step {step} ms  network+decode {network:?}  through layout {:?}",
            start.elapsed()
        );
    }
    Ok(())
}
