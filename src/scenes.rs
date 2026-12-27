//! Optional game previews. Only an explicit menu selection can start a request.
//! Cache the JPEG atomically and wake the editor once, even if it is minimized.
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU8, Ordering::*},
};
const URLS: [&str; 3] = [
    "/store_item_assets/steam/apps/730/ss_bb2af3e83ac0385ff2055f2ab9697cdd83e351b7.jpg?t=1793054556",
    "/store_item_assets/steam/apps/252490/ss_e825b087b95e51c3534383cfd75ad6e8038147c3.1920x1080.jpg?t=1781536981",
    "/store_item_assets/steam/apps/3932890/c394a10373a4e013e7664f0a0d23f710ef5c610a/ss_c394a10373a4e013e7664f0a0d23f710ef5c610a.1920x1080.jpg?t=1798297250",
];
const NAMES: [&str; 3] = ["cs2.jpg", "rust.jpg", "tarkov.jpg"];
const IDLE: u8 = 0;
const LOADING: u8 = 1;
const FAILED: u8 = 2;
static STATUS: [AtomicU8; 3] = [const { AtomicU8::new(IDLE) }; 3];
const LIMIT: usize = 4 * 1024 * 1024;

pub fn path(id: usize) -> PathBuf {
    #[cfg(test)]
    let dir = std::env::var_os("PINPOINT_SCENES")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/test-scenes"));
    #[cfg(not(test))]
    let dir = crate::model::Config::path().with_file_name("Scenes");
    dir.join(NAMES[id - 4])
}
pub fn message(id: usize) -> &'static str {
    match STATUS[id - 4].load(Acquire) {
        LOADING => "Loading preview from Steam…",
        FAILED => "Preview unavailable · Select the scene to retry",
        _ => "Select this scene to download it from Steam",
    }
}

pub fn request(id: usize) {
    if !(4..=6).contains(&id) || cfg!(test) {
        return;
    }
    let state = &STATUS[id - 4];
    if state.load(Acquire) == LOADING || crate::draw::screenshot(id, true).is_some() {
        return;
    }
    state.store(LOADING, Release);
    if std::thread::Builder::new()
        .spawn(move || {
            let ok = cache(id).is_some();
            state.store(if ok { IDLE } else { FAILED }, Release);
            #[cfg(windows)]
            crate::windows::scene_ready();
            #[cfg(target_os = "macos")]
            unsafe {
                pp_scene_ready();
            }
        })
        .is_err()
    {
        state.store(FAILED, Release);
    }
}
fn cache(id: usize) -> Option<()> {
    let bytes = download(URLS[id - 4])?;
    crate::draw::decode(&bytes, true)?;
    let dest = path(id);
    std::fs::create_dir_all(dest.parent()?).ok()?;
    let temp = dest.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, &bytes).ok()?;
    std::fs::rename(temp, dest).ok()
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn pp_scene_ready();
    fn pp_download(url: *const std::ffi::c_char, buf: *mut u8, len: usize) -> usize;
}
#[cfg(target_os = "macos")]
fn download(path: &str) -> Option<Vec<u8>> {
    let url =
        std::ffi::CString::new(format!("https://shared.akamai.steamstatic.com{path}")).ok()?;
    let mut bytes = vec![0; LIMIT];
    let len = unsafe { pp_download(url.as_ptr(), bytes.as_mut_ptr(), LIMIT) };
    bytes.truncate(len);
    (len > 0).then_some(bytes)
}

#[cfg(windows)]
fn download(path: &str) -> Option<Vec<u8>> {
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };
    use windows_sys::{Win32::Networking::WinHttp::*, w};
    struct Handle(*mut c_void);
    impl Handle {
        fn new(raw: *mut c_void) -> Option<Self> {
            if raw.is_null() { None } else { Some(Self(raw)) }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    let path: Vec<_> = path.encode_utf16().chain([0]).collect();
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Pinpoint/1.3"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 6000, 6000, 10000, 15000);
        let conn = Handle::new(WinHttpConnect(
            session.0,
            w!("shared.akamai.steamstatic.com"),
            443,
            0,
        ))?;
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 16384];
        loop {
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0
                || bytes.len() + n as usize > LIMIT
            {
                return None;
            }
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        Some(bytes)
    }
}

#[test]
#[ignore = "Uses Steam to verify the three published screenshot URLs"]
fn preview_downloads() {
    for path in URLS {
        let bytes = download(path).expect("Steam connection");
        assert!(
            crate::draw::decode(&bytes, false).is_some(),
            "Invalid image from {path}"
        );
    }
}
