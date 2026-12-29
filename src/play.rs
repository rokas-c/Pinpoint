use super::*;
use windows_sys::Win32::UI::Input::{XboxController::*, *};

pub(super) const KEY_BASE: usize = 10;
pub(super) const HOLD_TIMER: usize = 6;
pub(super) const PAD_TIMER: usize = 7;
pub(super) const DISCOVERED: u32 = WM_APP + 18;
const KEYS: &[u8; 11] = b"123456789HW";

#[derive(Default)]
pub(super) struct Runtime {
    keys: [bool; 11],
    mouse: bool,
    controller: bool,
    pads: [Option<u16>; 4],
    next_probe: Option<std::time::Instant>,
    scan: Option<std::sync::mpsc::Receiver<Vec<Target>>>,
    pub front: HWND,
    pub manual: Option<usize>,
    pub holding: bool,
    pub aiming: bool,
    pub wheel: Option<Wheel>,
}

pub(super) fn placement(
    cfg: &Config,
    screens: &[Screen],
    id: Option<&str>,
    client: impl FnOnce() -> Option<(i32, i32)>,
) -> Option<(i32, i32)> {
    let game = id.and_then(|id| cfg.profile(id));
    let fixed = game
        .filter(|g| !g.monitor.is_empty())
        .and_then(|g| screens.iter().find(|m| m.id == g.monitor));
    let (x, y) = if cfg.target.is_some() && fixed.is_none() {
        client()?
    } else {
        let m = fixed.unwrap_or(&screens[cfg.screen]);
        (m.x + m.w / 2, m.y + m.h / 2)
    };
    let [dx, dy] = game.and_then(|g| g.offset).unwrap_or(cfg.offset);
    Some((x + dx, y + dy))
}

#[derive(Default)]
pub(super) struct Wheel {
    canvas: Option<Canvas>,
    delta: [f32; 2],
    selected: Option<usize>,
    painted: Option<usize>,
    base: usize,
}
impl Wheel {
    fn point(&mut self, dx: i32, dy: i32, count: usize) {
        let x = self.delta[0] + dx as f32;
        let y = self.delta[1] + dy as f32;
        let length = x.hypot(y);
        let k = (85. / length).min(1.);
        self.delta = [x * k, y * k];
        self.selected = if length < 12. {
            None
        } else {
            let turn = x.atan2(-y) / std::f32::consts::TAU;
            Some(((turn * count as f32).round() as i32).rem_euclid(count as i32) as usize)
        };
    }
    fn paint(&mut self, cfg: &Config, index: usize, scale: f32) -> &tiny_skia::Pixmap {
        let g = self
            .canvas
            .get_or_insert_with(|| Canvas::sized(scale, 384, 384));
        g.pix.fill(tiny_skia::Color::TRANSPARENT);
        g.translucent(2, 2, 380, 380, 190, 0x141418, 232);
        g.circle(192, 192, 189, 1., 0x59595d);
        g.circle(192, 192, 130, 1., 0x47474a);
        for (i, p) in cfg.presets.iter().enumerate() {
            let theta = i as f32 * std::f32::consts::TAU / cfg.presets.len() as f32;
            let (x, y) = (
                192 + (theta.sin() * 130.).round() as i32,
                192 - (theta.cos() * 130.).round() as i32,
            );
            g.dot(x, y, 34, if i == index { 0x295880 } else { 0x303035 });
            g.circle(
                x,
                y,
                34,
                if i == index { 2. } else { 1. },
                if i == index { draw::BLUE } else { draw::EDGE },
            );
            let pix = p.design.raster();
            g.reticle(&pix, x, y, g.s * (42. / pix.width() as f32).min(3.));
        }
        let name = &cfg.presets[index].name;
        let mut size = 19;
        while size > 10 && g.width(name, size, 1) > 176 {
            size -= 1;
        }
        g.center(
            192,
            168,
            &format!("{}  /  {}", index + 1, cfg.presets.len()),
            14,
            1,
            draw::BLUE,
        );
        g.center(192, 193, name, size, 1, draw::INK);
        g.center(192, 221, "Release W to select", 13, 0, draw::MUTED);
        self.painted = Some(index);
        &g.pix
    }
}

fn pad_step(previous: u16, buttons: u16) -> i32 {
    if buttons & XINPUT_GAMEPAD_BACK == 0 {
        return 0;
    }
    let pressed = buttons & !previous;
    i32::from(pressed & XINPUT_GAMEPAD_DPAD_RIGHT != 0)
        - i32::from(pressed & XINPUT_GAMEPAD_DPAD_LEFT != 0)
}

