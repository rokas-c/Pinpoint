use super::Action::*;
use super::*;
pub const INSET: i32 = 152;
pub const MINI: (i32, i32) = (368, 392);

#[derive(Default)]
pub struct Studio {
    pub mini: bool,
    pub(super) query: String,
    pub row: usize,
    pub choice: usize,
    pub sample: Option<u32>,
}
fn fit(g: &Canvas, text: &str, size: i32, w: i32) -> String {
    let mut name = text.to_owned();
    if g.width(&name, size, 1) > w {
        while g.width(&name, size, 1) > w - size {
            name.pop();
        }
        name.push('…');
    }
    name
}
impl Ui {
    pub fn inset(&self) -> i32 {
        if self.cfg.compact && !self.studio.mini && self.panel != Panel::Testing {
            INSET
        } else {
            0
        }
    }
    pub fn window_size(&self) -> (i32, i32) {
        if self.studio.mini {
            MINI
        } else {
            (W - self.inset(), H)
        }
    }

    pub fn commands(&self) -> Vec<(String, Action)> {
        let mut actions: Vec<_> = [
            ("Mini editor", Mini),
            (
                if self.cfg.compact {
                    "Expand sidebar"
                } else {
                    "Collapse sidebar"
                },
                Sidebar,
            ),
            ("Crosshair testing", Lab(testing::Cmd::Open)),
            ("Gaming and right click", Play(Command::Open)),
            ("Game profiles", Profiles),
            ("Share or import preset", Share),
            ("Choose a starter preset", Welcome),
            ("Color and eyedropper", Picker),
            ("Display or app", Scope),
            ("Settings", Settings),
            ("Toggle overlay", Toggle),
            ("Calibrate crosshair", Play(Command::Align)),
            ("Software updates", Updates),
            ("Rename preset", Rename),
            ("Duplicate preset", Add),
            ("Delete preset", Trash),
            ("Reset design", Reset),
            (
                if self.cfg.reduce_motion {
                    "Enable animations"
                } else {
                    "Reduce motion"
                },
                ReduceMotion,
            ),
        ]
        .into_iter()
        .filter(|(_, a)| match a {
            Add => self.cfg.presets.len() < MAX,
            Trash => self.cfg.presets.len() > 1,
            _ => true,
        })
        .map(|(name, a)| (name.to_owned(), a))
        .collect();
        actions.extend(
            self.cfg
                .presets
                .iter()
                .enumerate()
                .map(|(i, p)| (format!("Use {}", p.name), Select(i))),
        );
        let query = self.studio.query.to_lowercase();
        actions.retain(|(s, _)| {
            query
                .split_whitespace()
                .all(|word| s.to_lowercase().contains(word))
        });
        actions
    }
    pub fn navigate(&mut self, step: i32) {
        let n = self.commands().len().max(1) as i32;
        self.studio.row = (self.studio.row as i32 + step).rem_euclid(n) as usize;
    }
    pub fn sample_done(&mut self, color: u32) {
        self.panel = Panel::Color;
        self.hsv = rgb(color);
        self.studio.sample = Option::None;
        self.click(Hex)
    }
    pub(super) fn sampling_hud(&mut self, g: &mut Canvas) {
        let y = if self.pointer.1 < 180 { 598 } else { 90 };
        let x = 368 + self.inset() / 2;
        g.translucent(x, y, 344, 60, 14, 0x151519, 246);
        g.border(x, y, 344, 60, 14, EDGE);
        let c = self.studio.sample.unwrap_or(0);
        g.rect(x + 14, y + 13, 34, 34, 8, c);
        g.border(x + 14, y + 13, 34, 34, 8, MUTED);
        g.text(x + 62, y + 20, &format!("#{c:06X}"), 16, 1, INK);
        g.text(
            x + 62,
            y + 41,
            "Click a screen color   ·   Esc to cancel",
            14,
            0,
            MUTED,
        );
    }
    pub(super) fn center_sheet(&mut self, g: &mut Canvas) {
        let dx = (INSET as f32 * g.s / 2.).round() as usize * 4;
        let width = g.pix.width() as usize * 4;
        for row in g.pix.data_mut().chunks_exact_mut(width) {
            row.copy_within(..width - dx, dx);
        }
        for h in &mut self.hits {
            if !matches!(h.action, Quit | Minimize) && h.rect[2] < W {
                h.rect[0] += INSET / 2;
            }
        }
    }
    pub(super) fn tool_icon(&mut self, g: &mut Canvas, x: i32, y: i32, icon: &str, action: Action) {
        if self.hit(x - 18, y - 18, 36, 36, action) {
            g.translucent(x - 17, y - 17, 34, 34, 9, WHITE, 28);
            g.icon(x, y, icon, INK);
        } else {
            g.icon(x, y, icon, MUTED);
        }
    }

