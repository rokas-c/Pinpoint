// All window handles belong to the single GUI thread. Win32 can re-enter the
// procedure synchronously, so nested calls never borrow the editor twice.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{draw, model, ui};
use draw::{Canvas, H, W};
use model::{Config, Target};
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use ui::{Action, Screen, Ui};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            DataExchange::*,
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Memory::*,
            Threading::{
                CreateMutexW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    w,
};

const RENDER: u32 = WM_APP + 13;
const SYNC: u32 = WM_APP + 10;
const REOPEN: u32 = WM_APP + 11;
const CLASS: *const u16 = w!("Pinpoint.Editor.1");
const SPRITE: *const u16 = w!("Pinpoint.Overlay.1");

struct Host {
    ui: Ui,
    editor: HWND,
    overlay: HWND,
    scale: f32,
    canvas: Option<Canvas>,
    saved: Config,
    dirty: bool,
    last: Option<(model::Design, i32, i32)>,
    hooks: Vec<HWINEVENTHOOK>,
    focused: HWND,
    pending: Cell<bool>,
}
thread_local! {static HOST:RefCell<Option<Host>>=const{RefCell::new(None)};}

thread_local! {static NOTIFY:Cell<HWND>=const{Cell::new(null_mut())};}
const FOCUS: u32 = WM_APP + 12;

unsafe fn target_for(hwnd: HWND) -> Option<Target> {
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
        return None;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == std::process::id() || pid == 0 {
        return None;
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process.is_null() {
        return None;
    }
    let mut path = vec![0u16; 32768];
    let mut n = path.len() as u32;
    let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut n);
    CloseHandle(process);
    if ok == 0 {
        return None;
    }
    let filename = String::from_utf16_lossy(&path[..n as usize]);
    let name = std::path::Path::new(&filename)
        .file_stem()?
        .to_string_lossy()
        .to_string();
    Some(Target {
        name,
        id: filename.to_lowercase(),
    })
}
unsafe fn running_apps() -> Vec<Target> {
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0
            || GetWindowTextLengthW(hwnd) == 0
            || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            4,
        );
        if cloaked == 0
            && let Some(t) = target_for(hwnd)
        {
            (&mut *(data as *mut Vec<Target>)).push(t);
        }
        1
    }
    let mut list = Vec::<Target>::new();
    EnumWindows(Some(collect), &mut list as *mut _ as isize);
    list
}
unsafe fn center_for(hwnd: HWND, target: &Target) -> Option<(i32, i32)> {
    if hwnd.is_null() || IsIconic(hwnd) != 0 || target_for(hwnd)?.id != target.id {
        return None;
    }
    let mut r: RECT = zeroed();
    if GetClientRect(hwnd, &mut r) == 0 || r.right < 1 || r.bottom < 1 {
        return None;
    }
    let mut pos = POINT {
        x: r.right / 2,
        y: r.bottom / 2,
    };
    if ClientToScreen(hwnd, &mut pos) == 0 {
        return None;
    }
    Some((pos.x, pos.y))
}

// Delivered out of process on our GUI thread. Do not query or paint inside
// the OS event callback. Coalesce movement and re-read the current focus.
unsafe extern "system" fn on_window(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_OBJECT_LOCATIONCHANGE && (object != 0 || window != GetForegroundWindow()) {
        return;
    }
    NOTIFY.with(|h| {
        if !h.get().is_null() {
            PostMessageW(h.get(), FOCUS, 0, 0);
        }
    });
}

