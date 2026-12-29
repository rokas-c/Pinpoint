use super::{Action, Panel, Ui};
use crate::{
    draw::*,
    practice::{CENTER, Drill, RADIUS, ROUND, Round, movement},
    visibility as vision,
};
use std::time::Instant;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

const X: i32 = 32;
const Y: i32 = 144;
const WIDTH: i32 = 1016;
const HEIGHT: i32 = 400;
const HALF: i32 = 500;
const CUSTOM: usize = 11;
const NAMES: [&str; 12] = [
    "Grid",
    "Prism",
    "Dark",
    "Light",
    "CS2 · Mirage",
    "Rust · Forest",
    "Tarkov · Day",
    "CS2 · Inferno",
    "Rust · Raid",
    "Tarkov · Night",
    "Tarkov · Winter",
    "My image",
];
const ORDER: [usize; 12] = [0, 2, 3, 4, 7, 5, 8, 6, 9, 10, 1, CUSTOM];
const FILTERS: [&str; 4] = ["Standard", "Protanopia", "Deuteranopia", "Tritanopia"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Practice,
    Compare,
    Visibility,
    Movement,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Open,
    Page(Page),
    Menu,
    Scene(usize),
    Import,
    Preset(usize, i32),
    Zoom(i32),
    Field,
    Drill(Drill),
    Run,
    Center,
    Filter(usize),
    Motion(usize),
    Speed(i32),
}
use Action::Lab;

#[derive(Default)]
pub struct Testing {
    page: Page,
    picks: [usize; 2],
    scene: usize,
    menu: bool,
    zoom: i32,
    drill: Drill,
    round: Round,
    animation: Option<Instant>,
    motion: usize,
    speed: usize,
    filter: usize,
    location: Option<(i32, i32)>,
    pub right_down: bool,
    custom: Option<Pixmap>,
    error: bool,
    cache: Option<Backdrop>,
}
struct Backdrop {
    pix: Pixmap,
    scale: f32,
    missing: bool,
}
impl Testing {
    pub fn tracking(&self) -> bool {
        self.page == Page::Practice
    }
    pub fn invalidate(&mut self) {
        self.cache = None;
    }
    pub fn pause(&mut self) {
        self.right_down = false;
        self.round.started = None;
        self.animation = None;
    }
    pub fn imported(&mut self, image: Option<Pixmap>) {
        self.pause();
        self.error = image.is_none();
        self.menu = false;
        if let Some(image) = image {
            self.custom = Some(image);
            self.scene = CUSTOM;
            self.invalidate();
        }
    }
    fn running(&self) -> bool {
        self.round.started.is_some() || self.animation.is_some()
    }
    fn active_filter(&self) -> usize {
        if self.page == Page::Visibility {
            self.filter
        } else {
            0
        }
    }
    fn backdrop(&mut self, s: f32) {
        if self.cache.as_ref().is_some_and(|b| b.scale == s) {
            return;
        }
        let width = if self.page == Page::Compare {
            HALF
        } else {
            WIDTH
        };
        let (w, h) = (
            (width as f32 * s).round() as u32,
            (HEIGHT as f32 * s).round() as u32,
        );
        let mut pix = Pixmap::new(w, h).unwrap();
        let image = match self.scene {
            1 => Some(crate::glass::prism(w, h)),
            4..=10 => screenshot(self.scene, false),
            _ => None,
        };
        let src = if self.scene == CUSTOM {
            self.custom.as_ref()
        } else {
            image.as_ref()
        };
        let missing = self.scene >= 4 && src.is_none();
        let path = rounded(0., 0., w as f32, h as f32, 16. * s);
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color(match self.scene {
            2 => 0x202124,
            3 => 0xebecf0,
            _ => 0x17181c,
        }));
        pix.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            Transform::identity(),
            None,
        );
        if let Some(img) = src {
            let k = (w as f32 / img.width() as f32).max(h as f32 / img.height() as f32);
            let tx = (w as f32 - img.width() as f32 * k) / 2.;
            let ty = (h as f32 - img.height() as f32 * k) / 2.;
            paint.shader = tiny_skia::Pattern::new(
                img.as_ref(),
                tiny_skia::SpreadMode::Pad,
                tiny_skia::FilterQuality::Bilinear,
                1.,
                Transform::from_row(k, 0., 0., k, tx, ty),
            );
            pix.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        } else if self.scene == 0 {
            for i in -24i32..24 {
                let u = (i as f32 + 0.5) * 32. * s;
                paint.set_color_rgba8(216, 225, 249, if i.rem_euclid(4) == 0 { 25 } else { 14 });
                for (ax, ay, rw, rh) in [
                    (w as f32 / 2. + u, s, s, h as f32 - 2. * s),
                    (s, h as f32 / 2. + u, w as f32 - 2. * s, s),
                ] {
                    if ax >= 0. && ay >= 0. && ax < w as f32 && ay < h as f32 {
                        pix.fill_rect(
                            tiny_skia::Rect::from_xywh(ax, ay, rw, rh).unwrap(),
                            &paint,
                            Transform::identity(),
                            None,
                        );
                    }
                }
            }
        }
        vision::simulate(&mut pix, self.active_filter());
        self.cache = Some(Backdrop {
            pix,
            scale: s,
            missing,
        });
    }
}
fn label(g: &Canvas, text: &str, limit: i32) -> String {
    let mut name = text.to_string();
    if g.width(&name, 15, 1) > limit {
        while g.width(&name, 15, 1) > limit - 17 {
            name.pop();
        }
        name.push('…');
    }
    name
}