    fn panel_base(&mut self, g: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
        g.translucent(0, 0, W, H, 0, 0x040405, 134);
        self.hit(x, y, w, h, Block);
        g.translucent(x, y, w, h, 20, 0x1d1d20, 249);
        g.border(x, y, w, h, 20, 0x444448);
    }
    pub(super) fn palette(&mut self, g: &mut Canvas) {
        self.panel_base(g, 264, 114, 552, 468);
        g.icon(298, 150, "search", MUTED);
        let q = &self.studio.query;
        let text = if q.is_empty() {
            "Search commands or presets".to_string()
        } else {
            fit(g, q, 18, 376)
        };
        g.text(
            324,
            150,
            &text,
            18,
            1,
            if q.is_empty() { MUTED } else { INK },
        );
        let caret = 324
            + if q.is_empty() {
                -2
            } else {
                g.width(&text, 18, 1) + 2
            };
        g.rect(caret, 139, 2, 22, 1, BLUE);
        g.translucent(752, 137, 44, 26, 6, WHITE, 22);
        g.center(774, 150, "Esc", 13, 1, MUTED);
        self.hit(748, 132, 52, 36, Close);
        g.translucent(284, 184, 512, 1, 0, WHITE, 34);
        let results = self.commands();
        let top = self
            .studio
            .row
            .saturating_sub(6)
            .min(results.len().saturating_sub(7));
        if results.is_empty() {
            g.circle(530, 314, 26, 2., MUTED);
            g.line(&[(550, 334), (570, 354)], 3., MUTED);
            g.icon(530, 314, "cross", BLUE);
            g.center(540, 394, "No matches", 18, 1, INK);
            g.center(
                540,
                424,
                "Try a preset name or a shorter search",
                15,
                0,
                MUTED,
            );
        }
        for (i, (name, a)) in results.iter().enumerate().skip(top).take(7) {
            let y = 216 + (i - top) as i32 * 46;
            let hot = self.hit(278, y - 21, 524, 42, Run(i));
            let selected = i == self.studio.row;
            if hot || selected {
                g.translucent(
                    278,
                    y - 21,
                    524,
                    42,
                    10,
                    if selected { BLUE } else { WHITE },
                    if selected { 48 } else { 18 },
                );
            }
            if let Select(id) = a {
                let p = &self.thumbs[*id].1;
                g.reticle(p, 302, y, g.s * (22. / p.width() as f32).min(1.7));
            } else {
                let ic = match a {
                    Mini => "mini",
                    Sidebar => "sidebar",
                    Share => "share",
                    Profiles | Scope => "window",
                    Lab(_) => "outline",
                    Picker => "dropper",
                    Add => "plus",
                    Rename => "edit",
                    Trash => "trash",
                    Reset => "reset",
                    Settings | ReduceMotion => "tune",
                    Updates => "download",
                    _ => "cross",
                };
                g.icon(302, y, ic, if selected { BLUE } else { MUTED });
            }
            g.text(328, y, &fit(g, name, 16, 352), 16, 1, INK);
            let key = match a {
                Rename => "F2",
                Add => {
                    if cfg!(target_os = "macos") {
                        "Cmd D"
                    } else {
                        "Ctrl D"
                    }
                }
                Mini => {
                    if cfg!(target_os = "macos") {
                        "Cmd Shift M"
                    } else {
                        "Ctrl M"
                    }
                }
                Sidebar => {
                    if cfg!(target_os = "macos") {
                        "Cmd B"
                    } else {
                        "Ctrl B"
                    }
                }
                Trash => "Delete",
                _ => "",
            };
            g.text(780 - g.width(key, 14, 1), y, key, 14, 1, MUTED);
        }
        g.translucent(284, 526, 512, 1, 0, WHITE, 34);
        g.text(290, 553, "↑ ↓   Navigate       Enter   Open", 14, 1, MUTED);
        let count = format!(
            "{} of {}",
            if results.is_empty() {
                0
            } else {
                self.studio.row + 1
            },
            results.len()
        );
        g.text(790 - g.width(&count, 14, 1), 553, &count, 14, 1, MUTED);
    }

