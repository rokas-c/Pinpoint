#[cfg(windows)]
use crate::model::Target;
#[cfg(windows)]
use std::path::{Path, PathBuf};
#[cfg(windows)]
use windows_sys::{Win32::System::Registry::*, w};

pub struct Entry {
    pub name: &'static str,
    pub mode: &'static str,
    pub notes: [&'static str; 2],
    // Relative to steamapps/common, or to the drive for a standalone install.
    #[cfg(windows)]
    pub file: &'static str,
    pub source: Option<&'static str>,
}

pub const GUIDE: &[Entry] = &[
    Entry {
        name: "Counter-Strike 2",
        #[cfg(windows)]
        file: r"Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
        mode: "Try Fullscreen Windowed",
        notes: [
            "Leave Trusted Mode on. Valve restricts injection.",
            "Pinpoint uses a separate window. Approval is unverified.",
        ],
        source: Some("https://help.steampowered.com/en/faqs/view/09a0-4879-4353-ef95"),
    },
    Entry {
        name: "Rust",
        #[cfg(windows)]
        file: r"Rust\RustClient.exe",
        mode: "Try borderless or windowed",
        notes: [
            "Facepunch allows third-party crosshairs.",
            "Check any additional rules for your server or event.",
        ],
        source: Some(
            "https://support.facepunchstudios.com/hc/en-us/articles/6142365522577-Can-I-use-third-party-crosshairs-in-Rust",
        ),
    },
    Entry {
        name: "Escape from Tarkov",
        #[cfg(windows)]
        file: r"Battlestate Games\EFT\EscapeFromTarkov.exe",
        mode: "Windowed overlay unverified",
        notes: [
            "No confirmed crosshair policy in this guide.",
            "Check the current game rules before enabling.",
        ],
        source: None,
    },
    Entry {
        name: "Halo Infinite",
        #[cfg(windows)]
        file: r"Halo Infinite\HaloInfinite.exe",
        mode: "Try Borderless Fullscreen",
        notes: [
            "Find Borderless Fullscreen in Video settings.",
            "The display guide does not establish overlay permission.",
        ],
        source: Some(
            "https://support.halowaypoint.com/hc/en-us/articles/4407649252116-Guide-to-Halo-Infinite-Game-Settings",
        ),
    },
    Entry {
        name: "Destiny 2",
        #[cfg(windows)]
        file: r"Destiny 2\destiny2.exe",
        mode: "Overlay restrictions",
        notes: [
            "Bungie restricts overlay functionality.",
            "Keep the crosshair hidden for this game.",
        ],
        source: Some(
            "https://help.bungie.net/hc/en-us/articles/360049199891-Destiny-2-PC-and-Third-Party-Application-Feature-Compatibility",
        ),
    },
];

#[cfg(windows)]
fn steam_path() -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut size = size_of_val(&buf) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Valve\\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if result != 0 || size <= 2 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buf[..size as usize / 2 - 1],
    )))
}

#[cfg(windows)]
fn libraries(root: &Path, vdf: &str) -> Vec<PathBuf> {
    let mut paths = vec![root.to_owned()];
    for line in vdf.lines() {
        let mut parts = line.split('"');
        if parts.nth(1) != Some("path") {
            continue;
        }
        if let Some(value) = parts.nth(1) {
            let path = PathBuf::from(value.replace("\\\\", "\\"));
            if path.is_absolute() && !value.starts_with('\\') && !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

#[cfg(windows)]
fn find_in(base: &Path, output: &mut Vec<Target>) {
    for game in GUIDE {
        let path = base.join(game.file);
        if path.is_file() {
            output.push(Target {
                name: game.name.to_owned(),
                id: path.to_string_lossy().replace('/', "\\").to_lowercase(),
            });
        }
    }
}

// Probe known paths only. No recursive drive scans, process inspection or network requests.
#[cfg(windows)]
pub fn discover() -> Vec<Target> {
    let mut found = vec![];
    let root = steam_path().unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)\Steam"));
    let vdf =
        std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    for dir in libraries(&root, &vdf) {
        find_in(&dir.join(r"steamapps\common"), &mut found);
    }
    for drive in [r"C:\", r"D:\", r"E:\"] {
        find_in(Path::new(drive), &mut found);
    }
    found
}

#[test]
#[cfg(windows)]
fn secondary_libraries_and_installed_files() {
    let root = Path::new(r"C:\Steam");
    let list = libraries(
        root,
        r#"
        "path"   "C:\\Steam"
        "path"   "D:\\Library One"
        "label"  "F:\\Not Steam"
        "path"   "..\\relative"
    "#,
    );
    assert_eq!(list, vec![root, Path::new(r"D:\Library One")]);
    let tmp = std::env::temp_dir().join(format!("pinpoint-game-{}", std::process::id()));
    let file = tmp.join(GUIDE[1].file);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"").unwrap();
    let mut games = vec![];
    find_in(&tmp, &mut games);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].name, "Rust");
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(file.parent().unwrap()).unwrap();
    std::fs::remove_dir(tmp).unwrap();
}