impl Ui {
    pub fn practice_right(&mut self, down: bool) {
        self.testing.right_down = down && self.practice_cursor();
    }
    pub fn practice_cursor(&self) -> bool {
        self.panel == Panel::Testing
            && self.testing.page == Page::Practice
            && self.hover == Lab(Cmd::Field)
    }
    pub(super) fn lab_action(&mut self, cmd: Cmd, now: Instant) {
        let t = &mut self.testing;
        if cmd != Cmd::Field {
            t.right_down = false;
        }
        let n = self.cfg.presets.len();
        if cmd != Cmd::Menu {
            t.menu = false;
        }
        t.error = false;
        match cmd {
            Cmd::Open => {
                self.panel = Panel::Testing;
                *t = Testing {
                    scene: self.cfg.scene,
                    picks: [self.cfg.selected, (self.cfg.selected + 1) % n],
                    zoom: 1,
                    speed: 1,
                    ..Default::default()
                };
                self.thumbs.clear();
            }
            Cmd::Page(p) => {
                if p != t.page {
                    t.pause();
                    t.location = None;
                    t.page = p;
                    t.invalidate();
                }
            }
            Cmd::Menu => {
                t.pause();
                t.menu = !t.menu;
            }
            Cmd::Scene(i) => {
                t.pause();
                t.invalidate();
                t.scene = i;
                crate::scenes::request(i);
            }
            Cmd::Import => t.pause(),
            Cmd::Preset(slot, step) => {
                t.pause();
                let next = (t.picks[slot] as i32 + step).rem_euclid(n as i32) as usize;
                if t.page == Page::Compare && next == t.picks[1 - slot] && n > 1 {
                    t.picks[1 - slot] = t.picks[slot];
                }

                t.picks[slot] = next;
                if t.page != Page::Compare && next == t.picks[1] {
                    t.picks[1] = (next + 1) % n;
                }
                t.round = Round::default();
            }
            Cmd::Zoom(step) => t.zoom = (t.zoom + step).clamp(1, 4),
            Cmd::Drill(d) => {
                t.round = Round::default();
                t.drill = d;
            }
            Cmd::Filter(i) => {
                t.filter = i;
                t.invalidate();
            }
            Cmd::Center => t.location = None,
            Cmd::Motion(i) => t.motion = i,
            Cmd::Speed(step) => t.speed = (t.speed as i32 + step).rem_euclid(3) as usize,
            Cmd::Field => {
                let (x, y) = self.pointer;
                match t.page {
                    Page::Practice => t.round.shoot(now, t.drill, x, y),
                    Page::Compare => {
                        let left = if x >= 548 { 548 } else { X };
                        t.location = Some(((x - left).clamp(0, HALF - 1), y - Y));
                    }
                    Page::Visibility => t.location = Some((x - X, y - Y)),
                    Page::Movement => {}
                }
            }
            Cmd::Run => {
                if t.running() {
                    t.pause()
                } else if t.page == Page::Practice {
                    t.round.start(now)
                } else if t.page == Page::Movement {
                    t.animation = Some(now)
                }
            }
        }
    }
    pub(super) fn lab_escape(&mut self) {
        if self.testing.menu {
            self.testing.menu = false;
        } else if self.testing.running() {
            self.testing.pause();
        } else {
            self.dismiss();
        }
    }
    fn lab_stepper(
        &mut self,
        g: &mut Canvas,
        x: i32,
        y: i32,
        w: i32,
        text: &str,
        act: impl Fn(i32) -> Cmd,
    ) {
        g.translucent(x, y - 18, w, 36, 10, WHITE, 23);
        g.center(x + w / 2, y, &label(g, text, w - 78), 15, 1, INK);
        for (xx, d) in [(x + 18, -1), (x + w - 18, 1)] {
            if self.hit(xx - 18, y - 18, 36, 36, Lab(act(d))) {
                g.translucent(xx - 15, y - 15, 30, 30, 8, WHITE, 30);
            }
            g.line(
                &[(xx - d * 2, y - 5), (xx + 3 * d, y), (xx - 2 * d, y + 5)],
                1.8,
                BLUE,
            );
        }
    }
    fn lab_segments(
        &mut self,
        g: &mut Canvas,
        box_pos: [i32; 3],
        list: &[(&str, Cmd)],
        chosen: Cmd,
    ) {
        let [x, y, width] = box_pos;
        g.translucent(x, y - 19, width, 38, 10, 0x101012, 98);
        let w = (width - 8) / list.len() as i32;
        for (i, (text, cmd)) in list.iter().enumerate() {
            let xx = x + 4 + i as i32 * w;
            let hot = self.hit(xx, y - 18, w, 36, Lab(*cmd));
            if hot || *cmd == chosen {
                g.translucent(
                    xx,
                    y - 15,
                    w,
                    30,
                    8,
                    WHITE,
                    if *cmd == chosen { 47 } else { 20 },
                )
            }
            g.center(
                xx + w / 2,
                y,
                text,
                14,
                1,
                if *cmd == chosen { INK } else { MUTED },
            );
        }
    }
    fn lab_header(&mut self, g: &mut Canvas) {
        self.hit(0, 0, W, 72, Action::Move);
        if self.hit(20, 18, 104, 40, Action::Close) {
            g.translucent(20, 18, 104, 40, 9, WHITE, 24);
        }
        g.line(&[(42, 32), (36, 38), (42, 44)], 1.8, BLUE);
        g.text(54, 38, "Editor", 15, 1, BLUE);
        g.text(144, 38, "Crosshair testing", 21, 1, INK);
        self.lab_segments(
            g,
            [378, 38, 552],
            &[
                ("Aim practice", Cmd::Page(Page::Practice)),
                ("Compare", Cmd::Page(Page::Compare)),
                ("Visibility", Cmd::Page(Page::Visibility)),
                ("Movement", Cmd::Page(Page::Movement)),
            ],
            Cmd::Page(self.testing.page),
        );
        for (x, a, ic) in [(978, Action::Minimize, "minus"), (1030, Action::Quit, "x")] {
            if self.hit(x - 20, 18, 40, 40, a) {
                g.translucent(x - 20, 18, 40, 40, 9, WHITE, 30);
            }
            g.icon(x, 38, ic, INK);
        }
        g.translucent(32, 76, 1016, 1, 0, WHITE, 24);
        let p = &self.cfg.presets[self.testing.picks[0]];
        let name = p.name.clone();
        let pix = &self.thumbs[self.testing.picks[0]].1;
        g.reticle(pix, 48, 110, g.s * (28. / pix.width() as f32).min(1.8));
        self.lab_stepper(g, 74, 110, 220, &name, |d| Cmd::Preset(0, d));
        if self.testing.page == Page::Compare {
            let name = self.cfg.presets[self.testing.picks[1]].name.clone();
            let pix = &self.thumbs[self.testing.picks[1]].1;
            g.reticle(pix, 330, 110, g.s * (28. / pix.width() as f32).min(1.8));
            self.lab_stepper(g, 356, 110, 220, &name, |d| Cmd::Preset(1, d));
        }
        if self.testing.page == Page::Practice {
            let hint = if self.cfg.controls.hide_ads {
                "Hold right click to hide".to_string()
            } else if let Some(aim) = self.cfg.presets.iter().find(|p| p.aimed) {
                format!("Hold right click for {}", aim.name)
            } else {
                "Set a right-click preset in Gaming".to_string()
            };
            g.text(
                314,
                110,
                &label(g, &hint, 274),
                14,
                1,
                if self.testing.right_down { BLUE } else { MUTED },
            );
        }
        let hot = self.hit(608, 92, 198, 36, Lab(Cmd::Menu));
        g.translucent(608, 92, 198, 36, 10, WHITE, if hot { 40 } else { 23 });
        g.icon(
            629,
            110,
            if self.testing.scene == 0 {
                "grid"
            } else {
                "mountain"
            },
            MUTED,
        );
        g.text(650, 110, NAMES[self.testing.scene], 14, 1, INK);
        g.icon(787, 110, "down", MUTED);
        let hot = self.hit(816, 92, 106, 36, Lab(Cmd::Import));
        g.translucent(816, 92, 106, 36, 10, WHITE, if hot { 40 } else { 23 });
        g.icon(834, 110, "plus", BLUE);
        g.text(850, 110, "Image", 15, 1, INK);
        self.lab_stepper(
            g,
            932,
            110,
            116,
            &format!("{}×", self.testing.zoom),
            Cmd::Zoom,
        );
    }
    fn lab_menu(&mut self, g: &mut Canvas) {
        self.hits.clear();
        self.hit(0, 0, W, H, Lab(Cmd::Menu));
        let n = if self.testing.custom.is_some() {
            12
        } else {
            11
        };
        g.translucent(602, 136, 208, 16 + 36 * n, 14, 0x222225, 253);
        g.border(602, 136, 208, 16 + 36 * n, 14, EDGE);
        for (row, &i) in ORDER.iter().take(n as usize).enumerate() {
            let y = 162 + row as i32 * 36;
            if self.hit(607, y - 17, 198, 34, Lab(Cmd::Scene(i))) {
                g.translucent(607, y - 17, 198, 34, 8, WHITE, 29);
            }
            if i < CUSTOM {
                g.scene_tile(i, 617, y)
            } else {
                g.icon(635, y, "mountain", MUTED);
            }
            g.text(667, y, NAMES[i], 14, 1, INK);
            if i == self.testing.scene {
                g.icon(788, y, "check", BLUE);
            }
        }
    }