    pub(super) fn gallery(&mut self, g: &mut Canvas) {
        let n = self.cfg.presets.len();
        let rows = n.div_ceil(3) as i32;
        let h = 208 + rows * 114;
        let top = (H - h) / 2;
        self.panel_base(g, 232, top, 616, h);
        g.text(264, top + 42, "Choose your crosshair", 25, 1, INK);
        g.text(
            264,
            top + 78,
            "Pick a starting point. You can edit every layer later.",
            16,
            0,
            MUTED,
        );
        for i in 0..n {
            let x = 264 + (i % 3) as i32 * 188;
            let y = top + 108 + (i / 3) as i32 * 114;
            let on = i == self.studio.choice;
            let hot = self.hit(x, y, 176, 102, Choose(i));
            g.translucent(
                x,
                y,
                176,
                102,
                12,
                if on {
                    0x26374a
                } else if hot {
                    0x313136
                } else {
                    0x151518
                },
                246,
            );
            g.border(x, y, 176, 102, 12, if on { BLUE } else { 0x3a3a40 });
            if on {
                g.icon(x + 156, y + 19, "check", BLUE);
            }
            let p = &self.thumbs[i].1;
            g.reticle(p, x + 88, y + 39, g.s * (54. / p.width() as f32).min(3.));
            g.center(
                x + 88,
                y + 81,
                &fit(g, &self.cfg.presets[i].name, 15, 144),
                15,
                1,
                INK,
            );
        }
        g.text(
            264,
            top + h - 48,
            if cfg!(target_os = "macos") {
                "Cmd + K   Find commands and presets"
            } else {
                "Ctrl + K   Find commands and presets"
            },
            14,
            0,
            MUTED,
        );
        self.button(g, 652, top + h - 67, 164, "Use preset", Confirm, true);
    }

