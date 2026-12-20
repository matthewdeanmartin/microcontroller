//! egui viewports rendered into one parent painter. Each child owns a separate
//! widget tree and font atlas. Only the foreground client receives keystrokes.
use super::*;
use egui::{emath::TSTransform, epaint::Primitive};
pub(super) struct Surface {
    pub(super) ctx: Context,
    app: Box<dyn eframe::App>,
    _bridge: Option<windows::Bridge>,
    textures: HashMap<TextureId, TextureId>,
    min: Vec2,
    pub(super) failed: bool,
    pub(super) was_pointer: bool,
    was_focus: bool,
}
#[derive(Default)]
pub(super) struct Signals {
    pub close: bool,
    pub veto: bool,
    pub minimize: bool,
    pub zoom: bool,
}
pub(super) struct Route {
    pub body: Rect,
    pub pointer: bool,
    pub focus: bool,
    pub close: bool,
    pub hidden: bool,
}
impl Route {
    fn transform(&self, min: Vec2) -> TSTransform {
        let s = (self.body.size() / min).min_elem().clamp(0.01, 1.);
        TSTransform::new(self.body.min.to_vec2(), s)
    }
    fn input(
        &self,
        raw: &RawInput,
        transform: TSTransform,
        ppp: f32,
        last_pointer: bool,
        last_focus: bool,
    ) -> RawInput {
        let mut input = raw.clone();
        let focus = self.focus && raw.focused;
        input.focused = focus;
        input.screen_rect = Some(transform.inverse() * self.body);
        input.safe_area_insets = None;
        if !focus {
            input.modifiers = Modifiers::NONE;
        }
        let vp = input.viewports.get_mut(&input.viewport_id).unwrap();
        vp.focused = Some(focus);
        vp.minimized = Some(self.hidden);
        vp.native_pixels_per_point = Some(ppp * transform.scaling);
        vp.outer_rect = input.screen_rect;
        vp.inner_rect = input.screen_rect;
        vp.events.clear();
        if self.close {
            vp.events.push(ViewportEvent::Close);
        }
        if !self.pointer {
            input.hovered_files.clear();
            input.dropped_files.clear();
        }
        input.events.retain_mut(|event| match event {
            Event::PointerMoved(at)
            | Event::PointerButton { pos: at, .. }
            | Event::Touch { pos: at, .. } => {
                *at = transform.inverse() * *at;
                self.pointer
            }
            Event::MouseWheel { .. }
            | Event::MouseMoved(_)
            | Event::PointerGone
            | Event::Zoom(_)
            | Event::Rotate(_) => self.pointer,
            Event::WindowFocused(_) => false,
            _ => focus,
        });
        if last_pointer && !self.pointer {
            input.events.push(Event::PointerGone);
        }
        if last_focus != focus {
            input.events.insert(0, Event::WindowFocused(focus));
        }
        input
    }
}
impl Surface {
    pub(super) fn new(host: &Context, link: Link, flag: &str, min: Vec2) -> Self {
        let ctx = Context::default();
        ctx.set_theme(egui::Theme::Light);
        let wake = host.clone();
        ctx.set_request_repaint_callback(move |info| wake.request_repaint_after(info.delay));
        ctx.options_mut(|opts| opts.zoom_with_keyboard = false);
        ctx.data_mut(|d| d.insert_temp(Id::new("fusuma"), link.clone()));
        let mut bridge = None;
        let app: Box<dyn eframe::App> = match flag {
            MANAGER => {
                let mut manager = Manager::new(&ctx);
                if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
                    let start = Instant::now();
                    while manager.rx.is_some() && start.elapsed() < Duration::from_secs(6) {
                        manager.receive();
                        std::thread::sleep(Duration::from_millis(15));
                    }
                    link.bus.publish(&manager.entries, manager.rx.is_some());
                }
                Box::new(manager)
            }
            "--chonkster" => {
                let port = std::env::var("BOARD_PORT")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(3111);
                bridge = windows::start_bridge(port);
                Box::new(crate::Desktop::new(&ctx, false, port))
            }
            "--storage" => Box::new(crate::Desktop::new(&ctx, true, 0)),
            "--metrics" => metrics::create(&ctx),
            "--town" | "--bots" | "--mail" | "--party" | "--served" => {
                suite::create(&ctx, flag, origin(&ctx).unwrap())
            }
            "--sre" => sre::create(&ctx, origin(&ctx).expect("verified SRE connection")),
            "--devices" => devices::create(),
            "--transfers" => transfers::create(),
            other => utilities::create(&ctx, other),
        };
        let mut s = Self {
            ctx,
            app,
            _bridge: bridge,
            textures: HashMap::new(),
            min,
            failed: false,
            was_pointer: false,
            was_focus: false,
        };
        s.style(link.era);
        s
    }
    pub(super) fn style(&mut self, era: Era) {
        if let Some(mut l) = link(&self.ctx) {
            l.era = era;
            self.ctx.data_mut(|d| d.insert_temp(Id::new("fusuma"), l));
        }
        era.apply(&self.ctx);
        if era.dos() {
            self.ctx.style_mut(|s| {
                for id in [
                    TextStyle::Body,
                    TextStyle::Button,
                    TextStyle::Small,
                    TextStyle::Monospace,
                ] {
                    s.text_styles.insert(id, FontId::monospace(14.));
                }
                s.spacing.button_padding = vec2(6., 3.);
                s.visuals.window_fill = SILVER;
                s.visuals.window_stroke = Stroke::new(1_f32, BLACK);
            });
        }
    }
    pub(super) fn release(&mut self, ctx: &Context) {
        let tm = ctx.tex_manager();
        let mut tm = tm.write();
        for (_, id) in self.textures.drain() {
            tm.free(id);
        }
    }
    pub(super) fn draw(
        &mut self,
        p: &Painter,
        raw: &RawInput,
        route: Route,
        frame: &mut eframe::Frame,
    ) -> Signals {
        let host = p.ctx();
        let tx = route.transform(self.min);
        let input = route.input(
            raw,
            tx,
            host.pixels_per_point(),
            self.was_pointer,
            self.was_focus,
        );
        self.was_pointer = route.pointer;
        self.was_focus = input.focused;
        let mut signals = Signals::default();
        if !self.failed {
            let output = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.ctx.run(input, |ctx| self.app.update(ctx, frame))
            }));
            if let Ok(out) = output {
                if let Some(v) = out.viewport_output.get(&ViewportId::ROOT) {
                    for cmd in &v.commands {
                        match cmd {
                            ViewportCommand::CancelClose => signals.veto = true,
                            ViewportCommand::Close => signals.close = true,
                            ViewportCommand::Minimized(true) => signals.minimize = true,
                            ViewportCommand::Maximized(_) => signals.zoom = true,
                            _ => {}
                        }
                    }
                }
                let mut platform = out.platform_output;
                host.output_mut(|o| {
                    if route.pointer {
                        o.cursor_icon = platform.cursor_icon;
                    }
                    if route.focus {
                        o.ime = platform.ime.map(|mut ime| {
                            ime.rect = tx * ime.rect;
                            ime.cursor_rect = tx * ime.cursor_rect;
                            ime
                        });
                    }
                    o.commands.append(&mut platform.commands);
                });
                let tm = host.tex_manager();
                {
                    let mut manager = tm.write();
                    for (local, delta) in out.textures_delta.set {
                        if let Some(&id) = self.textures.get(&local) {
                            manager.set(id, delta);
                        } else if delta.pos.is_none() {
                            let id =
                                manager.alloc("Fusuma client".into(), delta.image, delta.options);
                            self.textures.insert(local, id);
                        }
                    }
                }
                if !route.hidden {
                    for clipped in self.ctx.tessellate(out.shapes, out.pixels_per_point) {
                        if let Primitive::Mesh(mut mesh) = clipped.primitive
                            && let Some(&id) = self.textures.get(&mesh.texture_id)
                        {
                            mesh.texture_id = id;
                            mesh.transform(tx);
                            let clip = (tx * clipped.clip_rect).intersect(route.body);
                            p.with_clip_rect(clip).add(Shape::mesh(mesh));
                        }
                    }
                }
                for local in out.textures_delta.free {
                    if let Some(id) = self.textures.remove(&local) {
                        tm.write().free(id);
                    }
                }
            } else {
                self.failed = true;
            }
        }
        if self.failed && !route.hidden {
            p.rect_filled(route.body, 0., SILVER);
            p.text(
                route.body.center(),
                Align2::CENTER_CENTER,
                "Application stopped. Close and reopen this window.",
                FontId::proportional(16.),
                BLACK,
            );
        }
        signals
    }
}
