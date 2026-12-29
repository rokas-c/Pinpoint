//! AppKit calls these entry points serially from the main thread. The host
//! copies every returned bitmap synchronously before another UI call.
use crate::{
    draw::Canvas,
    model::{Config, Design, Target},
    ui::{Action, Panel, Screen, Ui},
};
use std::{
    cell::RefCell,
    ffi::{CStr, c_char},
    ptr,
};
use tiny_skia::Pixmap;

struct App {
    ui: Ui,
    canvas: Option<Canvas>,
    sprite: Option<(Design, Pixmap)>,
    saved: Config,
    play: Play,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
fn with<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP.with(|a| f(a.borrow_mut().as_mut().unwrap()))
}
unsafe extern "C" {
    fn pp_copy(text: *const c_char) -> i32;
    fn pp_paste(buf: *mut c_char, capacity: usize) -> i32;
    fn pp_open_url(url: *const c_char) -> i32;
    fn pp_update_ready();
    fn pp_run(test: i32) -> i32;
}
pub fn copy_code(code: &str) -> bool {
    std::ffi::CString::new(code).is_ok_and(|s| unsafe { pp_copy(s.as_ptr()) != 0 })
}
pub fn paste_code() -> Option<String> {
    let mut buf = [0 as c_char; 256];
    unsafe {
        if pp_paste(buf.as_mut_ptr(), buf.len()) == 0 {
            return None;
        }
        CStr::from_ptr(buf.as_ptr())
            .to_str()
            .ok()
            .map(str::to_owned)
    }
}
pub fn open_release() -> bool {
    open_url("https://github.com/rokas-c/Pinpoint/releases/latest")
}
pub fn open_url(url: &'static str) -> bool {
    std::ffi::CString::new(url).is_ok_and(|s| unsafe { pp_open_url(s.as_ptr()) != 0 })
}
pub fn update_ready() {
    unsafe { pp_update_ready() }
}
pub fn run() {
    let test = std::env::args().any(|a| a == "--smoke-test");
    let cfg = if test {
        Config::default()
    } else {
        Config::load()
    };
    let selected = cfg.screen.min(127);
    let mut ui = Ui::new(cfg.clone(), vec![Screen::default(); selected + 1]);
    if !test && !Config::path().exists() {
        ui.click(Action::Welcome);
    }
    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            ui,
            play: Play::default(),
            canvas: None,
            sprite: None,
            saved: cfg,
        })
    });
    let result = unsafe { pp_run(test as i32) };
    if result != 0 {
        std::process::exit(result)
    }
}
#[unsafe(no_mangle)]
extern "C" fn pp_screen(i: usize, count: usize, w: i32, h: i32, hz: u32, uuid: *const c_char) {
    with(|app| {
        app.ui.screens.resize(count, Screen::default());
        let id = if uuid.is_null() {
            format!("screen-{i}")
        } else {
            unsafe { CStr::from_ptr(uuid) }
                .to_string_lossy()
                .into_owned()
        };
        app.ui.screens[i] = Screen { w, h, id, hz };
        if i + 1 == count {
            crate::ui::resolve_display(&mut app.ui.cfg, &app.ui.screens)
        }
    })
}
#[unsafe(no_mangle)]
extern "C" fn pp_binding(i: usize, ch: u32) {
    with(|app| app.ui.shortcuts[i] = char::from_u32(ch).filter(|c| *c != '\0'))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn pp_image(scale: f32, out: *mut i32, animate: i32) -> *const u8 {
    with(|app| {
        if scale <= 0. {
            app.canvas = None;
            app.ui.release_previews();
            app.ui.testing.pause();
            return ptr::null();
        }
        let (w, h) = if app.ui.studio.mini {
            crate::ui::studio::MINI
        } else {
            (crate::draw::W, crate::draw::H)
        };
        if app.canvas.as_ref().is_none_or(|g| {
            g.s != scale
                || g.pix.width() != (w as f32 * scale).round() as u32
                || g.inset != (app.ui.inset() as f32 * scale).round() as i32
        }) {
            app.canvas = Some(if app.ui.studio.mini {
                Canvas::sized(scale, w, h)
            } else {
                Canvas::new(scale)
            })
        }
        let g = app.canvas.as_mut().unwrap();
        g.motion.enabled = animate != 0;
        app.ui.draw(g);
        unsafe {
            out.write(g.pix.width() as i32);
            out.add(1).write(g.pix.height() as i32);
            out.add(2).write(g.motion.active as i32);
            out.add(3).write(g.inset);
        }
        g.pix.data().as_ptr()
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn pp_app(id: *const c_char, name: *const c_char) {
    with(|app| {
        if id.is_null() {
            app.ui.apps.clear()
        } else if name.is_null() {
            let list = std::mem::take(&mut app.ui.apps);
            app.ui.set_apps(list)
        } else {
            let read = |p| unsafe { CStr::from_ptr(p) }.to_string_lossy().to_string();
            app.ui.apps.push(Target {
                id: read(id),
                name: read(name),
            })
        }
    })
}
#[derive(Default)]
struct Play {
    front: String,
    manual: Option<usize>,
    aiming: bool,
    holding: bool,
    wheel: Option<crate::wheel::Wheel>,
}
impl App {
    fn quick(&mut self, step: i32, slot: Option<usize>) {
        let u = &mut self.ui;
        if u.panel != Panel::Main || u.drag.is_some() {
            return;
        }
        let game = u.cfg.assigned(&self.play.front);
        let index = self.play.manual.or(game).unwrap_or(u.cfg.selected);
        let next = slot.unwrap_or_else(|| {
            (index as i32 + step).rem_euclid(u.cfg.presets.len() as i32) as usize
        });
        if game.is_some() {
            self.play.manual = Some(next)
        } else {
            u.click(Action::Select(next))
        }
        u.checkpoint();
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pp_layout(out: *mut i32) {
    with(|app| {
        let u = &app.ui;
        let (w, h) = u.window_size();
        let data = [
            w,
            h,
            u.inset(),
            u.studio.mini as i32,
            (u.panel == Panel::Testing) as i32,
        ];
        unsafe { ptr::copy_nonoverlapping(data.as_ptr(), out, data.len()) }
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pp_overlay(
    out: *mut i32,
    front: *const c_char,
    focused: i32,
    scale: f32,
) -> *const u8 {
    with(|app| {
        let cfg = &app.ui.cfg;
        let id = if front.is_null() {
            ""
        } else {
            unsafe { CStr::from_ptr(front) }.to_str().unwrap_or("")
        };
        let p = &mut app.play;
        if p.front != id {
            p.front = id.to_owned();
            p.manual = None;
            p.wheel = None;
        }
        if !cfg.enabled || app.ui.panel != Panel::Main {
            p.wheel = None
        }
        if p.holding
            || (focused != 0 && app.ui.panel == Panel::Testing)
            || app.ui.panel == Panel::Sampling
        {
            return ptr::null();
        }
        let Some(index) = cfg.sight(Some(id), p.manual, p.aiming && p.wheel.is_none()) else {
            return ptr::null();
        };
        let game = cfg.profile(id);
        let fixed = game
            .filter(|g| !g.monitor.is_empty())
            .and_then(|g| app.ui.screens.iter().position(|m| m.id == g.monitor));
        let [dx, dy] = game.and_then(|g| g.offset).unwrap_or(cfg.offset);
        let wheel = p.wheel.is_some();
        let pix = if let Some(w) = &mut p.wheel {
            w.base = index;
            let pick = w
                .selected
                .filter(|i| *i < cfg.presets.len())
                .unwrap_or(index);
            w.paint(cfg, pick, scale)
        } else {
            let d = &cfg.presets[index].design;
            if app.sprite.as_ref().is_none_or(|(last, _)| d != last) {
                app.sprite = Some((d.clone(), d.raster()));
            }
            &app.sprite.as_ref().unwrap().1
        };
        let v = [
            fixed.unwrap_or(cfg.screen) as i32,
            dx,
            dy,
            pix.width() as i32,
            (cfg.target.is_some() && fixed.is_none()) as i32,
            wheel as i32,
        ];
        unsafe { ptr::copy_nonoverlapping(v.as_ptr(), out, v.len()) }
        pix.data().as_ptr()
    })
}

#[unsafe(no_mangle)]
extern "C" fn pp_controls() -> u32 {
    with(|app| {
        let cfg = &app.ui.cfg;
        let c = &cfg.controls;
        let mut flags = (c.hold as u32) << 9 | (c.wheel as u32) << 10 | (c.controller as u32) << 11;
        for preset in &cfg.presets {
            if preset.quick > 0 {
                flags |= 1 << (preset.quick - 1)
            }
        }
        if cfg.enabled && (c.hide_ads || cfg.presets.iter().any(|p| p.aimed)) {
            flags |= 1 << 12
        }
        if app.play.wheel.is_some() {
            flags |= 1 << 13
        }
        flags
    })
}

// Carbon supplies both press and release for the registered shortcuts.
// Mouse and gamepad callbacks only run while the corresponding control is active.
#[unsafe(no_mangle)]
extern "C" fn pp_game(key: i32, x: i32, y: i32) -> i32 {
    with(|app| {
        let cfg = &app.ui.cfg;
        let p = &mut app.play;
        match key {
            0..=8 if x != 0 => {
                if let Some(i) = cfg.presets.iter().position(|v| v.quick as i32 == key + 1) {
                    app.quick(0, Some(i));
                    return 1;
                }
                return 0;
            }
            9 => {
                p.holding = x != 0 && cfg.controls.hold;
                if p.holding {
                    p.wheel = None
                }
            }
            10 if x != 0 => {
                if !cfg.enabled
                    || !cfg.controls.wheel
                    || p.holding
                    || app.ui.panel != Panel::Main
                    || app.ui.drag.is_some()
                {
                    return 0;
                }
                p.wheel = Some(Default::default())
            }
            10 => {
                if let Some(i) = p
                    .wheel
                    .take()
                    .and_then(|w| w.selected)
                    .filter(|i| *i < cfg.presets.len())
                {
                    app.quick(0, Some(i));
                    return 1;
                }
            }
            11 => {
                p.aiming = x != 0;
            }
            12 => {
                if !cfg.controls.controller {
                    return 0;
                }
                app.quick(x, None);
                return 1;
            }
            13 | 14 => {
                let Some(w) = &mut p.wheel else { return 0 };
                let n = cfg.presets.len();
                if key == 13 {
                    w.point(x, y, n)
                } else {
                    w.selected = Some(
                        (w.selected.unwrap_or(w.base) as i32 + x).rem_euclid(n as i32) as usize,
                    );
                    w.delta = [0., 0.];
                }
                if Some(w.selected.unwrap_or(w.base)) == w.painted {
                    return 0;
                }
            }
            15 => p.wheel = None,
            16 => {
                app.ui.play.connected = x != 0;
                return 5;
            }
            17 => {
                for (i, missing) in app.ui.play.unavailable.iter_mut().enumerate() {
                    *missing = (x & (1 << i)) != 0
                }
                return 5;
            }
            _ => return 0,
        }
        2
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pp_import(path: *const c_char) {
    with(|app| {
        if path.is_null() || app.ui.panel != Panel::Testing {
            return;
        }
        let file = unsafe { CStr::from_ptr(path) }
            .to_str()
            .ok()
            .map(std::path::Path::new);
        app.ui
            .testing
            .imported(file.and_then(crate::visibility::local_image));
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pp_preset(index: usize, out: *mut u8, len: usize) -> i32 {
    with(|a| {
        let Some(p) = a.ui.cfg.presets.get(index) else {
            return -1;
        };
        let bytes = p.name.as_bytes();
        if bytes.len() >= len {
            return -1;
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
            out.add(bytes.len()).write(0)
        }
        (a.ui.cfg.selected == index) as i32
    })
}

fn preset_command(u: &mut Ui, index: usize, cmd: i32) {
    let Some(p) = u.cfg.presets.get(index) else {
        return;
    };
    if cmd == 7 {
        u.click(Action::Remove(index));
        return;
    }
    if cmd == 4 && copy_code(&crate::share::encode(&p.design)) {
        return;
    }
    u.click(Action::Select(index));
    match cmd {
        2 => u.click(Action::Rename),
        3 => u.click(Action::Add),
        4 => u.click(Action::Share),
        5 => u.click(Action::Profiles),
        6 => u.click(Action::Lab(crate::ui::testing::Cmd::Open)),
        _ => {}
    }
}
#[unsafe(no_mangle)]
extern "C" fn pp_save() {
    with(|app| {
        if app.saved != app.ui.cfg {
            app.ui.failed = app.ui.cfg.save().is_err();
            if !app.ui.failed {
                app.saved = app.ui.cfg.clone()
            }
        }
    })
}
#[unsafe(no_mangle)]
extern "C" fn pp_event(kind: i32, x: i32, y: i32, value: i32) -> i32 {
    with(|app| {
        let u = &mut app.ui;
        let x = if (0..=2).contains(&kind) || matches!(kind, 6 | 10 | 13) {
            x + u.inset()
        } else {
            x
        };
        match kind {
            0 => {
                let hit = u.at(x, y);
                match hit.action {
                    Action::Lab(crate::ui::testing::Cmd::Import) => {
                        u.testing.pause();
                        return 7;
                    }
                    Action::Dropper => {
                        u.click(Action::Dropper);
                        return 8;
                    }
                    Action::Move => return 2,
                    Action::Minimize => {
                        u.finish_number();
                        return 3;
                    }
                    Action::Quit => return 4,
                    Action::ExitApp => return 6,
                    _ => u.press(hit, x, y),
                }
            }
            1 => {
                if !u.motion(x, y) {
                    return 0;
                }
            }
            2 => {
                if u.drag.is_none() {
                    return 0;
                }
                u.motion(x, y);
                u.release(true)
            }
            3 => {
                if let Some(c) = char::from_u32(value as u32) {
                    u.type_char(c)
                }
            }
            4 => match value {
                1 if u.studio.mini && u.input == Action::None => u.click(Action::Mini),
                1 => u.escape(),
                2 => u.enter(),
                3 => u.shortcut('x'),
                4 | 5 | 7 | 8 if u.panel == Panel::Gallery => {
                    let step = match value {
                        4 => -1,
                        5 => 1,
                        7 => -3,
                        _ => 3,
                    };
                    u.click(Action::Choose(
                        (u.studio.choice as i32 + step).rem_euclid(u.cfg.presets.len() as i32)
                            as usize,
                    ));
                }
                7 | 8 if u.panel == Panel::Commands => u.navigate(if value == 7 { -1 } else { 1 }),
                4 | 5 | 7 | 8 if u.panel == Panel::Play(crate::ui::gaming::View::Align) => {
                    let step = if y != 0 { 10 } else { 1 };
                    u.click(Action::Play(crate::ui::gaming::Command::Nudge(
                        usize::from(value >= 7),
                        if matches!(value, 4 | 7) { -step } else { step },
                    )));
                }
                4 | 5 | 7 | 8 => {
                    if let Action::Slide(k) | Action::Value(k) = u.hover {
                        u.adjust(k, if matches!(value, 4 | 8) { -1 } else { 1 })
                    }
                }
                6 => u.finish_number(),
                _ => {}
            },
            5 => {
                if let Some(c) = char::from_u32(value as u32) {
                    match c {
                        'k' if u.drag.is_none() => u.click(if u.panel == Panel::Commands {
                            Action::Close
                        } else {
                            Action::Palette
                        }),
                        'b' if u.panel == Panel::Main && !u.studio.mini && u.drag.is_none() => {
                            u.click(Action::Sidebar)
                        }
                        'm' if u.panel == Panel::Main && u.drag.is_none() => u.click(Action::Mini),
                        _ => u.shortcut(c),
                    }
                }
            }
            6 => match u.at(x, y).action {
                Action::Slide(k) | Action::Value(k) => u.adjust(k, value),
                _ if u.panel == Panel::Main
                    && (256..1048).contains(&x)
                    && (80..352).contains(&y) =>
                {
                    u.click(Action::Zoom(value))
                }
                _ => return 0,
            },
            7 => {
                if value == 1 {
                    u.click(Action::Toggle)
                } else {
                    u.click(Action::Select((u.cfg.selected + 1) % u.cfg.presets.len()))
                }
            }
            8 => {
                if u.practice_cursor() {
                    return 3;
                }
                return match u.hover {
                    Action::None | Action::Move | Action::Block => 0,
                    Action::Value(_) | Action::Hex => 2,
                    _ => 1,
                };
            }
            9 => return (u.input != Action::None) as i32,
            12 => {
                if !u.cfg.skip_updates {
                    crate::updates::check();
                }
                return 0;
            }
            11 => {
                u.testing.invalidate();
                if let Some(g) = app.canvas.as_mut() {
                    g.reload_scenes();
                }
                return 0;
            }
            10 => {
                let action = if value == 1 {
                    Action::Run(u.studio.row)
                } else {
                    u.at(x, y).action
                };
                let action = if let Action::Run(i) = action {
                    u.commands().get(i).map_or(Action::None, |p| p.1)
                } else {
                    action
                };
                return matches!(action, Action::Scope | Action::Refresh | Action::Profiles) as i32;
            }
            13 => {
                if u.panel == Panel::Testing {
                    u.practice_right(value != 0);
                    return -1;
                }
                if value != 0
                    && u.panel == Panel::Main
                    && !u.studio.mini
                    && let Action::Select(i) | Action::Remove(i) = u.at(x, y).action
                {
                    return (i + 1) as i32;
                }
                return 0;
            }
            14 => preset_command(u, x as usize, value),
            15 => {
                if u.panel == Panel::Sampling {
                    if value < 0 {
                        u.escape()
                    } else {
                        u.sample_done(value as u32)
                    }
                }
            }
            16 => {
                if u.panel == Panel::Testing {
                    u.testing.pause();
                    return 5;
                }
                return 0;
            }
            17 => {
                if u.studio.mini != (value != 0) {
                    u.click(Action::Mini)
                }
            }
            18 => return u.cfg.presets.len() as i32,
            _ => return 0,
        }
        u.checkpoint();
        if kind == 1 && u.drag.is_none() { 5 } else { 1 }
    })
}