    pub(super) fn rail(&mut self, g: &mut Canvas) {
        self.tool_icon(g, 188, 40, "sidebar", Sidebar);
        if self.cfg.presets.len() < MAX {
            self.tool_icon(g, 188, 92, "plus", Add);
        }
        let selected = 132 + g.motion.row.offset(44);
        g.translucent(164, selected - 20, 48, 40, 9, WHITE, 38);
        g.rect(163, selected - 8, 3, 16, 2, BLUE);
        self.thumbs.truncate(self.cfg.presets.len());
        for i in 0..self.cfg.presets.len() {
            let y = 132 + i as i32 * 44;
            if self.hit(164, y - 20, 48, 40, Select(i)) && i != self.cfg.selected {
                g.translucent(164, y - 20, 48, 40, 9, WHITE, 22);
            }
            let d = &self.cfg.presets[i].design;
            if self.thumbs.len() <= i {
                self.thumbs.push((d.clone(), d.raster()));
            }
            if self.thumbs[i].0 != *d {
                self.thumbs[i] = (d.clone(), d.raster());
            }
            let pix = &self.thumbs[i].1;
            g.reticle(pix, 188, y, g.s * (25. / pix.width() as f32).min(1.8));
        }
        if let Some((from, start, y)) = self.reorder
            && (start - y).abs() >= 4
        {
            let to = self.drop_index(y);
            g.rect(
                164,
                132 + to as i32 * 44 + if to > from { 21 } else { -22 },
                48,
                2,
                1,
                BLUE,
            );
        }
        for (i, (ic, a)) in [
            ("window", Profiles),
            ("share", Share),
            ("cross", Play(Command::Open)),
            ("outline", Lab(testing::Cmd::Open)),
            ("tune", Settings),
        ]
        .into_iter()
        .enumerate()
        {
            self.tool_icon(
                g,
                188,
                if i == 4 { 696 } else { 528 + i as i32 * 40 },
                ic,
                a,
            );
        }
        g.translucent(164, 670, 48, 1, 0, WHITE, 28);
    }
    pub(super) fn tip(&self, g: &mut Canvas) {
        let t = match self.hover {
            Sidebar if self.cfg.compact => {
                if cfg!(target_os = "macos") {
                    "Expand sidebar   Cmd B"
                } else {
                    "Expand sidebar   Ctrl B"
                }
            }
            Sidebar => {
                if cfg!(target_os = "macos") {
                    "Collapse sidebar   Cmd B"
                } else {
                    "Collapse sidebar   Ctrl B"
                }
            }
            Mini => {
                if cfg!(target_os = "macos") {
                    "Mini editor   Cmd Shift M"
                } else {
                    "Mini editor   Ctrl M"
                }
            }
            Palette => {
                if cfg!(target_os = "macos") {
                    "Search   Cmd K"
                } else {
                    "Search   Ctrl K"
                }
            }
            Profiles if self.cfg.compact => "Game profiles",
            Settings if self.cfg.compact => "Settings",
            Share if self.cfg.compact => "Share preset",
            Lab(_) if self.cfg.compact => "Testing",
            Play(_) if self.cfg.compact => "Gaming",
            Select(i) if self.cfg.compact && i < self.cfg.presets.len() => {
                &self.cfg.presets[i].name
            }
            _ => return,
        };
        if self.panel != Panel::Main || self.drag.is_some() {
            return;
        }
        let (x, y) = if self.cfg.compact && self.pointer.0 < 224 {
            (232, self.pointer.1.clamp(22, H - 22))
        } else {
            (self.pointer.0 - 54, 79)
        };
        let w = g.width(t, 14, 1) + 24;
        g.translucent(x, y - 16, w, 32, 8, 0x212126, 250);
        g.border(x, y - 16, w, 32, 8, EDGE);
        g.text(x + 12, y, t, 14, 1, INK);
    }

