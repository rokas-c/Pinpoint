// All window handles belong to the single GUI thread. Win32 can re-enter the
// procedure synchronously, so nested calls never borrow the editor twice.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{draw, model, ui};
#[path = "desktop.rs"]
mod desktop;
#[path = "gpu.rs"]
mod gpu;
#[path = "play.rs"]
mod play;
use draw::Canvas;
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
            Registry::*,
            Threading::{
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CancelWaitableTimer, CreateMutexW,
                CreateWaitableTimerExW, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW, SetWaitableTimer, TIMER_ALL_ACCESS,
            },
        },
        UI::{
            Accessibility::*,
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW, ShellExecuteW,
            },
            WindowsAndMessaging::*,
        },
    },
    w,
};

const RENDER: u32 = WM_APP + 13;
const SYNC: u32 = WM_APP + 10;
const REOPEN: u32 = WM_APP + 11;
const CLASS: *const u16 = w!("Pinpoint.Editor.1");
const SPRITE: *const u16 = w!("Pinpoint.Overlay.1");

const PICK_IMAGE: u32 = WM_APP + 21;
unsafe fn choose_image(owner: HWND) {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut name = vec![0u16; 32768];
    let mut dialog: OPENFILENAMEW = zeroed();
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner;
    dialog.lpstrTitle = w!("Choose a testing background");
    dialog.lpstrFilter = w!("PNG and JPEG images\0*.png;*.jpg;*.jpeg\0");
    dialog.lpstrFile = name.as_mut_ptr();
    dialog.nMaxFile = name.len() as u32;
    dialog.Flags = OFN_EXPLORER
        | OFN_NOCHANGEDIR
        | OFN_DONTADDTORECENT
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut dialog) != 0 {
        let len = name.iter().position(|v| *v == 0).unwrap_or(name.len());
        let path = std::path::PathBuf::from(std::ffi::OsString::from_wide(&name[..len]));
        let image = crate::visibility::local_image(&path);
        HOST.with(|c| {
            if let Some(h) = c.borrow_mut().as_mut()
                && h.ui.panel == ui::Panel::Testing
            {
                h.ui.testing.imported(image);
                h.redraw();
            }
        });
    }
}
const SCENE_READY: u32 = WM_APP + 16;
const UPDATE_READY: u32 = WM_APP + 17;
pub fn update_ready() {
    unsafe {
        let hwnd = FindWindowW(CLASS, null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, UPDATE_READY, 0, 0);
        }
    }
}
pub fn open_release() -> bool {
    open_url("https://github.com/rokas-c/Pinpoint/releases/latest")
}
pub fn open_url(url: &'static str) -> bool {
    let wide: Vec<_> = url.encode_utf16().chain([0]).collect();
    unsafe {
        (ShellExecuteW(
            null_mut(),
            w!("open"),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as usize)
            > 32
    }
}
pub fn copy_code(code: &str) -> bool {
    let data: Vec<_> = code.encode_utf16().chain([0]).collect();
    unsafe {
        let editor = FindWindowW(CLASS, null());
        if editor.is_null() || OpenClipboard(editor) == 0 {
            return false;
        }
        let handle = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        let mut ok = false;
        if !handle.is_null() {
            let dest = GlobalLock(handle) as *mut u16;
            if !dest.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), dest, data.len());
                GlobalUnlock(handle);
                ok = EmptyClipboard() != 0 && !SetClipboardData(13, handle).is_null();
            }
            if !ok {
                GlobalFree(handle);
            }
        }
        CloseClipboard();
        ok
    }
}
fn clipboard_text(editor: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(editor) == 0 {
            return None;
        }
        let mut text = None;
        let handle = GetClipboardData(13);
        if !handle.is_null() {
            let data = GlobalLock(handle) as *const u16;
            if !data.is_null() {
                let len = (GlobalSize(handle) / 2).min(256);
                let slice = std::slice::from_raw_parts(data, len);
                let n = slice.iter().position(|v| *v == 0).unwrap_or(len);
                text = Some(String::from_utf16_lossy(&slice[..n]));
                GlobalUnlock(handle);
            }
        }
        CloseClipboard();
        text
    }
}
pub fn paste_code() -> Option<String> {
    clipboard_text(unsafe { FindWindowW(CLASS, null()) })
}
pub fn scene_ready() {
    unsafe {
        let hwnd = FindWindowW(CLASS, null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, SCENE_READY, 0, 0);
        }
    }
}
const TRAY: u32 = WM_APP + 14;
const EXIT: u32 = WM_APP + 15;
#[cfg(not(test))]
const RUN_KEY: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
#[cfg(test)]
const RUN_KEY: *const u16 = w!("Software\\Pinpoint-Local-Login-Test-67EC284F");
const RUN_NAME: *const u16 = w!("Pinpoint Crosshair");