impl Host {
    pub(super) unsafe fn scan_games(&mut self) {
        if self.play.scan.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let editor = self.editor as usize;
        self.play.scan = Some(rx);
        std::thread::spawn(move || {
            if tx.send(crate::games::discover()).is_ok() {
                unsafe {
                    PostMessageW(editor as HWND, DISCOVERED, 0, 0);
                }
            }
        });
    }
    pub(super) fn finish_scan(&mut self) {
        if let Some(rx) = self.play.scan.take()
            && let Ok(found) = rx.try_recv()
        {
            self.ui.play.installed = found;
            if self.ui.panel == ui::Panel::Games {
                self.ui.merge_installed();
                unsafe {
                    self.redraw();
                }
            }
        }
    }

    pub(super) unsafe fn sync_controls(&mut self) {
        let cfg = &self.ui.cfg;
        let mut wanted = [false; 11];
        for p in &cfg.presets {
            if (1..=9).contains(&p.quick) {
                wanted[p.quick as usize - 1] = true;
            }
        }
        wanted[9] = cfg.controls.hold;
        wanted[10] = cfg.controls.wheel;
        for (i, &on) in wanted.iter().enumerate() {
            if self.play.keys[i] == on {
                continue;
            }
            let id = (i + KEY_BASE) as i32;
            self.play.keys[i] = on;
            self.ui.play.unavailable[i] = if on {
                RegisterHotKey(
                    self.editor,
                    id,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    KEYS[i] as u32,
                ) == 0
            } else {
                UnregisterHotKey(self.editor, id);
                false
            };
        }
        if self.play.controller != cfg.controls.controller {
            self.play.controller = cfg.controls.controller;
            self.play.pads = [None; 4];
            self.play.next_probe = None;
            self.ui.play.connected = false;
            if self.play.controller {
                SetTimer(self.editor, PAD_TIMER, 32, None);
            } else {
                KillTimer(self.editor, PAD_TIMER);
            }
        }
        if !cfg.controls.hold || !cfg.enabled {
            self.play.holding = false;
        }
        if !cfg.controls.wheel || !cfg.enabled || self.ui.panel != ui::Panel::Main {
            self.play.wheel = None;
        }
        let ads = cfg.enabled && (cfg.controls.hide_ads || cfg.presets.iter().any(|p| p.aimed));
        if !ads {
            self.play.aiming = false;
        }
        self.track_mouse(ads || self.play.wheel.is_some());
    }

