//! Optional game previews. Only an explicit menu selection can start a request.
//! Cache the JPEG atomically and wake the editor once, even if it is minimized.
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU8, Ordering::*},
};
const URLS: [&str; 7] = [
    "/store_item_assets/steam/apps/730/ss_bb2af3e83ac0385ff2055f2ab9697cdd83e351b7.jpg?t=1793054556",
    "/store_item_assets/steam/apps/252490/ss_e825b087b95e51c3534383cfd75ad6e8038147c3.1920x1080.jpg?t=1781536981",
    "/store_item_assets/steam/apps/3932890/c394a10373a4e013e7664f0a0d23f710ef5c610a/ss_c394a10373a4e013e7664f0a0d23f710ef5c610a.1920x1080.jpg?t=1798297250",
    "/store_item_assets/steam/apps/730/ss_76f6730dbb911650ba1f41c8e5b4bac638b5beea.1920x1080.jpg?t=1793054556",
    "/store_item_assets/steam/apps/252490/ss_1c2d0d1eefee54f0c67626c74eb21699bbb0ef52.1920x1080.jpg?t=1781536981",
    "/store_item_assets/steam/apps/3932890/1d1112ad4eac1a6d37404fcf2f2c1d1eded3c671/ss_1d1112ad4eac1a6d37404fcf2f2c1d1eded3c671.1920x1080.jpg?t=1798297250",
    "/store_item_assets/steam/apps/3932890/ec49a0fb7ee1ad4c3fd5da9b1d371bdbe6a9ea12/ss_ec49a0fb7ee1ad4c3fd5da9b1d371bdbe6a9ea12.1920x1080.jpg?t=1798297250",
];
pub(crate) const NAMES: [&str; 7] = [
    "cs2.jpg",
    "rust.jpg",
    "tarkov.jpg",
    "inferno.jpg",
    "raid.jpg",
    "night.jpg",
    "winter.jpg",
];
const IDLE: u8 = 0;
const LOADING: u8 = 1;
const FAILED: u8 = 2;
static STATUS: [AtomicU8; URLS.len()] = [const { AtomicU8::new(IDLE) }; URLS.len()];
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
    if !(4..4 + URLS.len()).contains(&id) || cfg!(test) {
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
}
fn download(path: &str) -> Option<Vec<u8>> {
    crate::http::get("shared.akamai.steamstatic.com", path, LIMIT)
}

#[test]
#[ignore = "Uses Steam to verify the published screenshot URLs"]
fn preview_downloads() {
    for path in URLS {
        let bytes = download(path).expect("Steam connection");
        assert!(
            crate::draw::decode(&bytes, false).is_some(),
            "Invalid image from {path}"
        );
    }
}