// Only the user's explicit Settings action writes a login item. Read the
// actual command on every visit so moving the portable exe is detectable.
fn login_command() -> std::io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut cmd = vec![b'"' as u16];
    cmd.extend(std::env::current_exe()?.as_os_str().encode_wide());
    cmd.extend("\" --tray\0".encode_utf16());
    if cmd.len() > 260 {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(cmd)
}
unsafe fn launches_at_login() -> bool {
    let Ok(cmd) = login_command() else {
        return false;
    };
    let mut buf = [0u16; 260];
    let mut len = size_of_val(&buf) as u32;
    RegGetValueW(
        HKEY_CURRENT_USER,
        RUN_KEY,
        RUN_NAME,
        RRF_RT_REG_SZ,
        null_mut(),
        buf.as_mut_ptr().cast(),
        &mut len,
    ) == ERROR_SUCCESS
        && buf.get(..len as usize / 2) == Some(cmd.as_slice())
}
unsafe fn set_login(enable: bool) -> bool {
    if !enable {
        return matches!(
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_NAME),
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND
        );
    }
    let Ok(cmd) = login_command() else {
        return false;
    };
    RegSetKeyValueW(
        HKEY_CURRENT_USER,
        RUN_KEY,
        RUN_NAME,
        REG_SZ,
        cmd.as_ptr().cast(),
        (cmd.len() * 2) as u32,
    ) == ERROR_SUCCESS
}

unsafe fn notify(hwnd: HWND, op: u32, enabled: bool) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uCallbackMessage: TRAY,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        ..zeroed()
    };
    data.hIcon = LoadIconW(
        GetModuleHandleW(null()),
        std::ptr::without_provenance::<u16>(1),
    );
    if data.hIcon.is_null() {
        data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION)
    }
    let tip = if enabled {
        "Pinpoint · Overlay on"
    } else {
        "Pinpoint · Overlay off"
    };
    for (out, ch) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
        *out = ch;
    }
    Shell_NotifyIconW(op, &data) != 0
}

unsafe fn tray_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let enabled = HOST.with(|cell| {
        cell.try_borrow()
            .ok()
            .is_some_and(|slot| slot.as_ref().is_some_and(|h| h.ui.cfg.enabled))
    });
    AppendMenuW(menu, MF_STRING, 1, w!("Open Pinpoint"));
    AppendMenuW(
        menu,
        MF_STRING,
        2,
        if enabled {
            w!("Hide crosshair")
        } else {
            w!("Show crosshair")
        },
    );
    AppendMenuW(menu, MF_STRING, 3, w!("Next preset"));
    desktop::tray_items(menu);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 4, w!("Quit Pinpoint"));
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    let (msg, w) = match command {
        1 => (desktop::TRAY_VIEW, 0),
        5 => (desktop::TRAY_VIEW, 1),
        20..=28 => (desktop::TRAY_SELECT, (command - 20) as usize),
        2 => (WM_HOTKEY, 1),
        3 => (WM_HOTKEY, 2),
        4 => (EXIT, 0),
        _ => return,
    };
    PostMessageW(hwnd, msg, w, 0);
}