    unsafe fn track_mouse(&mut self, enable: bool) {
        if enable == self.play.mouse {
            if !enable {
                self.ui.play.mouse_error = false;
            }
            return;
        }
        let device = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: if enable {
                RIDEV_INPUTSINK
            } else {
                RIDEV_REMOVE
            },
            hwndTarget: if enable { self.editor } else { null_mut() },
        };
        let ok = RegisterRawInputDevices(&device, 1, size_of_val(&device) as u32) != 0;
        self.ui.play.mouse_error = !ok;
        if ok {
            self.play.mouse = enable;
        }
    }

    pub(super) unsafe fn stop_controls(&mut self) {
        for (i, &enabled) in self.play.keys.iter().enumerate() {
            if enabled {
                UnregisterHotKey(self.editor, (KEY_BASE + i) as i32);
            }
        }
        self.track_mouse(false);
        KillTimer(self.editor, HOLD_TIMER);
        KillTimer(self.editor, PAD_TIMER);
    }

    pub(super) unsafe fn game_key(&mut self, key: usize) {
        let slot = key - KEY_BASE;
        if self.play.keys.get(slot) != Some(&true) || self.ui.play.unavailable[slot] {
            return;
        }
        if slot < 9 {
            if let Some(i) = self
                .ui
                .cfg
                .presets
                .iter()
                .position(|p| p.quick as usize == slot + 1)
            {
                self.quick_switch(0, Some(i));
            }
            return;
        }
        self.sync();
        if !self.ui.cfg.enabled {
            return;
        }
        if slot == 9 {
            self.cancel_wheel();
            self.play.holding = true;
        } else if !self.play.holding && self.ui.panel == ui::Panel::Main && self.ui.drag.is_none() {
            self.play.wheel = Some(Wheel::default());
        }
        SetTimer(self.editor, HOLD_TIMER, 15, None);
        self.sync();
    }
    pub(super) unsafe fn quick_switch(&mut self, step: i32, to: Option<usize>) {
        if self.ui.panel != ui::Panel::Main || self.ui.drag.is_some() {
            return;
        }
        let front = GetForegroundWindow();
        let cfg = &self.ui.cfg;
        let game = target_for(front).and_then(|a| cfg.assigned(&a.id));
        let current = game.map_or(cfg.selected, |i| {
            if self.play.front == front {
                self.play.manual.unwrap_or(i)
            } else {
                i
            }
        });
        let next = to.unwrap_or_else(|| {
            (current as i32 + step).rem_euclid(cfg.presets.len() as i32) as usize
        });
        if next >= cfg.presets.len() {
            return;
        }
        if game.is_some() {
            // Don't rewrite the game's permanent binding or the desktop fallback.
            self.play.front = front;
            self.play.manual = Some(next);
            self.sync()
        } else {
            self.ui.click(Action::Select(next));
            self.changed()
        }
    }
    pub(super) unsafe fn controller(&mut self) {
        if !self.play.controller {
            return;
        }
        let mut connected = false;
        // XInput can be costly for vacant slots. Only poll live devices at input rate.
        let now = std::time::Instant::now();
        let probe = self.play.next_probe.is_none_or(|t| t <= now);
        if probe {
            self.play.next_probe = Some(now + std::time::Duration::from_secs(1));
        }
        for i in 0..4 {
            if !probe && self.play.pads[i].is_none() {
                continue;
            }
            let mut state: XINPUT_STATE = zeroed();
            if XInputGetState(i as u32, &mut state) != 0 {
                self.play.pads[i] = None;
                continue;
            }
            connected = true;
            let buttons = state.Gamepad.wButtons;
            let step = pad_step(self.play.pads[i].unwrap_or(buttons), buttons);
            self.play.pads[i] = Some(buttons);
            if step != 0 {
                self.quick_switch(step, None);
            }
        }
        if connected != self.ui.play.connected || !connected {
            SetTimer(
                self.editor,
                PAD_TIMER,
                if connected { 32 } else { 1500 },
                None,
            );
            if self.ui.play.connected != connected {
                self.ui.play.connected = connected;
                self.redraw();
            }
        }
    }
    pub(super) unsafe fn mouse_input(&mut self, l: LPARAM) {
        if !self.play.mouse {
            return;
        }
        let mut raw: RAWINPUT = zeroed();
        let mut len = size_of::<RAWINPUT>() as u32;
        if GetRawInputData(
            l as HRAWINPUT,
            RID_INPUT,
            (&mut raw as *mut RAWINPUT).cast(),
            &mut len,
            size_of::<RAWINPUTHEADER>() as u32,
        ) == u32::MAX
            || raw.header.dwType != RIM_TYPEMOUSE
        {
            return;
        }
        let m = raw.data.mouse;
        let b = m.Anonymous.Anonymous;
        let flags = b.usButtonFlags as u32;
        if let Some(wheel) = &mut self.play.wheel {
            let n = self.ui.cfg.presets.len();
            if flags & RI_MOUSE_WHEEL != 0 {
                let base = wheel
                    .selected
                    .or(wheel.painted)
                    .unwrap_or(self.ui.cfg.selected) as i32;
                wheel.selected = Some(
                    (base - (b.usButtonData as i16).signum() as i32).rem_euclid(n as i32) as usize,
                );
                wheel.delta = [0., 0.];
            } else if m.usFlags & MOUSE_MOVE_ABSOLUTE == 0 && (m.lLastX != 0 || m.lLastY != 0) {
                wheel.point(m.lLastX, m.lLastY, n);
            }
        }
        if flags & (RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_UP) != 0 {
            self.play.aiming = flags & RI_MOUSE_RIGHT_BUTTON_DOWN != 0;
            if self.play.aiming {
                SetTimer(
                    self.editor,
                    HOLD_TIMER,
                    if self.play.wheel.is_some() || self.play.holding {
                        15
                    } else {
                        150
                    },
                    None,
                );
            }
            self.sync();
        }
    }
    pub(super) unsafe fn cancel_wheel(&mut self) {
        if self.play.wheel.take().is_some() {
            self.sync_controls();
        }
    }
    pub(super) unsafe fn release_keys(&mut self) {
        let mut changed = false;
        if self.play.aiming && GetAsyncKeyState(VK_RBUTTON as i32) >= 0 {
            self.play.aiming = false;
            changed = true;
        }
        if self.play.holding && GetAsyncKeyState(VK_H as i32) >= 0 {
            self.play.holding = false;
            changed = true;
        }
        if let Some(wheel) = &self.play.wheel {
            if self.play.front != GetForegroundWindow() || GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                self.cancel_wheel();
                changed = true;
            } else if GetAsyncKeyState(VK_W as i32) >= 0 {
                let pick = wheel.selected;
                self.cancel_wheel();
                if let Some(i) = pick {
                    self.quick_switch(0, Some(i));
                }
                changed = true;
            } else if Some(wheel.selected.unwrap_or(wheel.base)) != wheel.painted {
                changed = true;
            }
        }
        if changed {
            self.sync();
        }
        if !self.play.holding && self.play.wheel.is_none() && !self.play.aiming {
            KillTimer(self.editor, HOLD_TIMER);
        }
    }
    pub(super) unsafe fn show_wheel(&mut self, x: i32, y: i32, base: usize) {
        let Some(wheel) = self.play.wheel.as_mut() else {
            return;
        };
        wheel.base = base;
        let i = wheel
            .selected
            .unwrap_or(base)
            .min(self.ui.cfg.presets.len() - 1);
        if wheel.painted != Some(i) {
            let pix = wheel.paint(&self.ui.cfg, i, self.scale);
            if upload_overlay(self.overlay, x, y, pix) {
                self.last = None;
                SetWindowPos(
                    self.overlay,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_position_survives_disconnect_and_respects_client() {
        let mut cfg = Config {
            offset: [8, 1],
            ..Default::default()
        };
        let target = Target {
            name: "Game".into(),
            id: "game".into(),
        };
        cfg.toggle_game(target.clone());
        let profile = &mut cfg.presets[0].games[0];
        profile.offset = Some([-3, 6]);
        profile.monitor = "external".into();
        let screens = [
            Screen {
                w: 1920,
                h: 1080,
                id: "main".into(),
                ..Default::default()
            },
            Screen {
                w: 1280,
                h: 720,
                x: -1280,
                id: "external".into(),
                ..Default::default()
            },
        ];
        assert_eq!(placement(&cfg, &screens, None, || None), Some((968, 541)));
        assert_eq!(
            placement(&cfg, &screens, Some("game"), || None),
            Some((-643, 366))
        );
        assert_eq!(
            placement(&cfg, &screens[..1], Some("game"), || None),
            Some((957, 546))
        );
        cfg.target = Some(target);
        assert_eq!(
            placement(&cfg, &screens[..1], Some("game"), || Some((200, 300))),
            Some((197, 306))
        );
        assert_eq!(
            placement(&cfg, &screens, Some("game"), || None),
            Some((-643, 366))
        );
    }
    #[test]
    fn controller_uses_chord_and_one_event_per_press() {
        let back = XINPUT_GAMEPAD_BACK;
        let right = XINPUT_GAMEPAD_DPAD_RIGHT;
        let left = XINPUT_GAMEPAD_DPAD_LEFT;
        assert_eq!(pad_step(0, right), 0);
        assert_eq!(pad_step(back, back | right), 1);
        assert_eq!(pad_step(back | right, back | right), 0);
        assert_eq!(pad_step(back | right, back | left), -1);
        assert_eq!(pad_step(back | left, 0), 0);
    }
    #[test]
    fn wheel_direction_dead_zone_and_render() {
        for (x, y, want) in [
            (0, 0, None),
            (8, 1, None),
            (0, -50, Some(0)),
            (100, 0, Some(1)),
            (0, 200, Some(2)),
            (-50, 0, Some(3)),
        ] {
            let mut wheel = Wheel::default();
            wheel.point(x, y, 4);
            assert_eq!(wheel.selected, want);
        }
        let mut wheel = Wheel::default();
        let cfg = Config::default();
        let pix = wheel.paint(&cfg, 1, 1.);
        assert_eq!(pix.pixel(0, 0).unwrap().alpha(), 0);
        assert!(pix.pixel(192, 192).unwrap().alpha() > 200);
        if let Some(dir) = std::env::var_os("PINPOINT_PREVIEWS") {
            pix.save_png(std::path::PathBuf::from(dir).join("wheel.png"))
                .unwrap();
        }
    }
}