    pub(super) fn mini_editor(&mut self, g: &mut Canvas) {
        self.hits.clear();
        g.pointer = if self.cfg.reduce_motion {
            (-500, -500)
        } else {
            self.pointer
        };
        g.sheet = Option::None;
        g.backdrop = Option::None;
        g.reused = false;
        g.motion.panel_only = false;
        g.inset = 0;
        g.clear();
        g.translucent(0, 0, MINI.0, MINI.1, 0, 0x0d0e10, 44);
        self.hit(0, 0, 368, 56, Move);
        g.icon(28, 28, "cross", BLUE);
        g.text(50, 28, "Pinpoint", 17, 1, INK);
        self.toggle(g, 182, 28, self.cfg.enabled, Toggle);
        self.tool_icon(g, 258, 28, "expand", Mini);
        self.tool_icon(g, 298, 28, "minus", Minimize);
        self.tool_icon(g, 338, 28, "x", Quit);
        g.translucent(16, 56, 336, 114, 14, 0x0c0c10, 163);
        for i in -8..8 {
            g.translucent(194 + i * 20, 64, 1, 98, 0, WHITE, 16);
        }
        for i in -2..2 {
            g.translucent(24, 123 + i * 20, 320, 1, 0, WHITE, 16);
        }
        let d = &self.cfg.current().design;
        if self.thumbs.first().is_none_or(|(last, _)| last != d) {
            self.thumbs.clear();
            self.thumbs.push((d.clone(), d.raster()));
        }
        let pix = g
            .motion
            .preview
            .as_ref()
            .map_or(&self.thumbs[0].1, |(_, p)| p);
        let k = g.s * (92. / pix.width() as f32).min(2.5);
        let mut paint = tiny_skia::PixmapPaint::default();
        if k.fract() != 0. {
            paint.quality = tiny_skia::FilterQuality::Bilinear;
        }
        let (x, y) = (
            (184. * g.s - k * pix.width() as f32 / 2.).round(),
            (113. * g.s - k * pix.height() as f32 / 2.).round(),
        );
        g.pix.draw_pixmap(
            0,
            0,
            pix.as_ref(),
            &paint,
            tiny_skia::Transform::from_row(k, 0., 0., k, x, y),
            Option::None,
        );
        g.center(
            184,
            197,
            &fit(g, &self.cfg.current().name, 16, 248),
            16,
            1,
            INK,
        );
        for (x, d) in [(36, -1), (332, 1)] {
            if self.hit(x - 18, 179, 36, 36, Cycle(d)) {
                g.dot(x, 197, 16, 0x38383c);
            }
            g.line(
                &[(x - 2 * d, 192), (x + 3 * d, 197), (x - 2 * d, 202)],
                1.8,
                BLUE,
            );
        }
        g.translucent(16, 222, 336, 34, 10, 0x101012, 100);
        g.translucent(19 + g.motion.tab.offset(82), 225, 82, 28, 8, WHITE, 44);
        for (i, name) in ["Lines", "Dot", "Ring", "Outline"].iter().enumerate() {
            self.hit(19 + i as i32 * 82, 222, 82, 34, Tab(i));
            g.center(
                60 + i as i32 * 82,
                239,
                name,
                14,
                1,
                if i == self.tab { INK } else { MUTED },
            );
        }
        let (k, label) = [
            (0, "Length"),
            (4, "Diameter"),
            (5, "Radius"),
            (7, "Thickness"),
        ][self.tab];
        self.slider(g, 20, 284, 328, label, k);
        self.slider(g, 20, 324, 328, "Opacity", 8);
        let l = self.cfg.current().design.layers[self.tab];
        for (i, c) in PALETTE.iter().copied().enumerate() {
            let x = 32 + 36 * i as i32;
            let hot = self.hit(x - 15, 348, 30, 30, Swatch(i));
            g.dot(x, 363, 11, c);
            if hot || l.rgb == c {
                g.circle(x, 363, 14, 1.8, if l.rgb == c { BLUE } else { WHITE });
            }
        }
        self.toggle(g, 306, 363, l.on, Layer);
        g.round_window();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn editor() -> Ui {
        let mut u = Ui::new(Config::default(), vec![Screen::default()]);
        u.shortcuts = [Some('X'), Some('N'), Some('E')];
        u
    }
    #[test]
    fn search_keyboard_and_empty_results() {
        let mut u = editor();
        u.click(Palette);
        for c in "pinprick".chars() {
            u.type_char(c);
        }
        assert_eq!(u.commands().len(), 1);
        u.enter();
        assert_eq!(u.cfg.selected, 1);
        assert_eq!(u.panel, Panel::Main);
        u.click(Palette);
        u.navigate(-1);
        assert_eq!(u.studio.row, u.commands().len() - 1);
        for c in "unknown".chars() {
            u.type_char(c);
        }
        u.enter();
        assert_eq!(u.panel, Panel::Commands);
        assert!(u.commands().is_empty());
        u.escape();
        assert_eq!(u.panel, Panel::Main);
    }
    #[test]
    fn compact_rail_and_modal_hits() {
        let mut u = editor();
        let mut g = Canvas::new(1.);
        u.draw(&mut g);
        assert_eq!(u.at(188, 40).action, Sidebar);
        u.click(Sidebar);
        u.draw(&mut g);
        assert_eq!(u.window_size(), (928, H));
        assert_eq!(g.inset, 152);
        assert_eq!(u.at(188, 176).action, Select(1));
        u.click(Settings);
        u.draw(&mut g);
        assert_eq!(u.at(800, 393).action, ReduceMotion);
        u.click(ReduceMotion);
        u.click(Confirm);
        assert!(u.cfg.reduce_motion);
        let saved: Config = serde_json::from_slice(&serde_json::to_vec(&u.cfg).unwrap()).unwrap();
        assert!(saved.compact && saved.reduce_motion);
        u.click(Lab(testing::Cmd::Open));
        assert_eq!(u.window_size(), (W, H));
        u.escape();
        assert_eq!(u.window_size(), (928, H));
    }
    #[test]
    fn gallery_then_mini_edit() {
        let mut u = editor();
        let mut g = Canvas::new(1.);
        u.click(Welcome);
        u.draw(&mut g);
        assert_eq!(u.at(510, 330).action, Choose(1));
        u.click(Choose(1));
        u.click(Confirm);
        assert_eq!(u.cfg.selected, 1);
        u.click(Mini);
        let mut mini = Canvas::sized(1., MINI.0, MINI.1);
        u.draw(&mut mini);
        assert_eq!(u.window_size(), MINI);
        assert_eq!(u.at(160, 284).action, Slide(4));
        u.adjust(4, 2);
        assert_eq!(u.cfg.current().design.v[4], 7);
        u.click(Cycle(-1));
        assert_eq!(u.cfg.selected, 0);
        assert!(u.studio.mini);
        u.click(Mini);
        assert!(!u.studio.mini);
    }
    #[test]
    fn sampling_is_not_applied_until_confirmed() {
        let mut u = editor();
        let old = u.cfg.current().design.clone();
        u.click(Picker);
        u.click(Dropper);
        u.escape();
        assert_eq!(u.panel, Panel::Color);
        u.click(Dropper);
        u.sample_done(0x4583c1);
        assert_eq!(u.cfg.current().design, old);
        u.click(Confirm);
        assert_eq!(u.cfg.current().design.layers[0].rgb, 0x4583c1);
    }
    #[test]
    fn preview_morph_never_changes_overlay() {
        use std::time::{Duration, Instant};
        let mut u = editor();
        let mut g = Canvas::new(1.);
        let start = Instant::now();
        g.motion.enabled = true;
        u.draw_at(&mut g, start);
        let from = u.cfg.current().design.clone();
        u.click(Select(1));
        let target = u.cfg.current().design.clone();
        u.draw_at(&mut g, start + Duration::from_secs(1));
        assert_eq!(g.motion.preview.as_ref().unwrap().0, from);
        u.draw_at(&mut g, start + Duration::from_millis(1060));
        let mid = &g.motion.preview.as_ref().unwrap().0;
        assert_ne!(mid, &from);
        assert_ne!(mid, &target);
        assert_eq!(u.cfg.overlay_design(Option::None), Some(&target));
        u.click(ReduceMotion);
        u.draw_at(&mut g, start + Duration::from_millis(1070));
        assert!(!g.motion.active && g.motion.preview.is_none());
    }
    #[test]
    fn studio_views() {
        let Some(dir) = std::env::var_os("PINPOINT_PREVIEWS") else {
            return;
        };
        let mut u = editor();
        let mut g = Canvas::new(1.);
        for (name, cmd) in [
            ("gallery", Welcome),
            ("commands", Palette),
            ("compact", Sidebar),
            ("compact-settings", Settings),
            ("mini", Mini),
        ] {
            u.escape();
            u.click(cmd);
            if u.studio.mini {
                g = Canvas::sized(1., MINI.0, MINI.1);
            }
            u.draw(&mut g);
            let area = tiny_skia::IntRect::from_xywh(
                g.inset,
                0,
                g.pix.width() - g.inset as u32,
                g.pix.height(),
            )
            .unwrap();
            g.pix
                .clone_rect(area)
                .unwrap()
                .save_png(std::path::PathBuf::from(&dir).join(format!("{name}.png")))
                .unwrap();
        }
    }
}