    pub(super) fn draw_testing(&mut self, g: &mut Canvas, now: Instant) {
        self.hits.clear();
        g.sheet = None;
        g.backdrop = None;
        g.reused = false;
        g.motion.panel_only = false;
        g.clear();
        g.translucent(0, 0, W, H, 0, 0x101014, 75);
        // A monitor or DPI change can discard the editor canvas mid-round.
        if self.thumbs.len() != self.cfg.presets.len() {
            self.thumbs = self
                .cfg
                .presets
                .iter()
                .map(|p| (p.design.clone(), p.design.raster()))
                .collect();
        }
        self.lab_header(g);
        self.testing.backdrop(g.s);
        let page = self.testing.page;
        let compare = page == Page::Compare;
        self.hit(
            X,
            Y,
            if compare { HALF } else { WIDTH },
            HEIGHT,
            Lab(Cmd::Field),
        );
        if compare {
            self.hit(548, Y, HALF, HEIGHT, Lab(Cmd::Field));
        }
        let t = &mut self.testing;
        let b = t.cache.as_ref().unwrap();
        let mut scores = [0; 3];
        let width = if compare { HALF } else { WIDTH };
        let filter = t.active_filter();
        let scale = t.zoom as f32;
        let s = g.s;
        let coords = |v: i32| (v as f32 * s).round() as i32;
        for (slot, left) in [X, 548]
            .into_iter()
            .take(if compare { 2 } else { 1 })
            .enumerate()
        {
            g.pix.draw_pixmap(
                coords(left),
                coords(Y),
                b.pix.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            if matches!(page, Page::Compare | Page::Visibility) {
                let original = &self.thumbs[t.picks[slot]].1;
                let mut filtered;
                let pix = if filter != 0 {
                    filtered = original.clone();
                    vision::simulate(&mut filtered, filter);
                    &filtered
                } else {
                    original
                };
                let (x, y) = t.location.unwrap_or((width / 2, HEIGHT / 2));
                let k = scale.min(370. * g.s / pix.width() as f32);
                let gap = (pix.width() as f32 * k / (2. * g.s)).ceil() as i32 + 3;
                let (x, y) = (x.clamp(gap, width - gap), y.clamp(gap, HEIGHT - gap));
                scores[slot] = vision::score(pix, |dx, dy| {
                    b.pix
                        .pixel((coords(x) + dx) as u32, (coords(y) + dy) as u32)
                        .map(vision::rgb)
                        .unwrap_or([0; 3])
                });
                if page == Page::Visibility {
                    scores[1] = vision::score(pix, |_, _| [235, 236, 240]);
                    scores[2] = vision::score(pix, |_, _| [32, 33, 36]);
                }
                g.reticle(pix, left + x, Y + y, k);
                if compare {
                    g.translucent(left + 16, Y + 16, 34, 30, 8, 0x101012, 185);
                    g.center(
                        left + 33,
                        Y + 31,
                        if slot == 0 { "A" } else { "B" },
                        15,
                        1,
                        WHITE,
                    );
                }
            }
        }
        let aiming = t.right_down && page == Page::Practice;
        let active = if aiming {
            self.cfg
                .presets
                .iter()
                .position(|p| p.aimed)
                .unwrap_or(t.picks[0])
        } else {
            t.picks[0]
        };
        let pix = &self.thumbs[active].1;
        if page == Page::Practice {
            t.round.tick(now, t.drill);
            let r = &t.round;
            if let Some((x, y)) = r
                .target(now, t.drill)
                .or_else(|| (r.elapsed == 0. && r.started.is_none()).then_some((772, 276)))
            {
                g.translucent(x - 26, y - 25, 52, 52, 26, 0, 80);
                g.dot(x, y, RADIUS, 0xf95159);
                g.circle(x, y, RADIUS, 2., WHITE);
                g.circle(x, y, 12, 2., 0xffb5ad);
                g.dot(x, y, 4, WHITE);
            }
            if let Some((when, x, y)) = r.last_hit {
                let dt = now.saturating_duration_since(when).as_secs_f32();
                if dt < 0.14 && r.started.is_some() {
                    g.circle(x, y, 22 + (dt * 82.) as i32, 2., 0x71f0ba);
                }
            }
            let at = if self.hover == Lab(Cmd::Field) {
                self.pointer
            } else {
                CENTER
            };
            // Crop the pointer reticle at the playfield edges.
            let k = scale.min(370. * g.s / pix.width() as f32);
            let tx = (coords(at.0) as f32 - pix.width() as f32 * k / 2.).round();
            let ty = (coords(at.1) as f32 - pix.height() as f32 * k / 2.).round();
            let paint = tiny_skia::Paint {
                shader: tiny_skia::Pattern::new(
                    pix.as_ref(),
                    tiny_skia::SpreadMode::Pad,
                    tiny_skia::FilterQuality::Nearest,
                    1.,
                    Transform::from_row(k, 0., 0., k, tx, ty),
                ),
                ..Default::default()
            };
            if !(aiming && self.cfg.controls.hide_ads)
                && let Some(rect) = tiny_skia::Rect::from_ltrb(
                    tx.max(coords(X) as f32),
                    ty.max(coords(Y) as f32),
                    (tx + pix.width() as f32 * k).min(coords(X + WIDTH) as f32),
                    (ty + pix.height() as f32 * k).min(coords(Y + HEIGHT) as f32),
                )
            {
                g.pix.fill_rect(rect, &paint, Transform::identity(), None);
            }
            if r.started.is_some() {
                g.rect(
                    48,
                    538,
                    ((1. - r.elapsed / ROUND) * 984.).ceil().max(1.) as i32,
                    3,
                    1,
                    BLUE,
                );
            }
        }
        if page == Page::Movement {
            let time = t.animation.map_or(0., |start| {
                now.saturating_duration_since(start).as_secs_f32() * [0.5, 1., 1.5][t.speed]
            });
            let (x, y) = movement(time, t.motion);
            g.circle(CENTER.0, CENTER.1, 24, 1., 0x888a90);
            g.reticle(pix, x, y, scale.min(96. * g.s / pix.width() as f32));
        }
        if b.missing || t.error {
            g.translucent(284, 162, 512, 36, 10, 0x101012, 220);
            g.center(
                540,
                180,
                if t.error {
                    "Use a PNG or JPEG up to 24 MB and 16 megapixels."
                } else {
                    crate::scenes::message(t.scene)
                },
                14,
                1,
                WHITE,
            );
        }
        g.motion.active = t.running();
        self.lab_footer(g, scores);
        if self.testing.menu {
            self.lab_menu(g);
        }
        g.round_window();
    }
    fn lab_footer(&mut self, g: &mut Canvas, scores: [u32; 3]) {
        let running = self.testing.running();
        match self.testing.page {
            Page::Practice => {
                let r = &self.testing.round;
                let time = (ROUND - r.elapsed).ceil() as i32;
                for (i, (title, value)) in [
                    ("Time left", format!("{time} s")),
                    ("Hits", r.hits.to_string()),
                    (
                        "Accuracy",
                        r.accuracy().map_or("—".into(), |v| format!("{v}%")),
                    ),
                    (
                        "Avg. reaction",
                        r.mean_ms().map_or("—".into(), |v| format!("{v} ms")),
                    ),
                    ("Misses", (r.shots - r.hits).to_string()),
                    ("Expired", r.expired.to_string()),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 32 + i as i32 * 170;
                    g.text(x, 575, title, 14, 0, MUTED);
                    g.text(x, 607, &value, 23, 1, INK);
                }
                use Drill::*;
                self.lab_segments(
                    g,
                    [32, 670, 455],
                    &[
                        ("Stationary", Cmd::Drill(Stationary)),
                        ("Moving", Cmd::Drill(Moving)),
                        ("Disappearing", Cmd::Drill(PopUp)),
                    ],
                    Cmd::Drill(self.testing.drill),
                );
                let played = self.testing.round.elapsed > 0.;
                g.text(
                    515,
                    670,
                    if running {
                        "Click the targets. Esc stops the round."
                    } else if played {
                        "Round ended. Try a different preset."
                    } else {
                        "Hit as many targets as you can in 20 s."
                    },
                    14,
                    0,
                    MUTED,
                );
                self.button(
                    g,
                    876,
                    651,
                    172,
                    if running {
                        "Stop round"
                    } else if played {
                        "Try again"
                    } else {
                        "Start round"
                    },
                    Lab(Cmd::Run),
                    !running,
                );
            }
            Page::Compare => {
                for (i, x) in [32, 548].into_iter().enumerate() {
                    let name = &self.cfg.presets[self.testing.picks[i]].name;
                    g.text(x, 584, &label(g, name, 290), 18, 1, INK);
                    let value = format!("Visibility  {} / 100", scores[i]);
                    g.text(x + 500 - g.width(&value, 15, 1), 584, &value, 15, 1, BLUE);
                }
                g.text(
                    32,
                    660,
                    if self.cfg.presets.len() == 1 {
                        "Add a second preset in the editor to compare different designs."
                    } else {
                        "Click either image to move both crosshairs to the same spot."
                    },
                    15,
                    0,
                    MUTED,
                );
                self.button(g, 904, 641, 144, "Recenter", Lab(Cmd::Center), false);
            }
            Page::Visibility => {
                for (i, name) in ["Scene", "Light", "Dark"].iter().enumerate() {
                    let x = 32 + 342 * i as i32;
                    g.text(x, 580, name, 15, 1, MUTED);
                    let value = format!("{} / 100", scores[i]);
                    g.text(x + 316 - g.width(&value, 17, 1), 580, &value, 17, 1, INK);
                    g.translucent(x, 606, 316, 5, 2, WHITE, 38);
                    if scores[i] > 0 {
                        g.rect(x, 606, (316 * scores[i] / 100) as i32, 5, 2, BLUE);
                    }
                }
                self.lab_segments(
                    g,
                    [32, 660, 568],
                    &FILTERS
                        .iter()
                        .enumerate()
                        .map(|(i, &s)| (s, Cmd::Filter(i)))
                        .collect::<Vec<_>>(),
                    Cmd::Filter(self.testing.filter),
                );
                g.text(626, 650, "Estimated contrast at 1×.", 14, 1, INK);
                g.text(626, 673, "Click the scene to sample a spot.", 14, 0, MUTED);
                self.button(g, 904, 641, 144, "Recenter", Lab(Cmd::Center), false);
            }
            Page::Movement => {
                self.lab_segments(
                    g,
                    [32, 595, 460],
                    &[
                        ("Strafe", Cmd::Motion(0)),
                        ("Recoil", Cmd::Motion(1)),
                        ("Both", Cmd::Motion(2)),
                    ],
                    Cmd::Motion(self.testing.motion),
                );
                g.text(532, 595, "Speed", 15, 0, MUTED);
                self.lab_stepper(
                    g,
                    600,
                    595,
                    170,
                    ["0.5×", "1×", "1.5×"][self.testing.speed],
                    Cmd::Speed,
                );
                self.button(
                    g,
                    876,
                    576,
                    172,
                    if running {
                        "Stop preview"
                    } else {
                        "Play preview"
                    },
                    Lab(Cmd::Run),
                    !running,
                );
                g.text(32,667,"Preview sideways movement and five-shot bursts. This simulation stays inside the editor.",15,0,MUTED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Config, ui::Screen};
    use std::time::Duration;
    fn editor() -> Ui {
        Ui::new(Config::default(), vec![Screen::default()])
    }
    #[test]
    fn mouse_targets_esc_and_non_destructive_comparison() {
        let mut u = editor();
        let saved = u.cfg.clone();
        let mut g = Canvas::new(1.);
        for (x, y, want) in [
            (75, 648, Lab(Cmd::Open)),
            (270, 670, Lab(Cmd::Drill(Drill::Moving))),
            (950, 668, Lab(Cmd::Run)),
            (300, 333, Lab(Cmd::Field)),
            (580, 38, Lab(Cmd::Page(Page::Compare))),
            (553, 110, Lab(Cmd::Preset(1, 1))),
            (912, 312, Lab(Cmd::Field)),
        ] {
            u.draw(&mut g);
            let hit = u.at(x, y);
            assert_eq!(hit.action, want);
            u.press(hit, x, y);
        }
        assert_eq!(u.testing.location, Some((364, 168)));
        assert!(!u.testing.running());
        assert_eq!(u.testing.picks, [0, 2]);
        u.click(Lab(Cmd::Menu));
        u.draw(&mut g);
        assert_eq!(u.at(675, 162).action, Lab(Cmd::Scene(0)));
        u.escape();
        assert!(!u.testing.menu);
        u.escape();
        assert_eq!(u.panel, Panel::Main);
        assert!(u.cfg == saved);
    }
    #[test]
    fn custom_background_retained_across_modes_and_released_on_exit() {
        let mut u = editor();
        u.click(Lab(Cmd::Open));
        let mut g = Canvas::new(1.25);
        let mut image = Pixmap::new(60, 40).unwrap();
        image.fill(color(0xc42212));
        u.testing.imported(Some(image));
        u.click(Lab(Cmd::Page(Page::Visibility)));
        u.draw(&mut g);
        assert_eq!(g.pix.pixel(210, 280).unwrap().red(), 196);
        u.release_previews();
        u.click(Lab(Cmd::Filter(2)));
        u.draw(&mut g);
        assert_ne!(g.pix.pixel(210, 280).unwrap().red(), 196);
        u.click(Lab(Cmd::Page(Page::Movement)));
        u.click(Lab(Cmd::Run));
        u.draw(&mut g);
        assert_eq!(g.pix.pixel(210, 280).unwrap().red(), 196);
        assert!(g.motion.active);
        u.escape();
        u.draw(&mut g);
        assert!(!g.motion.active);
        u.escape();
        assert!(u.testing.custom.is_none());
    }
    #[test]
    fn preview_right_click_without_changing_overlay() {
        let mut u = editor();
        let mut g = Canvas::new(1.);
        u.cfg.presets[1].aimed = true;
        u.click(Lab(Cmd::Open));
        u.draw(&mut g);
        u.motion(420, 420);
        u.draw(&mut g);
        let before = g.pix.pixel(420, 420);
        u.practice_right(true);
        u.draw(&mut g);
        assert_ne!(before, g.pix.pixel(420, 420));
        u.practice_right(false);
        u.draw(&mut g);
        assert_eq!(before, g.pix.pixel(420, 420));
        assert_eq!(u.cfg.selected, 0);
    }
    #[test]
    fn testing_views() {
        let Some(dir) = std::env::var_os("PINPOINT_PREVIEWS") else {
            return;
        };
        let mut u = editor();
        let mut g = Canvas::new(1.);
        let at = Instant::now();
        u.click(Lab(Cmd::Open));
        for (name, cmd) in [
            ("practice", Cmd::Page(Page::Practice)),
            ("environments", Cmd::Menu),
            ("range", Cmd::Scene(4)),
            ("compare", Cmd::Page(Page::Compare)),
            ("visibility", Cmd::Page(Page::Visibility)),
            ("filter", Cmd::Filter(2)),
            ("movement", Cmd::Page(Page::Movement)),
            ("moving", Cmd::Run),
        ] {
            u.lab_action(cmd, at);
            u.draw_at(&mut g, at + Duration::from_millis(650));
            g.pix
                .save_png(std::path::PathBuf::from(&dir).join(format!("{name}.png")))
                .unwrap();
        }
    }
}