struct Host {
    size: (i32, i32),
    restore_rect: Option<RECT>,
    play: play::Runtime,
    taskbar_created: u32,
    in_tray: bool,
    hidden: bool,
    tray_enabled: bool,
    ui: Ui,
    editor: HWND,
    overlay: HWND,
    scale: f32,
    canvas: Option<Canvas>,
    saved: Config,
    dirty: bool,
    last: Option<(model::Design, i32, i32)>,
    hooks: Vec<HWINEVENTHOOK>,
    tracked_events: usize,
    focused: HWND,
    pending: Cell<bool>,
    needs_paint: Cell<bool>,
    animate: bool,
    surface: Option<Surface>,
    gpu: Option<gpu::EditorGpu>,
    software: bool,
    clock: HANDLE,
    period: std::time::Duration,
    ticking: bool,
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
    let mut path = [0u16; 32768];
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
unsafe fn center_for(hwnd: HWND) -> Option<(i32, i32)> {
    if hwnd.is_null() || IsIconic(hwnd) != 0 {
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

unsafe fn motion_enabled() -> bool {
    let mut enabled: BOOL = 1;
    SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut enabled as *mut BOOL).cast(),
        0,
    );
    enabled != 0
}
// Server and Remote Desktop can accept acrylic but paint a solid color.
// Leave composition to the per-pixel alpha channel in those sessions.
unsafe fn supports_acrylic() -> bool {
    use windows_sys::Win32::System::SystemInformation::{GetVersionExW, OSVERSIONINFOEXW};
    const WORKSTATION: u8 = 1;
    let mut os: OSVERSIONINFOEXW = zeroed();
    os.dwOSVersionInfoSize = size_of::<OSVERSIONINFOEXW>() as u32;
    GetSystemMetrics(SM_REMOTESESSION) == 0
        && GetVersionExW((&mut os as *mut OSVERSIONINFOEXW).cast()) != 0
        && os.wProductType == WORKSTATION
}
unsafe fn enable_frost(hwnd: HWND) -> bool {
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
    let dark: BOOL = 1;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        (&dark as *const BOOL).cast(),
        size_of::<BOOL>() as u32,
    );
    if let Some(proc) = GetProcAddress(
        GetModuleHandleW(w!("user32.dll")),
        c"SetWindowCompositionAttribute".as_ptr().cast(),
    ) {
        let apply: Apply = std::mem::transmute(proc);
        let acrylic = supports_acrylic();
        let mut accent = Accent {
            state: if acrylic { 4 } else { 0 },
            flags: 0,
            color: 0x120c0c0c,
            animation: 0,
        };
        let mut attr = Attribute {
            kind: 19,
            data: &mut accent,
            len: size_of::<Accent>(),
        };
        let applied = apply(hwnd, &mut attr) != 0;
        if !acrylic || applied {
            return applied;
        }
        // Older compositors can still provide blur without acrylic noise.
        accent.state = 3;
        attr.data = &mut accent;
        return apply(hwnd, &mut attr) != 0;
    }
    false
}
unsafe fn device_name(m: HMONITOR) -> [u16; 32] {
    let mut info: MONITORINFOEXW = zeroed();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    GetMonitorInfoW(m, &mut info.monitorInfo);
    info.szDevice
}
unsafe fn refresh_rate(name: &[u16; 32]) -> u32 {
    let mut mode: DEVMODEW = zeroed();
    mode.dmSize = size_of::<DEVMODEW>() as u16;
    if EnumDisplaySettingsW(name.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0
        && mode.dmDisplayFrequency > 1
    {
        mode.dmDisplayFrequency
    } else {
        60
    }
}
fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())])
}
unsafe fn screens() -> Vec<Screen> {
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, rect: *mut RECT, ctx: LPARAM) -> BOOL {
        let r = *rect;
        let list = &mut *(ctx as *mut Vec<Screen>);
        let name = device_name(m);
        let mut device: DISPLAY_DEVICEW = zeroed();
        device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        let id =
            if EnumDisplayDevicesW(name.as_ptr(), 0, &mut device, EDD_GET_DEVICE_INTERFACE_NAME)
                != 0
                && device.DeviceID[0] != 0
            {
                from_wide(&device.DeviceID)
            } else {
                from_wide(&name)
            };
        list.push(Screen {
            id,
            hz: refresh_rate(&name),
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
            ..Default::default()
        })
    }
    list.sort_by_key(|s| (s.x != 0 || s.y != 0, s.x, s.y));
    list
}
unsafe fn layout(m: HMONITOR, dpi: u32, (cw, ch): (i32, i32)) -> (RECT, f32) {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(m, &mut info);
    let r = info.rcWork;
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let s = (dpi as f32 / 96.)
        .min((width - 20) as f32 / cw as f32)
        .min((height - 20) as f32 / ch as f32)
        .max(0.5);
    let (cx, cy) = (
        (s * cw as f32).round() as i32,
        (s * ch as f32).round() as i32,
    );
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
fn fit_to_work_area(size: RECT, old: RECT, work: RECT) -> RECT {
    let (w, h) = (size.right - size.left, size.bottom - size.top);
    let left = old.left.clamp(work.left, (work.right - w).max(work.left));
    let top = old.top.clamp(work.top, (work.bottom - h).max(work.top));
    RECT {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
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
// The editor can present dozens of frames per transition. Keep one DIB until
// the size changes or the window hides. GDI objects stay on the GUI thread.
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    pixels: *mut u8,
    size: SIZE,
}
impl Surface {
    unsafe fn new(img: &tiny_skia::Pixmap) -> Option<Self> {
        let size = SIZE {
            cx: img.width() as i32,
            cy: img.height() as i32,
        };
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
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
            return None;
        }
        let original = SelectObject(dc, dib);
        Some(Self {
            dc,
            bitmap: dib,
            original,
            pixels: dst.cast(),
            size,
        })
    }
    unsafe fn present(&self, hwnd: HWND, position: *const POINT, img: &tiny_skia::Pixmap) -> bool {
        self.present_region(hwnd, position, img, 0)
    }
    unsafe fn present_region(
        &self,
        hwnd: HWND,
        position: *const POINT,
        img: &tiny_skia::Pixmap,
        inset: i32,
    ) -> bool {
        assert_eq!(
            (self.size.cx as u32, self.size.cy as u32),
            (img.width(), img.height())
        );
        let target = std::slice::from_raw_parts_mut(self.pixels, img.data().len());
        for (out, &[r, g, b, a]) in target
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(img.data().as_chunks::<4>().0)
        {
            *out = [b, g, r, a];
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            position,
            &SIZE {
                cx: self.size.cx - inset,
                cy: self.size.cy,
            },
            self.dc,
            &POINT { x: inset, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
unsafe fn upload_overlay(hwnd: HWND, x: i32, y: i32, img: &tiny_skia::Pixmap) -> bool {
    let Some(surface) = Surface::new(img) else {
        return false;
    };
    let pos = POINT {
        x: x - surface.size.cx / 2,
        y: y - surface.size.cy / 2,
    };
    surface.present(hwnd, &pos, img)
}

unsafe fn frame_period(m: HMONITOR) -> std::time::Duration {
    let hz = refresh_rate(&device_name(m)).clamp(30, 360);
    std::time::Duration::from_secs_f64(1. / hz as f64)
}
impl Host {
    unsafe fn sync(&mut self) {
        self.sync_controls();
        let watch = self.ui.cfg.enabled
            && (self.ui.cfg.target.is_some()
                || self.ui.cfg.presets.iter().any(|p| !p.games.is_empty()));
        let count = if !watch {
            0
        } else if self.ui.cfg.target.is_some() {
            5
        } else {
            1
        };
        if self.tracked_events != count {
            self.stop_tracking();
            self.tracked_events = count;
            for event in [
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MOVESIZEEND,
                EVENT_SYSTEM_MINIMIZEEND,
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_OBJECT_LOCATIONCHANGE,
            ]
            .into_iter()
            .take(count)
            {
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
            if self.hooks.len() < count {
                SetTimer(self.editor, 2, 250, None);
            }
        }
        let front = GetForegroundWindow();
        let active = if watch { target_for(front) } else { None };
        let id = active.as_ref().map(|a| a.id.as_str());
        if self.play.front != front {
            self.play.front = front;
            self.play.manual = None;
            self.cancel_wheel();
        }
        let cfg = &self.ui.cfg;
        let temp = self.play.manual;
        let previewing = matches!(
            self.ui.panel,
            ui::Panel::Testing
                | ui::Panel::Commands
                | ui::Panel::Gallery
                | ui::Panel::Color
                | ui::Panel::Sampling
        ) && front == self.editor
            && !self.hidden
            && IsIconic(self.editor) == 0;
        let sight = cfg
            .sight(id, temp, self.play.aiming)
            .filter(|_| !previewing);
        let placement = play::placement(cfg, &self.ui.screens, id, || center_for(front));
        if self.play.wheel.is_some() {
            if let (Some(i), Some((x, y))) = (cfg.sight(id, temp, false), placement) {
                self.show_wheel(x, y, i);
                return;
            }
            self.cancel_wheel();
        }
        let (Some((x, y)), Some(index)) = (placement, sight.filter(|_| !self.play.holding)) else {
            if IsWindowVisible(self.overlay) != 0 {
                ShowWindow(self.overlay, SW_HIDE);
            }
            self.focused = null_mut();
            return;
        };
        let state = (self.ui.cfg.presets[index].design.clone(), x, y);
        if self.last.as_ref() != Some(&state) {
            if !upload_overlay(self.overlay, x, y, &state.0.raster()) {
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
        if self.tray_enabled != self.ui.cfg.enabled && self.in_tray {
            self.tray_enabled = self.ui.cfg.enabled;
            notify(self.editor, NIM_MODIFY, self.tray_enabled);
        }
        if self.dirty && self.ui.cfg.selected != self.saved.selected {
            self.save();
        } else if self.dirty {
            SetTimer(self.editor, 1, 300, None);
        }
        self.redraw()
    }
    unsafe fn flush(&mut self) {
        self.ui.finish_number();
        self.dirty = self.ui.cfg != self.saved;
        self.save();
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
        self.needs_paint.set(true);
        self.request_frame()
    }
    unsafe fn request_frame(&self) {
        if !self.pending.replace(true) && PostMessageW(self.editor, RENDER, 0, 0) == 0 {
            self.pending.set(false)
        }
    }
    unsafe fn discard_editor(&mut self) {
        self.stop_frames();
        self.gpu = None;
        self.surface = None;
        self.canvas = None;
        self.ui.release_previews();
    }
    unsafe fn stop_frames(&mut self) {
        if self.ticking {
            if !self.clock.is_null() {
                CancelWaitableTimer(self.clock);
            }
            KillTimer(self.editor, 4);
            self.ticking = false;
        }
    }
    unsafe fn render(&mut self) {
        if self.hidden || IsIconic(self.editor) != 0 {
            self.stop_frames();
            return;
        }
        self.resize_view();
        let mini = self.ui.studio.mini;
        let g = self.canvas.get_or_insert_with(|| {
            if mini {
                Canvas::sized(self.scale, self.size.0, self.size.1)
            } else {
                Canvas::new(self.scale)
            }
        });
        if self.gpu.is_none() && !self.software {
            self.gpu = gpu::EditorGpu::new(self.editor, &g.pix).ok();
            self.software = self.gpu.is_none();
        }
        g.split = self.gpu.is_some();
        g.motion.enabled = self.animate;
        let start = std::time::Instant::now();
        if self.needs_paint.replace(false) {
            self.ui.draw(g);
        } else {
            self.ui.draw_at(g, start);
        }
        if let Some(gpu) = &mut self.gpu {
            if gpu.present(g).is_err() {
                self.gpu = None;
                self.software = true;
                g.split = false;
                self.ui.draw(g);
            } else {
                g.reused = g.motion.panel_only && g.motion.active && g.sheet.is_some();
            }
        }
        if self.software && self.surface.is_none() {
            let flags = GetWindowLongW(self.editor, GWL_EXSTYLE);
            SetWindowLongW(
                self.editor,
                GWL_EXSTYLE,
                (flags & !(WS_EX_NOREDIRECTIONBITMAP as i32)) | WS_EX_LAYERED as i32,
            );
            enable_frost(self.editor);
            self.surface = Surface::new(&g.pix);
        }
        if let Some(surface) = &self.surface
            && !surface.present_region(self.editor, null(), &g.pix, g.inset)
        {
            let flags = GetWindowLongW(self.editor, GWL_EXSTYLE);
            SetWindowLongW(self.editor, GWL_EXSTYLE, flags & !(WS_EX_LAYERED as i32));
            SetWindowLongW(self.editor, GWL_EXSTYLE, flags | WS_EX_LAYERED as i32);
            enable_frost(self.editor);
            surface.present_region(self.editor, null(), &g.pix, g.inset);
        }
        if !g.motion.active {
            self.stop_frames();
            return;
        }
        // One precise wakeup per frame. Subtract the time already spent
        // rendering and avoid changing timer resolution for other programs.
        let delay = self.period.saturating_sub(start.elapsed());
        let due = -((delay.as_nanos() / 100).max(1) as i64);
        if self.clock.is_null() || SetWaitableTimer(self.clock, &due, 0, None, null(), 0) == 0 {
            SetTimer(self.editor, 4, 10, None);
        }
        self.ticking = true;
    }
    fn coords(&self, l: LPARAM) -> (i32, i32) {
        let px = |v: isize| (v as i16 as f32 / self.scale).round() as i32;
        (px(l) + self.ui.inset(), px(l >> 16))
    }
    unsafe fn key(&mut self, key: u16) {
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let panel = self.ui.panel;
        if panel == ui::Panel::Sampling && key != VK_ESCAPE {
            return;
        }
        match key {
            VK_K if ctrl && self.ui.drag.is_none() => {
                self.ui.click(if panel == ui::Panel::Commands {
                    Action::Close
                } else {
                    Action::Palette
                });
            }
            VK_B | VK_M if ctrl && panel == ui::Panel::Main && self.ui.drag.is_none() => {
                if key == VK_M {
                    self.ui.click(Action::Mini);
                } else if !self.ui.studio.mini {
                    self.ui.click(Action::Sidebar);
                }
            }
            VK_UP | VK_DOWN if panel == ui::Panel::Commands => {
                self.ui.navigate(if key == VK_UP { -1 } else { 1 })
            }
            VK_RETURN if panel == ui::Panel::Commands => {
                self.command_ready(self.ui.studio.row);
                self.ui.enter();
            }
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT if panel == ui::Panel::Gallery => {
                let step = match key {
                    VK_UP => -3,
                    VK_DOWN => 3,
                    VK_LEFT => -1,
                    _ => 1,
                };
                let choice = (self.ui.studio.choice as i32 + step)
                    .rem_euclid(self.ui.cfg.presets.len() as i32)
                    as usize;
                self.ui.click(Action::Choose(choice));
            }
            VK_ESCAPE if self.ui.studio.mini && self.ui.input == Action::None => {
                self.ui.click(Action::Mini)
            }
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
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT
                if self.ui.panel == ui::Panel::Play(ui::gaming::View::Align) =>
            {
                let axis = usize::from(matches!(key, VK_UP | VK_DOWN));
                let step = if GetKeyState(VK_SHIFT as i32) < 0 {
                    10
                } else {
                    1
                };
                self.ui.click(Action::Play(ui::gaming::Command::Nudge(
                    axis,
                    if matches!(key, VK_LEFT | VK_UP) {
                        -step
                    } else {
                        step
                    },
                )));
            }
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
                if let Some(text) = clipboard_text(self.editor) {
                    for c in text.chars().take(64) {
                        self.ui.type_char(c);
                    }
                }
            }
            _ => return,
        }
        self.changed()
    }
    unsafe fn event(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let hwnd = self.editor;
        match msg {
            m if m != 0 && m == self.taskbar_created => {
                self.in_tray = notify(hwnd, NIM_ADD, self.ui.cfg.enabled);
                if !self.in_tray {
                    SetTimer(hwnd, 3, 2000, None);
                }
            }
            UPDATE_READY => self.redraw(),
            WM_INPUT => {
                self.mouse_input(l);
                return None;
            }
            WM_TIMER if w == play::HOLD_TIMER => self.release_keys(),
            WM_TIMER if w == play::PAD_TIMER => self.controller(),
            play::DISCOVERED => self.finish_scan(),
            WM_HOTKEY if w >= play::KEY_BASE => self.game_key(w),
            WM_TIMER if w == 5 => {
                if !self.ui.cfg.skip_updates {
                    crate::updates::check();
                }
            }
            SCENE_READY => {
                self.ui.testing.invalidate();
                if let Some(g) = self.canvas.as_mut() {
                    g.reload_scenes();
                    self.redraw();
                }
            }
            WM_TIMER if w == 3 => {
                self.in_tray = notify(hwnd, NIM_ADD, self.ui.cfg.enabled);
                if self.in_tray {
                    KillTimer(hwnd, 3);
                }
            }
            WM_CLOSE => {
                self.flush();
                self.ui.click(Action::Close);
                if !self.in_tray {
                    self.in_tray = notify(hwnd, NIM_ADD, self.ui.cfg.enabled);
                }
                if self.in_tray {
                    self.hidden = true;
                    self.discard_editor();
                    ShowWindow(hwnd, SW_HIDE);
                } else {
                    ShowWindow(hwnd, SW_MINIMIZE);
                }
                self.sync();
            }
            WM_PAINT => {
                ValidateRect(self.editor, null());
            }
            RENDER => {
                self.pending.set(false);
                self.render()
            }
            WM_TIMER if w == 4 && self.ticking => self.request_frame(),
            WM_TIMER if w == 1 => self.save(),
            WM_TIMER if w == 2 => self.sync(),
            FOCUS => self.sync(),
            SYNC => {
                self.hidden = IsWindowVisible(hwnd) == 0;
                if self.hidden || IsIconic(hwnd) != 0 {
                    self.discard_editor();
                    self.flush();
                    if matches!(
                        self.ui.panel,
                        ui::Panel::Play(_) | ui::Panel::Games | ui::Panel::Testing
                    ) {
                        self.ui.click(Action::Close);
                    }
                } else if self.canvas.is_none() {
                    enable_frost(hwnd);
                    self.redraw()
                }
                self.sync()
            }
            WM_DWMCOMPOSITIONCHANGED
            | WM_THEMECHANGED
            | WM_SETTINGCHANGE
            | WM_DWMCOLORIZATIONCOLORCHANGED
                if msg != WM_SETTINGCHANGE || w != SPI_SETWORKAREA as usize =>
            {
                self.animate = motion_enabled();
                enable_frost(hwnd);
                self.redraw()
            }
            WM_EXITSIZEMOVE | WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE
                if msg != WM_SETTINGCHANGE || w == SPI_SETWORKAREA as usize =>
            {
                self.ui.screens = screens();
                ui::resolve_display(&mut self.ui.cfg, &self.ui.screens);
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
                let (mut r, s) = layout(monitor, dpi, self.size);
                let mut old: RECT = zeroed();
                if msg == WM_DPICHANGED {
                    old = *(l as *const RECT);
                } else {
                    GetWindowRect(hwnd, &mut old);
                }
                let mut info: MONITORINFO = zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(monitor, &mut info) != 0 {
                    r = fit_to_work_area(r, old, info.rcWork);
                }
                self.period = frame_period(monitor);
                if msg == WM_EXITSIZEMOVE && s == self.scale {
                    return Some(0);
                }
                self.scale = s;
                enable_frost(hwnd);
                self.discard_editor();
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
            WM_HOTKEY if w == 2 => self.quick_switch(1, None),
            desktop::TRAY_SELECT => {
                if w < self.ui.cfg.presets.len() && self.ui.drag.is_none() {
                    self.ui.click(Action::Select(w));
                    self.changed();
                }
            }
            desktop::TRAY_VIEW => {
                self.ui.click(Action::Close);
                if self.ui.studio.mini != (w == 1) {
                    self.ui.click(Action::Mini);
                }
                PostMessageW(hwnd, REOPEN, 0, 0);
                self.changed();
            }
            WM_LBUTTONDOWN if self.ui.panel == ui::Panel::Sampling => {
                if let Some(c) = desktop::screen_pixel() {
                    self.ui.sample_done(c);
                } else {
                    self.ui.escape();
                }
                ReleaseCapture();
                self.changed();
            }
            WM_MOUSEMOVE if self.ui.panel == ui::Panel::Sampling => {
                let (x, y) = self.coords(l);
                self.ui.motion(x, y);
                self.ui.studio.sample = desktop::screen_pixel();
                SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
                self.redraw()
            }
            WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS | WM_RBUTTONDOWN
                if self.ui.panel == ui::Panel::Sampling =>
            {
                self.ui.escape();
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                self.redraw()
            }
            WM_RBUTTONUP if self.ui.panel == ui::Panel::Main && !self.ui.studio.mini => {
                let (x, y) = self.coords(l);
                if let Action::Select(i) | Action::Remove(i) = self.ui.at(x, y).action {
                    PostMessageW(hwnd, desktop::PRESET_MENU, i, 0);
                }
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
                    Action::ExitApp => {
                        PostMessageW(hwnd, EXIT, 0, 0);
                    }
                    Action::Lab(ui::testing::Cmd::Import) => {
                        self.ui.testing.pause();
                        PostMessageW(hwnd, PICK_IMAGE, 0, 0);
                    }
                    Action::Startup => {
                        let desired = !self.ui.startup;
                        let ok = set_login(desired);
                        self.ui.startup = launches_at_login();
                        self.ui.startup_error = !ok || self.ui.startup != desired;
                        self.redraw();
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
                        if let Action::Run(i) = hit.action {
                            self.command_ready(i);
                        } else {
                            self.prepare(hit.action);
                        }
                        self.ui.press(hit, x, y);
                        if hit.action == Action::AutoCheck {
                            if self.ui.cfg.skip_updates {
                                KillTimer(hwnd, 5);
                            } else {
                                SetTimer(hwnd, 5, 86_400_000, None);
                            }
                        }
                        if self.ui.panel == ui::Panel::Sampling {
                            SetCapture(hwnd);
                            SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
                            if GetCapture() != hwnd {
                                self.ui.escape();
                            }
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
            WM_SETCURSOR if self.ui.practice_cursor() && l as u16 == HTCLIENT as u16 => {
                SetCursor(null_mut());
                return Some(1);
            }
            WM_RBUTTONDOWN | WM_RBUTTONUP if self.ui.panel == ui::Panel::Testing => {
                let (x, y) = self.coords(l);
                self.ui.motion(x, y);
                self.ui.practice_right(msg == WM_RBUTTONDOWN);
                self.redraw();
            }
            WM_KILLFOCUS if self.ui.panel == ui::Panel::Testing => {
                self.ui.testing.pause();
                self.redraw();
            }
            WM_MOUSEMOVE => {
                let (x, y) = self.coords(l);
                if self.ui.motion(x, y) {
                    if self.ui.panel == ui::Panel::Testing {
                        self.ui.practice_right(w & 2 != 0);
                    }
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
                SetCursor(if self.ui.practice_cursor() {
                    null_mut()
                } else {
                    LoadCursorW(null_mut(), cursor)
                });
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
            }
            0x02a3 => {
                if self.ui.drag.is_none() {
                    self.ui.motion(-500, -500);
                }
                self.ui.hover = Action::None;
                self.ui.practice_right(false);
                self.redraw()
            }
            WM_MOUSEWHEEL => {
                let mut pt = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let step = ((w >> 16) as i16).signum() as i32;
                if self.ui.panel == ui::Panel::Commands {
                    self.ui.navigate(-step);
                    self.redraw();
                    return Some(0);
                }
                let x = (pt.x as f32 / self.scale) as i32 + self.ui.inset();
                let y = (pt.y as f32 / self.scale) as i32;
                match self.ui.at(x, y).action {
                    Action::Slide(k) | Action::Value(k) => self.ui.adjust(k, step),
                    _ if self.ui.panel == ui::Panel::Main
                        && !self.ui.studio.mini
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
                self.flush();
                return Some(1);
            }
            WM_DESTROY => {
                self.discard_editor();
                self.flush();
                notify(hwnd, NIM_DELETE, false);
                self.stop_tracking();
                self.stop_controls();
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
        desktop::PRESET_MENU => {
            desktop::preset_menu(hwnd, w);
            return 0;
        }
        PICK_IMAGE => {
            let active = HOST.with(|c| {
                c.try_borrow()
                    .is_ok_and(|s| s.as_ref().is_some_and(|h| h.ui.panel == ui::Panel::Testing))
            });
            if active {
                choose_image(hwnd);
            }
            return 0;
        }
        EXIT => {
            DestroyWindow(hwnd);
            return 0;
        }
        TRAY => {
            match l as u32 {
                WM_LBUTTONUP => {
                    PostMessageW(hwnd, REOPEN, 0, 0);
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => tray_menu(hwnd),
                _ => {}
            }
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_ACTIVATE | WM_MOVE | WM_SIZE | WM_ACTIVATEAPP => {
            PostMessageW(hwnd, SYNC, 0, 0);
        }
        REOPEN | WM_HOTKEY if msg == REOPEN || w == 3 => {
            if msg == WM_HOTKEY && IsIconic(hwnd) == 0 && GetForegroundWindow() == hwnd {
                ShowWindow(hwnd, SW_MINIMIZE);
            } else {
                ShowWindow(hwnd, SW_RESTORE);
                PostMessageW(hwnd, SYNC, 0, 0);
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
        let _com = ::windows::Win32::System::Com::CoInitializeEx(
            None,
            ::windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _instance = CreateMutexW(null(), 0, w!("Local\\Pinpoint.Crosshair.1"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let hwnd = FindWindowW(CLASS, null());
            if !hwnd.is_null() && !std::env::args_os().any(|a| a == "--tray") {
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
        let first = !Config::path().exists();
        let saved = Config::load();
        let mut ui = Ui::new(saved.clone(), screens());
        let size = ui.window_size();
        let (r, scale) = layout(m, GetDpiForSystem(), size);
        let editor = CreateWindowExW(
            WS_EX_APPWINDOW
                | if std::env::var_os("PINPOINT_SOFTWARE").is_some() {
                    WS_EX_LAYERED
                } else {
                    WS_EX_NOREDIRECTIONBITMAP
                },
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
        if first && !std::env::args_os().any(|a| a == "--tray") {
            ui.click(Action::Welcome);
        }
        enable_frost(editor);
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
        if !ui.cfg.skip_updates {
            SetTimer(editor, 5, 86_400_000, None);
            crate::updates::check();
        }
        let in_tray = notify(editor, NIM_ADD, ui.cfg.enabled);
        let hidden = in_tray && std::env::args_os().any(|a| a == "--tray");
        if !in_tray {
            SetTimer(editor, 3, 2000, None);
        }
        let clock = CreateWaitableTimerExW(
            null(),
            null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS,
        );
        HOST.with(|c| {
            *c.borrow_mut() = Some(Host {
                size,
                restore_rect: None,
                play: Default::default(),
                clock,
                period: frame_period(m),
                surface: None,
                gpu: None,
                software: std::env::var_os("PINPOINT_SOFTWARE").is_some(),
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                tray_enabled: ui.cfg.enabled,
                in_tray,
                hidden,
                saved,
                ui,
                editor,
                overlay,
                canvas: None,
                scale,
                dirty: false,
                last: None,
                focused: null_mut(),
                pending: Cell::new(false),
                needs_paint: Cell::new(true),
                animate: motion_enabled(),
                ticking: false,
                hooks: vec![],
                tracked_events: 0,
            })
        });
        HOST.with(|c| {
            let mut borrow = c.borrow_mut();
            let host = borrow.as_mut().unwrap();
            host.sync();
            if host.saved != host.ui.cfg {
                host.flush();
            }
            if !hidden {
                host.render();
            }
        });
        if !hidden {
            ShowWindow(editor, SW_SHOW);
            SetForegroundWindow(editor);
            UpdateWindow(editor);
        }
        let mut msg: MSG = zeroed();
        loop {
            if !clock.is_null() {
                match MsgWaitForMultipleObjectsEx(
                    1,
                    &clock,
                    INFINITE,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                ) {
                    WAIT_OBJECT_0 => {
                        HOST.with(|c| {
                            if let Some(h) = c.borrow().as_ref()
                                && h.ticking
                            {
                                h.request_frame()
                            }
                        });
                    }
                    WAIT_FAILED => break,
                    _ => {}
                }
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    continue;
                }
                if msg.message == WM_QUIT {
                    break;
                }
            } else if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        HOST.with(|c| c.borrow_mut().take());
        if _com.is_ok() {
            ::windows::Win32::System::Com::CoUninitialize();
        }
        if !clock.is_null() {
            CloseHandle(clock);
        }
    }
}
#[test]
fn display_reorder_disconnect_and_reconnect() {
    let panel = |id: &str, x: i32, w: i32| Screen {
        id: id.into(),
        x,
        w,
        h: 1080,
        ..Default::default()
    };
    let mut cfg = Config {
        screen: 1,
        ..Default::default()
    };
    ui::resolve_display(
        &mut cfg,
        &[panel("desk", 0, 1920), panel("game", -2560, 2560)],
    );
    assert_eq!(cfg.monitor_id, "game");
    ui::resolve_display(&mut cfg, &[panel("desk", 0, 1920)]);
    assert_eq!(cfg.screen, 0);
    assert_eq!(cfg.monitor_id, "game");
    ui::resolve_display(
        &mut cfg,
        &[
            panel("desk", 0, 1920),
            panel("other", -3840, 1920),
            panel("game", -1920, 1920),
        ],
    );
    assert_eq!(cfg.screen, 2);
    ui::resolve_display(
        &mut cfg,
        &[panel("game", 0, 1920), panel("desk", 1920, 1920)],
    );
    assert_eq!(cfg.screen, 0);
}
#[test]
fn editor_stays_in_work_area_on_a_smaller_monitor() {
    let area = RECT {
        left: -1600,
        top: 40,
        right: 0,
        bottom: 900,
    };
    let old = RECT {
        left: 100,
        top: -600,
        right: 1180,
        bottom: 132,
    };
    let r = fit_to_work_area(old, old, area);
    assert_eq!((r.left, r.top, r.right, r.bottom), (-1080, 40, 0, 772));
}
#[test]
#[ignore = "Requires a Windows desktop with acrylic support"]
fn windows_accepts_frost_on_layered_editor() {
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            w!("STATIC"),
            w!("Pinpoint frost test"),
            WS_POPUP,
            0,
            0,
            1080,
            732,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        let initial = enable_frost(hwnd);
        let mut canvas = Canvas::new(1.);
        canvas.clear();
        let painted = Surface::new(&canvas.pix)
            .unwrap()
            .present(hwnd, null(), &canvas.pix);
        let reapplied = enable_frost(hwnd);
        DestroyWindow(hwnd);
        assert!(initial && painted && reapplied);
    }
}

// Exercise the same registry calls in a volatile, non-startup key. The real
// Windows Run path is excluded from the test executable at compile time.
#[test]
fn login_registration_round_trip() {
    unsafe {
        let mut key = null_mut();
        let mut disposition = 0;
        assert_eq!(
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                0,
                null(),
                REG_OPTION_VOLATILE,
                KEY_READ | KEY_WRITE,
                null(),
                &mut key,
                &mut disposition
            ),
            ERROR_SUCCESS
        );
        RegCloseKey(key);
        assert_eq!(disposition, REG_CREATED_NEW_KEY);
        let before = launches_at_login();
        let set = set_login(true);
        let after = launches_at_login();
        let deleted = set_login(false);
        let cleared = !launches_at_login();
        assert_eq!(RegDeleteKeyW(HKEY_CURRENT_USER, RUN_KEY), ERROR_SUCCESS);
        assert!(!before && set && after && deleted && cleared);
        let command = String::from_utf16(&login_command().unwrap()).unwrap();
        assert!(command.starts_with('"') && command.ends_with("\" --tray\0"));
    }
}
