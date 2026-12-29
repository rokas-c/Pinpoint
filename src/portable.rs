//! Resolve one data folder per launch. Never redirect autosaves
//! mid-session if the user disconnects a removable drive.
use crate::scenes;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub fn profile() -> PathBuf {
    static FILE: LazyLock<PathBuf> = LazyLock::new(|| {
        #[cfg(target_os = "macos")]
        let local = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Library/Application Support/Pinpoint");
        #[cfg(windows)]
        let local =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Pinpoint");
        let dir = std::env::current_exe()
            .ok()
            .and_then(|exe| portable_folder(&exe))
            .map_or_else(|| local.clone(), |folder| choose(&folder, &local));
        dir.join("profiles.json")
    });
    FILE.clone()
}

fn portable_folder(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    #[cfg(target_os = "macos")]
    let dir = {
        let bundle = dir.parent()?.parent()?;
        if bundle.extension()?.to_str()? != "app" || bundle.join("Contents/MacOS") != dir {
            return None;
        }
        let parent = bundle.parent()?;
        // Never modify a signed bundle, shared Applications folders or Gatekeeper's temporary copy.
        if parent.starts_with("/Applications")
            || parent.ends_with("Applications")
            || parent.iter().any(|part| part == "AppTranslocation")
        {
            return None;
        }
        parent
    };
    Some(dir.join("PinpointData"))
}

#[test]
#[cfg(target_os = "macos")]
fn portable_folder_is_outside_the_signed_bundle() {
    let exe = Path::new("Pinpoint.app/Contents/MacOS/Pinpoint");
    assert_eq!(
        portable_folder(&Path::new("/Volumes/USB").join(exe)),
        Some("/Volumes/USB/PinpointData".into())
    );
    for base in [
        "/Applications",
        "/Users/test/Applications",
        "/private/AppTranslocation/UUID/d",
    ] {
        assert!(portable_folder(&Path::new(base).join(exe)).is_none());
    }
}

fn choose(portable: &Path, local: &Path) -> PathBuf {
    let profile = portable.join("profiles.json");
    if writable(portable).is_ok() {
        // Once a profile travels with the app, never merge another PC's data.
        if profile.is_file() || import(local, portable).is_ok() {
            return portable.to_owned();
        }
    } else if profile.is_file() {
        // Keep edits from a read-only USB separate from this PC's own presets.
        let key = crc32fast::hash(portable.as_os_str().as_encoded_bytes());
        let cache = local.join(format!("ReadOnly-{key:08x}"));
        if cache.join("profiles.json").is_file() || import(portable, &cache).is_ok() {
            return cache;
        }
        // Both destinations failed. Still load the user's actual crosshair.
        return portable.to_owned();
    }
    local.to_owned()
}

fn writable(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let file = dir.join("profiles.json");
    if file.try_exists()? {
        fs::OpenOptions::new().write(true).open(file)?;
    }
    // Autosave needs permission to create and rename files in this folder.
    let probe = dir.join(format!(".write-{}.tmp", std::process::id()));
    fs::File::create_new(&probe)?;
    fs::remove_file(probe)
}

fn import(source: &Path, dest: &Path) -> io::Result<()> {
    // Only import Pinpoint's own files. Publish the profile last, so a failed
    // copy is retried at next launch and existing scenes are never overwritten.
    let scenes = dest.join("Scenes");
    fs::create_dir_all(&scenes)?;
    for name in scenes::NAMES {
        copy_missing(&source.join("Scenes").join(name), &scenes.join(name))?;
    }
    copy_missing(&source.join("profiles.json"), &dest.join("profiles.json"))
}

fn copy_missing(from: &Path, to: &Path) -> io::Result<()> {
    if to.try_exists()? || !from.try_exists()? {
        return Ok(());
    }
    let temp = to.with_extension(format!("{}.tmp", std::process::id()));
    let mut source = fs::File::open(from)?;
    let mut out = fs::File::create_new(&temp)?;
    let copied = io::copy(&mut source, &mut out);
    drop(out);
    let result = copied.and_then(|_| fs::rename(&temp, to));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("pinpoint-{name}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let local = root.join("AppData/Pinpoint");
        let usb = root.join("USB drive/PinpointData");
        (root, local, usb)
    }

    #[test]
    fn new_install_stays_portable_without_creating_a_profile_before_onboarding() {
        let (root, local, usb) = fixture("fresh");
        assert_eq!(choose(&usb, &local), usb);
        assert!(usb.join("Scenes").is_dir());
        assert!(!usb.join("profiles.json").exists());
        assert!(!local.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn copy_once_and_keep_original_files() {
        let (root, local, usb) = fixture("migrate");
        fs::create_dir_all(local.join("Scenes")).unwrap();
        fs::write(local.join("profiles.json"), b"original").unwrap();
        fs::write(local.join("Scenes/cs2.jpg"), b"cache").unwrap();
        fs::write(local.join("Scenes/private.jpg"), b"other").unwrap();
        assert_eq!(choose(&usb, &local), usb);
        assert_eq!(fs::read(usb.join("profiles.json")).unwrap(), b"original");
        assert_eq!(fs::read(usb.join("Scenes/cs2.jpg")).unwrap(), b"cache");
        assert!(!usb.join("Scenes/private.jpg").exists());
        fs::write(usb.join("profiles.json"), b"portable").unwrap();
        fs::write(local.join("Scenes/rust.jpg"), b"another PC").unwrap();
        assert_eq!(choose(&usb, &local), usb);
        assert_eq!(fs::read(usb.join("profiles.json")).unwrap(), b"portable");
        assert_eq!(fs::read(local.join("profiles.json")).unwrap(), b"original");
        assert!(!usb.join("Scenes/rust.jpg").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_import_leaves_local_profile_active_and_can_retry() {
        let (root, local, usb) = fixture("blocked");
        fs::create_dir_all(&local).unwrap();
        fs::write(local.join("profiles.json"), b"original").unwrap();
        fs::create_dir_all(&usb).unwrap();
        fs::write(usb.join("Scenes"), b"blocked").unwrap();
        assert_eq!(choose(&usb, &local), local);
        assert!(!usb.join("profiles.json").exists());
        fs::remove_file(usb.join("Scenes")).unwrap();
        assert_eq!(choose(&usb, &local), usb);
        assert_eq!(fs::read(usb.join("profiles.json")).unwrap(), b"original");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn read_only_drive_does_not_replace_local_presets() {
        let (root, local, usb) = fixture("readonly");
        fs::create_dir_all(&local).unwrap();
        fs::create_dir_all(&usb).unwrap();
        fs::write(local.join("profiles.json"), b"local").unwrap();
        let file = usb.join("profiles.json");
        fs::write(&file, b"portable").unwrap();
        let original = fs::metadata(&file).unwrap().permissions();
        let mut locked = original.clone();
        locked.set_readonly(true);
        fs::set_permissions(&file, locked).unwrap();
        let path = choose(&usb, &local);
        fs::set_permissions(&file, original).unwrap();
        assert_ne!(path, usb);
        assert_eq!(fs::read(path.join("profiles.json")).unwrap(), b"portable");
        assert_eq!(fs::read(local.join("profiles.json")).unwrap(), b"local");
        fs::remove_dir_all(root).unwrap();
    }
}
