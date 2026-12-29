use super::*;
use crate::games::GUIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Controls,
    Profile,
    Align,
    Guide,
}
impl View {
    pub fn header(self) -> (&'static str, i32, &'static str) {
        match self {
            Self::Controls => ("Gaming", 628, "Done"),
            Self::Profile => ("Game settings", 388, "Back"),
            Self::Align => ("Calibration", 516, "Done"),
            Self::Guide => ("Game guide", 454, "Back"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    Back,
    Hold,
    Wheel,
    Controller,
    Aim(i32),
    AimMode(usize),
    Key(i32),
    Guide,
    Browse(i32),
    Source,
    Profile(usize),
    Visible,
    Monitor(i32),
    Align,
    Restore,
    Reset,
    Inherit,
    Nudge(usize, i32),
}

#[derive(Default)]
pub struct State {
    pub installed: Vec<Target>,
    pub unavailable: [bool; 11],
    pub mouse_error: bool,
    pub connected: bool,
    profile: String,
    guide: usize,
    from_games: bool,
    original: Option<[i32; 2]>,
}

fn cycle(index: usize, step: i32, n: usize) -> usize {
    (index as i32 + step).rem_euclid(n as i32) as usize
}
fn fitted(g: &Canvas, text: &str, width: i32) -> String {
    let mut name = text.to_owned();
    if g.width(&name, 15, 1) > width {
        while g.width(&name, 15, 1) > width - 18 {
            name.pop();
        }
        name.push('…');
    }
    name
}

impl Ui {
    pub fn merge_installed(&mut self) {
        for game in &self.play.installed {
            if let Some(app) = self.apps.iter_mut().find(|app| app.id == game.id) {
                app.name = game.name.clone()
            } else {
                self.apps.push(game.clone());
            }
        }
        self.apps.sort_by_key(|app| {
            if self.cfg.assigned(&app.id).is_some() {
                0
            } else if self.play.installed.iter().any(|g| g.id == app.id) {
                1
            } else {
                2
            }
        });
    }

    fn game_mut(&mut self) -> Option<&mut Game> {
        self.cfg
            .presets
            .iter_mut()
            .flat_map(|p| &mut p.games)
            .find(|g| g.app.id == self.play.profile)
    }
    pub(super) fn alignment(&self) -> [i32; 2] {
        self.cfg
            .profile(&self.play.profile)
            .and_then(|g| g.offset)
            .unwrap_or(self.cfg.offset)
    }
    pub(super) fn set_alignment(&mut self, xy: Option<[i32; 2]>) {
        if self.play.profile.is_empty() {
            if let Some(v) = xy {
                self.cfg.offset = v;
            }
        } else if let Some(g) = self.game_mut() {
            g.offset = xy;
        }
    }
    fn aim_choice(&self) -> usize {
        if self.cfg.controls.hide_ads {
            1
        } else {
            self.cfg
                .presets
                .iter()
                .position(|p| p.aimed)
                .map_or(0, |i| i + 2)
        }
    }

    pub(super) fn play_command(&mut self, cmd: Command) {
        use Command::*;
        let selected = self.cfg.selected;
        match cmd {
            Open => {
                self.play.profile.clear();
                self.panel = Panel::Play(View::Controls);
            }
            Back => match self.panel {
                Panel::Play(View::Profile) => self.panel = Panel::Games,
                Panel::Play(View::Align) => {
                    self.panel = Panel::Play(if self.play.profile.is_empty() {
                        View::Controls
                    } else {
                        View::Profile
                    })
                }
                Panel::Play(View::Guide) if self.play.from_games => self.panel = Panel::Games,
                Panel::Play(View::Guide) => self.panel = Panel::Play(View::Controls),
                _ => self.dismiss(),
            },
            Hold => self.cfg.controls.hold ^= true,
            Wheel => self.cfg.controls.wheel ^= true,
            Controller => self.cfg.controls.controller ^= true,
            Key(step) => {
                let mut key = self.cfg.current().quick as usize;
                loop {
                    key = cycle(key, step, 10);
                    if key == 0 || !self.cfg.presets.iter().any(|p| p.quick == key as u8) {
                        break;
                    }
                }
                self.cfg.presets[selected].quick = key as u8;
            }
            Aim(step) => {
                if let Some(i) = self.cfg.presets.iter().position(|p| p.aimed) {
                    let next = cycle(i, step, self.cfg.presets.len());
                    self.cfg.presets[i].aimed = false;
                    self.cfg.presets[next].aimed = true;
                }
            }
            AimMode(mode) => {
                let next = if mode == 2 {
                    self.aim_choice()
                        .checked_sub(2)
                        .unwrap_or_else(|| (selected + 1) % self.cfg.presets.len())
                        + 2
                } else {
                    mode
                };
                self.cfg.controls.hide_ads = next == 1;
                for (i, p) in self.cfg.presets.iter_mut().enumerate() {
                    p.aimed = i + 2 == next;
                }
            }
            Profile(i) => {
                if let Some(app) = self.apps.get(i)
                    && self.cfg.assigned(&app.id).is_some()
                {
                    self.play.profile = app.id.clone();
                    self.panel = Panel::Play(View::Profile);
                }
            }
            Visible => {
                if let Some(game) = self.game_mut() {
                    game.hidden ^= true
                }
            }
            Monitor(step) => {
                let Some(game) = self.cfg.profile(&self.play.profile) else {
                    return;
                };
                let old = self
                    .screens
                    .iter()
                    .position(|s| s.id == game.monitor)
                    .map_or(0, |i| i + 1);
                let next = cycle(old, step, self.screens.len() + 1);
                let id = if next == 0 {
                    String::new()
                } else {
                    self.screens[next - 1].id.clone()
                };
                if let Some(game) = self.game_mut() {
                    game.monitor = id;
                }
            }
            Align => {
                self.play.original = if self.play.profile.is_empty() {
                    Some(self.cfg.offset)
                } else {
                    self.cfg.profile(&self.play.profile).and_then(|g| g.offset)
                };
                self.panel = Panel::Play(View::Align)
            }
            Nudge(axis, step) => self.adjust(9 + axis, step),
            Restore => self.set_alignment(self.play.original),
            Command::Reset => self.set_alignment(Some([0, 0])),
            Inherit => self.set_alignment(Option::None),
            Guide => {
                self.play.from_games = self.panel == Panel::Games;
                self.panel = Panel::Play(View::Guide);
            }
            Browse(step) => self.play.guide = cycle(self.play.guide, step, GUIDE.len()),
            Source => {
                if let Some(url) = GUIDE[self.play.guide].source {
                    crate::platform::open_url(url);
                }
            }
        }
    }

    fn choice(
        &mut self,
        g: &mut Canvas,
        y: i32,
        title: &str,
        label: &str,
        action: fn(i32) -> Command,
    ) {
        g.text(334, y, title, 15, 0, INK);
        g.translucent(498, y - 18, 248, 36, 9, 0x080809, 120);
        g.center(622, y, &fitted(g, label, 170), 15, 1, INK);
        for (x, step) in [(518, -1), (726, 1)] {
            if self.hit(x - 18, y - 18, 36, 36, Play(action(step))) {
                g.dot(x, y, 15, 0x364459);
            }
            g.line(
                &[
                    (x - 2 * step, y - 5),
                    (x + 3 * step, y),
                    (x - 2 * step, y + 5),
                ],
                1.8,
                BLUE,
            );
        }
    }
    pub(super) fn play_sheet(&mut self, g: &mut Canvas, y: i32, h: i32, view: View) {
        use Command::*;
        match view {
            View::Controls => {
                let key = self.cfg.current().quick;
                let label = if key == 0 {
                    "Off".into()
                } else if self.play.unavailable[key as usize - 1] {
                    format!("{key} unavailable")
                } else {
                    shortcut_label(char::from(b'0' + key))
                };
                let pix = &self.thumbs[self.cfg.selected].1;
                g.reticle(pix, 346, y + 84, g.s * (22. / pix.width() as f32).min(1.5));
                g.text(
                    370,
                    y + 84,
                    &fitted(g, &self.cfg.current().name, 345),
                    15,
                    1,
                    INK,
                );
                self.choice(g, y + 127, "Preset shortcut", &label, Key);
                g.rect(334, y + 166, 412, 1, 0, EDGE);
                let mode = self.aim_choice();
                g.text(334, y + 190, "While holding right click", 16, 1, INK);
                g.translucent(334, y + 210, 412, 36, 10, 0x080809, 120);
                for (i, (x, w, t)) in [
                    (337, 88, "Off"),
                    (425, 142, "Hide crosshair"),
                    (567, 176, "Switch preset"),
                ]
                .into_iter()
                .enumerate()
                {
                    let hot = self.hit(x, y + 210, w, 36, Play(AimMode(i)));
                    let on = i == mode.min(2);
                    if on || hot {
                        g.translucent(x, y + 213, w, 30, 8, WHITE, if on { 52 } else { 20 })
                    }
                    g.center(x + w / 2, y + 228, t, 14, 1, if on { INK } else { MUTED });
                }
                if mode >= 2 {
                    let preset = self.cfg.presets[mode - 2].name.clone();
                    self.choice(g, y + 273, "Aiming preset", &preset, Aim);
                }
                let hint = if self.play.mouse_error {
                    "Mouse input unavailable"
                } else if mode == 0 {
                    "Choose Switch preset to aim with a different crosshair."
                } else if mode == 1 {
                    "Release right click to show your crosshair again."
                } else if self.cfg.presets.len() == 1 {
                    "Add another preset to switch crosshairs while aiming."
                } else {
                    "Release right click to return to your original crosshair."
                };
                g.text(
                    334,
                    if mode >= 2 { y + 309 } else { y + 277 },
                    hint,
                    14,
                    0,
                    MUTED,
                );
                let footer = y + h - 61;
                let y = y + 64;
                for (i, (title, keys, cmd, on)) in [
                    (
                        "Hold to hide",
                        if cfg!(target_os = "macos") {
                            "Ctrl + Opt + H"
                        } else {
                            "Ctrl + Alt + H"
                        },
                        Hold,
                        self.cfg.controls.hold,
                    ),
                    (
                        "Crosshair wheel",
                        if cfg!(target_os = "macos") {
                            "Ctrl + Opt + W"
                        } else {
                            "Ctrl + Alt + W"
                        },
                        Wheel,
                        self.cfg.controls.wheel,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let yy = y + 279 + i as i32 * 44;
                    g.text(334, yy, title, 15, 0, INK);
                    let failed = on && self.play.unavailable[9 + i];
                    g.text(
                        548,
                        yy,
                        if failed { "Unavailable" } else { keys },
                        14,
                        1,
                        if failed { 0xff9a91 } else { MUTED },
                    );
                    self.toggle(g, 704, yy, on, Play(cmd));
                }
                g.text(
                    334,
                    y + 358,
                    if cfg!(target_os = "macos") {
                        "Hold Ctrl + Opt + W, move the mouse, then release W."
                    } else {
                        "Hold W with Ctrl + Alt, move the mouse, then release W."
                    },
                    14,
                    0,
                    MUTED,
                );
                g.rect(334, y + 384, 412, 1, 0, EDGE);
                g.text(334, y + 415, "Controller", 15, 0, INK);
                if self.cfg.controls.controller {
                    g.text(
                        548,
                        y + 415,
                        if self.play.connected {
                            "Connected"
                        } else {
                            "Waiting for pad"
                        },
                        14,
                        1,
                        MUTED,
                    );
                }
                self.toggle(
                    g,
                    704,
                    y + 415,
                    self.cfg.controls.controller,
                    Play(Controller),
                );
                g.text(
                    334,
                    y + 451,
                    if cfg!(target_os = "macos") {
                        "Hold Options or Menu and tap D-pad left or right."
                    } else {
                        "XInput  ·  Hold View / Back and tap D-pad left or right."
                    },
                    14,
                    0,
                    MUTED,
                );
                self.button(g, 334, footer, 132, "Calibrate", Play(Align), false);
                self.button(g, 478, footer, 138, "Game guide", Play(Guide), false);
            }
            View::Profile => {
                let Some(game) = self.cfg.profile(&self.play.profile) else {
                    return;
                };
                let visible = !game.hidden;
                let monitor = if game.monitor.is_empty() {
                    "Use default".to_owned()
                } else {
                    self.screens
                        .iter()
                        .position(|s| s.id == game.monitor)
                        .map_or("Disconnected".to_string(), |i| format!("Display {}", i + 1))
                };
                let xy = game.offset.map_or("Use default".into(), |[x, y]| {
                    format!("X  {x}     Y  {y} px")
                });
                g.text(334, y + 85, &fitted(g, &game.app.name, 390), 15, 1, MUTED);
                g.text(334, y + 133, "Show crosshair in this game", 15, 0, INK);
                self.toggle(g, 704, y + 133, visible, Play(Visible));
                self.choice(g, y + 184, "Monitor", &monitor, Monitor);
                g.text(
                    334,
                    y + 225,
                    "A fixed monitor overrides the game window’s center.",
                    14,
                    0,
                    MUTED,
                );
                g.rect(334, y + 251, 412, 1, 0, EDGE);
                g.text(334, y + 283, "Position", 15, 0, INK);
                g.text(746 - g.width(&xy, 15, 1), y + 283, &xy, 15, 1, MUTED);
                self.button(g, 334, y + h - 61, 132, "Calibrate", Play(Align), false);
                self.button(g, 478, y + h - 61, 138, "Use default", Play(Inherit), false);
            }
            View::Align => self.calibration(g, y, h),
            View::Guide => {
                let game = &GUIDE[self.play.guide];
                self.choice(g, y + 99, "Game", game.name, Browse);
                g.text(334, y + 161, game.mode, 17, 1, INK);
                for (i, line) in game.notes.iter().enumerate() {
                    g.text(334, y + 197 + i as i32 * 24, line, 14, 0, MUTED);
                }
                g.rect(334, y + 260, 412, 1, 0, EDGE);
                for (i, line) in [
                    if cfg!(target_os = "macos") {
                        "Pinpoint uses a separate macOS overlay window."
                    } else {
                        "Pinpoint draws over the Windows desktop."
                    },
                    "Exclusive fullscreen may cover it. If a game blocks",
                    "overlays, leave the crosshair off.",
                ]
                .iter()
                .enumerate()
                {
                    g.text(334, y + 296 + i as i32 * 23, line, 14, 0, MUTED);
                }
                if game.source.is_some() {
                    self.button(
                        g,
                        334,
                        y + h - 61,
                        168,
                        "Publisher guide",
                        Play(Source),
                        false,
                    );
                }
            }
        }
    }
    fn calibration(&mut self, g: &mut Canvas, y: i32, h: i32) {
        let [dx, dy] = self.alignment();
        let name = self
            .cfg
            .profile(&self.play.profile)
            .map_or("Default position", |p| p.app.name.as_str());
        g.text(334, y + 80, &fitted(g, name, 390), 15, 1, MUTED);
        let (x, cy) = (540, y + 185);
        g.rect(334, y + 108, 412, 154, 12, 0x151517);
        for i in -12..=12 {
            g.translucent(x + i * 16, cy - 72, 1, 145, 0, WHITE, 20);
        }
        for i in -4..=4 {
            g.translucent(x - 193, cy + i * 16, 387, 1, 0, WHITE, 20);
        }
        g.line(&[(x - 193, cy), (x + 193, cy)], 1., EDGE);
        g.line(&[(x, cy - 72), (x, cy + 72)], 1., EDGE);
        g.circle(x, cy, 16, 1., BLUE);
        let scale = 4.0f32
            .min(158. / dx.abs().max(1) as f32)
            .min(42. / dy.abs().max(1) as f32);
        let i = self
            .cfg
            .assigned(&self.play.profile)
            .unwrap_or(self.cfg.selected);
        let pix = &self.thumbs[i].1;
        g.reticle(
            pix,
            x + (dx as f32 * scale).round() as i32,
            cy + (dy as f32 * scale).round() as i32,
            g.s * (60. / pix.width() as f32).min(2.),
        );
        self.slider(g, 334, y + 304, 412, "Offset X", 9);
        self.slider(g, 334, y + 352, 412, "Offset Y", 10);
        g.text(
            334,
            y + 402,
            "Arrow keys move 1 px. Hold Shift to move 10 px.",
            14,
            0,
            MUTED,
        );
        self.button(
            g,
            334,
            y + h - 61,
            132,
            "Center",
            Play(Command::Reset),
            false,
        );
        self.button(
            g,
            478,
            y + h - 61,
            138,
            "Revert",
            Play(Command::Restore),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn editor() -> Ui {
        Ui::new(
            Config::default(),
            vec![Screen {
                id: "primary".into(),
                w: 2560,
                h: 1440,
                ..Default::default()
            }],
        )
    }
    #[test]
    fn undo_preserves_exclusive_aim_modes() {
        let mut u = editor();
        u.click(Play(Command::AimMode(1)));
        u.checkpoint();
        u.click(Play(Command::AimMode(2)));
        u.checkpoint();
        assert_eq!(u.aim_choice(), 3);
        u.click(Undo);
        assert_eq!(u.aim_choice(), 1);
        assert!(u.cfg.presets.iter().all(|p| !p.aimed));
        u.click(Undo);
        assert_eq!(u.aim_choice(), 0);
        u.click(Redo);
        assert_eq!(u.aim_choice(), 1);
    }
    #[test]
    fn shortcuts_follow_design_and_duplicates_start_free() {
        let mut u = editor();
        u.click(Play(Command::Key(1)));
        u.click(Select(1));
        u.click(Play(Command::Key(1)));
        assert_eq!(u.cfg.current().quick, 2);
        u.click(Play(Command::AimMode(2)));
        u.click(Play(Command::Aim(-1)));
        u.cfg.presets.swap(1, 2);
        assert_eq!(u.cfg.presets[2].quick, 2);
        assert_eq!(u.cfg.sight(Option::None, Option::None, true), Some(2));
        u.click(Select(2));
        u.click(Add);
        assert!(!u.cfg.current().aimed);
        assert_eq!(u.cfg.current().quick, 0);
    }
    #[test]
    fn legacy_game_reassign_and_visibility_take_priority_over_ads() {
        let mut data = serde_json::to_value(Config::default()).unwrap();
        data.as_object_mut().unwrap().remove("controls");
        data["presets"][0]["games"] = serde_json::json!([{"id":"test","name":"Example"}]);
        let mut cfg: Config = serde_json::from_value(data).unwrap();
        cfg.selected = 1;
        cfg.presets[2].aimed = true;
        let front = Some("test");
        assert_eq!(cfg.sight(front, Some(1), true), Some(2));
        assert_eq!(cfg.sight(front, Some(1), false), Some(1));
        assert_eq!(cfg.sight(front, Option::None, false), Some(0));
        cfg.presets[0].games[0].hidden = true;
        cfg.toggle_game(Target {
            id: "test".into(),
            name: "Example".into(),
        });
        assert_eq!(cfg.assigned("test"), Some(1));
        assert_eq!(cfg.sight(front, Some(2), true), Option::None);
        cfg.controls.hide_ads = true;
        assert_eq!(cfg.sight(Option::None, Option::None, true), Option::None);
        assert_eq!(cfg.sight(Option::None, Option::None, false), Some(1));
    }
    #[test]
    fn profile_controls_and_calibration_are_isolated() {
        let mut u = editor();
        let mut g = Canvas::new(1.);
        g.motion.enabled = false;
        u.play.installed = vec![Target {
            name: "Counter-Strike 2".into(),
            id: "game".into(),
        }];
        u.set_apps(vec![Target {
            name: "Other".into(),
            id: "other".into(),
        }]);
        for (x, y, expected) in [
            (80, 608, Play(Command::Open)),
            (724, 395, Play(Command::Hold)),
            (724, 439, Play(Command::Wheel)),
            (724, 531, Play(Command::Controller)),
            (726, 179, Play(Command::Key(1))),
            (510, 280, Play(Command::AimMode(1))),
            (688, 637, Confirm),
            (80, 528, Profiles),
            (410, 291, Pick(0)),
            (724, 291, Play(Command::Profile(0))),
            (720, 305, Play(Command::Visible)),
            (726, 356, Play(Command::Monitor(1))),
            (380, 518, Play(Command::Align)),
        ] {
            u.draw(&mut g);
            let hit = u.at(x, y);
            assert_eq!(hit.action, expected);
            u.press(hit, x, y);
        }
        assert!(
            u.cfg.controls.hold
                && u.cfg.controls.wheel
                && u.cfg.controls.controller
                && u.cfg.controls.hide_ads
        );
        assert_eq!(u.cfg.current().quick, 1);
        u.click(Play(Command::Nudge(0, 10)));
        u.click(Play(Command::Nudge(1, -1)));
        let game = u.cfg.profile("game").unwrap();
        assert_eq!(game.offset, Some([10, -1]));
        assert!(game.hidden);
        assert_eq!(game.monitor, "primary");
        assert_eq!(u.cfg.offset, [0, 0]);
        u.click(Play(Command::Restore));
        assert_eq!(u.cfg.profile("game").unwrap().offset, Option::None);
        u.escape();
        assert_eq!(u.panel, Panel::Play(View::Profile));
        let cfg: Config = serde_json::from_slice(&serde_json::to_vec(&u.cfg).unwrap()).unwrap();
        assert!(cfg == u.cfg);
    }
    #[test]
    fn gaming_views() {
        let Some(dir) = std::env::var_os("PINPOINT_PREVIEWS") else {
            return;
        };
        let mut u = editor();
        let mut g = Canvas::new(1.);
        g.motion.enabled = false;
        u.shortcuts = [Some('X'), Some('N'), Some('E')];
        u.set_apps(vec![Target {
            name: "Counter-Strike 2".into(),
            id: "game".into(),
        }]);
        u.click(Profiles);
        u.click(Pick(0));
        u.cfg.controls.hold = true;
        u.cfg.controls.wheel = true;
        u.click(Play(Command::Key(1)));
        u.click(Play(Command::AimMode(2)));
        for (name, cmd) in [
            ("profile", Command::Profile(0)),
            ("calibration", Command::Align),
            ("gaming", Command::Open),
            ("guide", Command::Guide),
        ] {
            u.click(Play(cmd));
            u.draw(&mut g);
            g.pix
                .save_png(std::path::PathBuf::from(&dir).join(format!("{name}.png")))
                .unwrap();
        }
    }
}
