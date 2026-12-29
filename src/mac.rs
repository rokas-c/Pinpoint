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
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
fn with<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP.with(|a| f(a.borrow_mut().as_mut().unwrap()))
}
unsafe extern "C" {
    fn pp_copy(text: *const c_char) -> i32;
    fn pp_paste(buf: *mut c_char, capacity: usize) -> i32;
    fn pp_open_release() -> i32;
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
    unsafe { pp_open_release() != 0 }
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
    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            ui: Ui::new(cfg.clone(), vec![Screen::default(); selected + 1]),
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
extern "C" fn pp_screen(i: usize, count: usize, w: i32, h: i32) {
    with(|app| {
        app.ui.screens.resize(count, Screen::default());
        app.ui.screens[i] = Screen { w, h };
        if app.ui.cfg.screen >= count {
            app.ui.cfg.screen = 0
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
            return ptr::null();
        }
        if app.canvas.as_ref().is_none_or(|g| g.s != scale) {
            app.canvas = Some(Canvas::new(scale))
        }
        let g = app.canvas.as_mut().unwrap();
        g.motion.enabled = animate != 0;
        app.ui.draw(g);
        unsafe {
            out.write(g.pix.width() as i32);
            out.add(1).write(g.pix.height() as i32);
            out.add(2).write(g.motion.active as i32);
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
#[unsafe(no_mangle)]
unsafe extern "C" fn pp_overlay(out: *mut i32, front: *const c_char) -> *const u8 {
    with(|app| {
        let cfg = &app.ui.cfg;
        let id = if front.is_null() {
            None
        } else {
            unsafe { CStr::from_ptr(front) }.to_str().ok()
        };
        let Some(d) = cfg.overlay_design(id) else {
            return ptr::null();
        };
        if app.sprite.as_ref().is_none_or(|(last, _)| d != last) {
            app.sprite = Some((d.clone(), d.raster()))
        }
        let pix = &app.sprite.as_ref().unwrap().1;
        let v = [
            cfg.screen as i32,
            cfg.offset[0],
            cfg.offset[1],
            pix.width() as i32,
            cfg.target.is_some() as i32,
        ];
        unsafe { ptr::copy_nonoverlapping(v.as_ptr(), out, v.len()) }
        pix.data().as_ptr()
    })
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
        match kind {
            0 => {
                let hit = u.at(x, y);
                match hit.action {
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
                1 => u.escape(),
                2 => u.enter(),
                3 => u.shortcut('x'),
                4 | 5 => {
                    if let Action::Slide(k) | Action::Value(k) = u.hover {
                        u.adjust(k, if value == 4 { -1 } else { 1 })
                    }
                }
                6 => u.finish_number(),
                _ => {}
            },
            5 => {
                if let Some(c) = char::from_u32(value as u32) {
                    u.shortcut(c)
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
                if let Some(g) = app.canvas.as_mut() {
                    g.reload_scenes();
                }
                return 0;
            }
            10 => {
                return matches!(
                    u.at(x, y).action,
                    Action::Scope | Action::Refresh | Action::Profiles
                ) as i32;
            }
            _ => return 0,
        }
        u.checkpoint();
        if kind == 1 && u.drag.is_none() { 5 } else { 1 }
    })
}