// Use acrylic when available. Per-pixel transparency is independent of
// the optional compositor effect and works without this entry point.
unsafe fn frost(hwnd: HWND, on: bool) {
    #[repr(C)]
    struct Accent {
        state: u32,
        flags: u32,
        color: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        kind: u32,
        data: *mut Accent,
        len: usize,
    }
    type Apply = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;
    if let Some(proc) = GetProcAddress(
        GetModuleHandleW(w!("user32.dll")),
        c"SetWindowCompositionAttribute".as_ptr().cast(),
    ) {
        let apply: Apply = std::mem::transmute(proc);
        let mut accent = Accent {
            state: if on { 4 } else { 0 },
            flags: 0,
            color: 0x120f0908,
            animation: 0,
        };
        let mut attr = Attribute {
            kind: 19,
            data: &mut accent,
            len: size_of::<Accent>(),
        };
        apply(hwnd, &mut attr);
    }
}
unsafe fn screens() -> Vec<Screen> {
    unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, ctx: LPARAM) -> BOOL {
        let r = *rect;
        let list = &mut *(ctx as *mut Vec<Screen>);
        list.push(Screen {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        });
        1
    }
    let mut list = Vec::<Screen>::new();
    EnumDisplayMonitors(
        null_mut(),
        null(),
        Some(collect),
        &mut list as *mut _ as isize,
    );
    if list.is_empty() {
        list.push(Screen {
            x: 0,
            y: 0,
            w: GetSystemMetrics(SM_CXSCREEN),
            h: GetSystemMetrics(SM_CYSCREEN),
        })
    }
    list.sort_by_key(|s| (s.x != 0 || s.y != 0, s.x, s.y));
    list
}
unsafe fn layout(m: HMONITOR, dpi: u32) -> (RECT, f32) {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(m, &mut info);
    let r = info.rcWork;
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let s = (dpi as f32 / 96.)
        .min((width - 20) as f32 / W as f32)
        .min((height - 20) as f32 / H as f32)
        .max(0.5);
    let (cx, cy) = ((s * W as f32).round() as i32, (s * H as f32).round() as i32);
    let (x, y) = (r.left + (width - cx) / 2, r.top + (height - cy) / 2);
    (
        RECT {
            left: x,
            top: y,
            right: x + cx,
            bottom: y + cy,
        },
        s,
    )
}
fn bitmap(w: i32, h: i32) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { zeroed() };
    let hd = &mut info.bmiHeader;
    hd.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    hd.biWidth = w;
    hd.biHeight = -h;
    hd.biPlanes = 1;
    hd.biBitCount = 32;
    hd.biCompression = BI_RGB;
    info
}
fn bgra(p: &mut tiny_skia::Pixmap) {
    for c in p.data_mut().as_chunks_mut::<4>().0 {
        c.swap(0, 2)
    }
}
unsafe fn upload(hwnd: HWND, x: i32, y: i32, img: &mut tiny_skia::Pixmap, editor: bool) -> bool {
    bgra(img);
    let size = SIZE {
        cx: img.width() as i32,
        cy: img.height() as i32,
    };
    let pos = POINT {
        x: x - size.cx / 2,
        y: y - size.cy / 2,
    };
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return false;
    }
    let mut dst = null_mut();
    let dib = CreateDIBSection(
        dc,
        &bitmap(size.cx, size.cy),
        DIB_RGB_COLORS,
        &mut dst,
        null_mut(),
        0,
    );
    if dib.is_null() {
        DeleteDC(dc);
        return false;
    }
    let prev = SelectObject(dc, dib);
    std::ptr::copy_nonoverlapping(img.data().as_ptr(), dst.cast(), img.data().len());
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let ok = UpdateLayeredWindow(
        hwnd,
        null_mut(),
        if editor { null() } else { &pos },
        &size,
        dc,
        &POINT { x: 0, y: 0 },
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(dc, prev);
    DeleteObject(dib);
    DeleteDC(dc);
    ok != 0
}
impl Host {
    unsafe fn sync(&mut self) {
        let watch = self.ui.cfg.target.is_some() && self.ui.cfg.enabled;
        if watch && self.hooks.is_empty() {
            for event in [
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MOVESIZEEND,
                EVENT_SYSTEM_MINIMIZEEND,
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_OBJECT_LOCATIONCHANGE,
            ] {
                let hook = SetWinEventHook(
                    event,
                    event,
                    null_mut(),
                    Some(on_window),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
                if !hook.is_null() {
                    self.hooks.push(hook)
                }
            }
            if self.hooks.len() < 5 {
                SetTimer(self.editor, 2, 250, None);
            }
        } else if !watch {
            self.stop_tracking()
        }
        let cfg = &self.ui.cfg;
        let front = GetForegroundWindow();
        let m = self.ui.screens[cfg.screen];
        let center = match &cfg.target {
            Some(target) if cfg.enabled => center_for(front, target),
            None if cfg.enabled => Some((m.x + m.w / 2, m.y + m.h / 2)),
            _ => None,
        };
        let Some((cx, cy)) = center else {
            if IsWindowVisible(self.overlay) != 0 {
                ShowWindow(self.overlay, SW_HIDE);
            }
            self.focused = null_mut();
            return;
        };
        let (x, y) = (cx + cfg.offset[0], cy + cfg.offset[1]);
        let state = (cfg.current().design.clone(), x, y);
        if self.last.as_ref() != Some(&state) {
            if !upload(self.overlay, x, y, &mut state.0.raster(), false) {
                return;
            }
            self.last = Some(state)
        }
        if IsWindowVisible(self.overlay) == 0 || self.focused != front {
            self.focused = front;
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
    unsafe fn stop_tracking(&mut self) {
        for h in self.hooks.drain(..) {
            UnhookWinEvent(h);
        }
        KillTimer(self.editor, 2);
    }
    unsafe fn changed(&mut self) {
        self.ui.checkpoint();
        self.sync();
        self.dirty = self.ui.cfg != self.saved;
        if self.dirty {
            SetTimer(self.editor, 1, 350, None);
        }
        self.redraw()
    }
    unsafe fn save(&mut self) {
        KillTimer(self.editor, 1);
        if self.dirty {
            let failed = self.ui.cfg.save().is_err();
            if self.ui.failed != failed {
                self.ui.failed = failed;
                self.redraw()
            }
            if !failed {
                self.saved = self.ui.cfg.clone()
            }
            self.dirty = failed;
        }
    }
    // A layered window has no GDI backing store. Upload the first frame
    // before showing it, then repaint on demand even if WM_PAINT is suppressed.
    unsafe fn redraw(&self) {
        if !self.pending.replace(true) && PostMessageW(self.editor, RENDER, 0, 0) == 0 {
            self.pending.set(false)
        }
    }
    unsafe fn render(&mut self) {
        if IsIconic(self.editor) != 0 {
            return;
        }
        let g = self.canvas.get_or_insert_with(|| Canvas::new(self.scale));
        self.ui.draw(g);
        if !upload(self.editor, 0, 0, &mut g.pix, true) {
            // Recover if the system lost the layered surface after a display change.
            let flags = GetWindowLongW(self.editor, GWL_EXSTYLE);
            SetWindowLongW(self.editor, GWL_EXSTYLE, flags & !(WS_EX_LAYERED as i32));
            SetWindowLongW(self.editor, GWL_EXSTYLE, flags | WS_EX_LAYERED as i32);
            bgra(&mut g.pix);
            upload(self.editor, 0, 0, &mut g.pix, true);
        }
    }
    fn coords(&self, l: LPARAM) -> (i32, i32) {
        let px = |v: isize| (v as i16 as f32 / self.scale).round() as i32;
        (px(l), px(l >> 16))
    }
    unsafe fn key(&mut self, key: u16) {
        match key {
            VK_ESCAPE => {
                self.ui.escape();
                if GetCapture() == self.editor {
                    ReleaseCapture();
                }
            }
            VK_DELETE => self.ui.shortcut('x'),
            VK_Z | VK_Y | VK_D | VK_1..=VK_9 if GetKeyState(VK_CONTROL as i32) < 0 => {
                let mut ch = (key as u8 as char).to_ascii_lowercase();
                if ch == 'z' && GetKeyState(VK_SHIFT as i32) < 0 {
                    ch = 'y'
                }
                self.ui.shortcut(ch);
            }
            VK_RETURN => self.ui.enter(),
            VK_F2 if self.ui.panel == ui::Panel::Main => self.ui.click(Action::Rename),
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT => {
                if let Action::Slide(k) | Action::Value(k) = self.ui.hover {
                    self.ui.adjust(
                        k,
                        if matches!(key, VK_LEFT | VK_DOWN) {
                            -1
                        } else {
                            1
                        },
                    )
                }
            }
            VK_V if GetKeyState(VK_CONTROL as i32) < 0 && self.ui.input != Action::None => {
                if OpenClipboard(self.editor) != 0 {
                    let handle = GetClipboardData(13);
                    if !handle.is_null() {
                        let data = GlobalLock(handle) as *const u16;
                        if !data.is_null() {
                            let len = (GlobalSize(handle) / 2).min(64);
                            let slice = std::slice::from_raw_parts(data, len);
                            let n = slice.iter().position(|v| *v == 0).unwrap_or(len);
                            for ch in String::from_utf16_lossy(&slice[..n]).chars() {
                                self.ui.type_char(ch)
                            }
                            GlobalUnlock(handle);
                        }
                    }
                    CloseClipboard();
                }
            }
            _ => return,
        }
        self.changed()
    }
    unsafe fn event(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let hwnd = self.editor;
        match msg {
            WM_PAINT => {
                ValidateRect(self.editor, null());
            }
            RENDER => {
                self.pending.set(false);
                self.render()
            }
            WM_TIMER if w == 1 => self.save(),
            WM_TIMER if w == 2 => self.sync(),
            FOCUS => self.sync(),
            SYNC => {
                if IsIconic(hwnd) != 0 {
                    self.canvas = None;
                    self.save()
                } else if self.canvas.is_none() {
                    self.redraw()
                }
                self.sync()
            }
            WM_DPICHANGED | WM_DISPLAYCHANGE => {
                self.ui.screens = screens();
                if self.ui.cfg.screen >= self.ui.screens.len() {
                    self.ui.cfg.screen = 0
                }
                let monitor = if msg == WM_DPICHANGED {
                    MonitorFromRect(l as *const RECT, MONITOR_DEFAULTTONEAREST)
                } else {
                    MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
                };
                let dpi = if msg == WM_DPICHANGED {
                    w as u16 as u32
                } else {
                    GetDpiForWindow(hwnd)
                };
                let (r, s) = layout(monitor, dpi);
                self.scale = s;
                self.canvas = None;
                self.last = None;
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                self.changed();
            }
            WM_HOTKEY if w == 1 => {
                self.ui.click(Action::Toggle);
                self.changed()
            }
            WM_HOTKEY if w == 2 => {
                let i = (self.ui.cfg.selected + 1) % self.ui.cfg.presets.len();
                self.ui.click(Action::Select(i));
                self.changed()
            }
            WM_LBUTTONDOWN => {
                let (x, y) = self.coords(l);
                let hit = self.ui.at(x, y);
                match hit.action {
                    Action::Move => {
                        PostMessageW(
                            hwnd,
                            WM_NCLBUTTONDOWN,
                            HTCAPTION as usize,
                            GetMessagePos() as isize,
                        );
                    }
                    Action::Quit => {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                    Action::Minimize => {
                        self.ui.finish_number();
                        self.changed();
                        PostMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
                    }
                    _ => {
                        if matches!(hit.action, Action::Scope | Action::Refresh) {
                            self.ui.set_apps(running_apps());
                        }
                        self.ui.press(hit, x, y);
                        if hit.action == Action::Frost {
                            frost(hwnd, self.ui.cfg.frost)
                        }
                        if self.ui.drag.is_some() {
                            SetCapture(hwnd);
                        }
                        self.changed()
                    }
                }
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if self.ui.drag.is_some() {
                    if msg == WM_LBUTTONUP {
                        let (x, y) = self.coords(l);
                        self.ui.motion(x, y);
                    }
                    self.ui.release(msg == WM_LBUTTONUP);
                    if msg == WM_LBUTTONUP {
                        ReleaseCapture();
                    }
                    self.changed()
                }
            }
            WM_MOUSEMOVE => {
                let (x, y) = self.coords(l);
                if self.ui.motion(x, y) {
                    if self.ui.drag.is_some() {
                        self.changed()
                    } else {
                        self.redraw()
                    }
                }
                let cursor = if self
                    .ui
                    .drag
                    .is_some_and(|h| matches!(h.action, Action::Select(_)))
                {
                    IDC_SIZENS
                } else {
                    match self.ui.hover {
                        Action::None | Action::Move | Action::Block => IDC_ARROW,
                        Action::Value(_) | Action::Hex => IDC_IBEAM,
                        _ => IDC_HAND,
                    }
                };
                SetCursor(LoadCursorW(null_mut(), cursor));
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
            }
            0x02a3 => {
                self.ui.hover = Action::None;
                self.redraw()
            }
            WM_MOUSEWHEEL => {
                let mut pt = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let step = ((w >> 16) as i16).signum() as i32;
                let x = (pt.x as f32 / self.scale) as i32;
                let y = (pt.y as f32 / self.scale) as i32;
                match self.ui.at(x, y).action {
                    Action::Slide(k) | Action::Value(k) => self.ui.adjust(k, step),
                    _ if self.ui.panel == ui::Panel::Main
                        && (256..1048).contains(&x)
                        && (80..352).contains(&y) =>
                    {
                        self.ui.click(Action::Zoom(step))
                    }
                    _ => return Some(0),
                }
                self.changed()
            }
            WM_KEYDOWN => self.key(w as u16),
            WM_CHAR => {
                if self.ui.input != Action::None
                    && let Some(ch) = char::from_u32(w as u32)
                {
                    self.ui.type_char(ch);
                    self.redraw()
                }
            }
            WM_QUERYENDSESSION => {
                self.save();
                return Some(1);
            }
            WM_DESTROY => {
                self.ui.finish_number();
                self.dirty = self.saved != self.ui.cfg;
                self.save();
                self.stop_tracking();
                NOTIFY.with(|h| h.set(null_mut()));
                DestroyWindow(self.overlay);
                for i in 1..=3 {
                    UnregisterHotKey(hwnd, i);
                }
                PostQuitMessage(0);
            }
            _ => return None,
        }
        Some(0)
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_ACTIVATE | WM_MOVE | WM_SIZE | WM_ACTIVATEAPP => {
            PostMessageW(hwnd, SYNC, 0, 0);
        }
        REOPEN | WM_HOTKEY if msg == REOPEN || w == 3 => {
            if msg == WM_HOTKEY && IsIconic(hwnd) == 0 && GetForegroundWindow() == hwnd {
                ShowWindow(hwnd, SW_MINIMIZE);
            } else {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            return 0;
        }
        _ => {}
    }
    let result = HOST.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut slot| slot.as_mut()?.event(msg, w, l))
    });
    result.unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
}
pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _instance = CreateMutexW(null(), 0, w!("Local\\Pinpoint.Crosshair.1"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let hwnd = FindWindowW(CLASS, null());
            if !hwnd.is_null() {
                PostMessageW(hwnd, REOPEN, 0, 0);
            }
            return;
        }
        let h = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = h;
        wc.lpszClassName = CLASS;
        wc.lpfnWndProc = Some(proc);
        wc.hIcon = LoadIconW(h, std::ptr::without_provenance::<u16>(1));
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        wc.lpszClassName = SPRITE;
        wc.lpfnWndProc = Some(DefWindowProcW);
        RegisterClassW(&wc);
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let (r, scale) = layout(m, GetDpiForSystem());
        let editor = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_LAYERED,
            CLASS,
            w!("Pinpoint"),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            null_mut(),
            null_mut(),
            h,
            null(),
        );
        let overlay = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            SPRITE,
            w!("Pinpoint reticle"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            h,
            null(),
        );
        if editor.is_null() || overlay.is_null() {
            MessageBoxW(
                null_mut(),
                w!("Unable to create the Pinpoint windows."),
                w!("Pinpoint"),
                MB_ICONERROR,
            );
            return;
        }
        let pref = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            editor,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const i32).cast(),
            4,
        );

        NOTIFY.with(|v| v.set(editor));
        let mut ui = Ui::new(Config::load(), screens());
        if ui.cfg.frost {
            frost(editor, true);
        }
        for (i, choices) in ["XHV", "NPL", "EJK"].iter().enumerate() {
            ui.shortcuts[i] = choices.chars().find(|&key| {
                RegisterHotKey(
                    editor,
                    i as i32 + 1,
                    MOD_ALT | MOD_CONTROL | MOD_NOREPEAT,
                    key as u32,
                ) != 0
            });
        }
        HOST.with(|c| {
            *c.borrow_mut() = Some(Host {
                saved: ui.cfg.clone(),
                ui,
                editor,
                overlay,
                canvas: None,
                scale,
                dirty: false,
                last: None,
                focused: null_mut(),
                pending: Cell::new(false),
                hooks: vec![],
            })
        });
        HOST.with(|c| {
            let mut borrow = c.borrow_mut();
            let host = borrow.as_mut().unwrap();
            host.render();
        });
        ShowWindow(editor, SW_SHOW);
        SetForegroundWindow(editor);
        UpdateWindow(editor);
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
