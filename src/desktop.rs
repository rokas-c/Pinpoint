use super::*;
use ui::Action::*;

pub(super) const PRESET_MENU: u32 = WM_APP + 22;
pub(super) const TRAY_SELECT: u32 = WM_APP + 23;
pub(super) const TRAY_VIEW: u32 = WM_APP + 24;

unsafe fn menu_text(menu: HMENU, flags: u32, id: usize, name: &str) {
    let label: Vec<_> = name.replace('&', "&&").encode_utf16().chain([0]).collect();
    AppendMenuW(menu, flags, id, label.as_ptr());
}
pub(super) unsafe fn tray_items(menu: HMENU) {
    HOST.with(|c| {
        let Ok(cell) = c.try_borrow() else { return };
        let Some(host) = cell.as_ref() else { return };
        AppendMenuW(menu, MF_STRING, 5, w!("Mini editor"));
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        for (i, p) in host.ui.cfg.presets.iter().enumerate() {
            let flags = if i == host.ui.cfg.selected {
                MF_CHECKED
            } else {
                MF_STRING
            };
            menu_text(menu, flags, 20 + i, &p.name);
        }
    })
}

// TrackPopupMenu pumps messages. Never retain a borrow of HOST across the call.
pub(super) unsafe fn preset_menu(hwnd: HWND, index: usize) {
    let Some((count, selected)) = HOST.with(|c| {
        let cell = c.try_borrow().ok()?;
        let ui = &cell.as_ref()?.ui;
        (ui.panel == ui::Panel::Main && !ui.studio.mini && index < ui.cfg.presets.len())
            .then_some((ui.cfg.presets.len(), ui.cfg.selected))
    }) else {
        return;
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    for (i, label, enabled) in [
        (1, "Use preset", index != selected),
        (2, "Rename", true),
        (3, "Duplicate", count < model::MAX),
        (4, "Copy sharing code", true),
        (5, "Game profiles", true),
        (6, "Test crosshair", true),
        (7, "Delete…", count > 1),
    ] {
        if i == 4 || i == 7 {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        }
        menu_text(menu, if enabled { MF_STRING } else { MF_GRAYED }, i, label);
    }
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    if choice == 0 {
        return;
    }
    HOST.with(|c| {
        let Ok(mut cell) = c.try_borrow_mut() else {
            return;
        };
        let Some(h) = cell.as_mut() else { return };
        if index >= h.ui.cfg.presets.len() || h.ui.panel != ui::Panel::Main {
            return;
        }
        if choice == 7 {
            h.ui.click(Remove(index));
        } else if choice == 4 {
            let code = crate::share::encode(&h.ui.cfg.presets[index].design);
            if !super::copy_code(&code) {
                h.ui.click(Select(index));
                h.ui.click(Share);
            }
        } else {
            h.ui.click(Select(index));
            match choice {
                2 => h.ui.click(Rename),
                3 => h.ui.click(Add),
                5 => {
                    h.prepare(Profiles);
                    h.ui.click(Profiles);
                }
                6 => h.ui.click(Lab(ui::testing::Cmd::Open)),
                _ => {}
            }
        }
        h.ui.hover = Action::None;
        h.changed();
    });
}

pub(super) unsafe fn screen_pixel() -> Option<u32> {
    let mut pt: POINT = zeroed();
    if GetCursorPos(&mut pt) == 0 {
        return Option::None;
    }
    let dc = GetDC(null_mut());
    if dc.is_null() {
        return Option::None;
    }
    let c = GetPixel(dc, pt.x, pt.y);
    ReleaseDC(null_mut(), dc);
    (c != u32::MAX).then_some((c & 255) << 16 | c & 0xff00 | (c >> 16) & 255)
}

impl Host {
    pub(super) unsafe fn prepare(&mut self, action: Action) {
        if matches!(action, Scope | Refresh | Profiles) {
            self.ui.set_apps(running_apps());
            if action == Profiles || self.ui.panel == ui::Panel::Games {
                self.scan_games();
            }
        }
        if action == Settings {
            self.ui.startup = launches_at_login();
            self.ui.startup_error = false;
        }
    }
    pub(super) unsafe fn command_ready(&mut self, index: usize) {
        if let Some((_, a)) = self.ui.commands().get(index) {
            self.prepare(*a);
        }
    }
    pub(super) unsafe fn resize_view(&mut self) {
        let size = self.ui.window_size();
        if self.size == size {
            return;
        }
        let mut old: RECT = zeroed();
        GetWindowRect(self.editor, &mut old);
        let mini = self.ui.studio.mini;
        let mut rect = old;
        if mini {
            self.restore_rect = Some(old);
        } else if let Some(saved) = self.restore_rect.take() {
            rect = saved;
        }
        self.size = size;
        let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
        let (mut desired, s) = layout(monitor, GetDpiForWindow(self.editor), size);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            // Preserve the right edge, so the preview stays put when folding the rail.
            rect.left = rect.right - (desired.right - desired.left);
            desired = fit_to_work_area(desired, rect, info.rcWork);
        }
        self.scale = s;
        self.ui.hover = Action::None;
        self.discard_editor();
        SetWindowPos(
            self.editor,
            if mini { HWND_TOPMOST } else { HWND_NOTOPMOST },
            desired.left,
            desired.top,
            desired.right - desired.left,
            desired.bottom - desired.top,
            SWP_NOACTIVATE,
        );
        enable_frost(self.editor);
    }
}
