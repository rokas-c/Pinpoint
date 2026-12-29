use serde::Deserialize;
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Idle,
    Checking,
    Current,
    Available([u16; 3]),
    Failed,
}
static STATE: Mutex<State> = Mutex::new(State::Idle);
pub fn state() -> State {
    *STATE.lock().unwrap()
}

fn version(s: &str) -> Option<[u16; 3]> {
    let mut fields = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut parts = [0; 3];
    for n in &mut parts {
        let field = fields.next()?;
        if !field.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *n = field.parse().ok()?;
    }
    fields.next().is_none().then_some(parts)
}
fn compare(json: &[u8], installed: &str) -> Option<State> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
        prerelease: bool,
    }
    let release: Release = serde_json::from_slice(json).ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    let latest = version(&release.tag_name)?;
    Some(if latest > version(installed)? {
        State::Available(latest)
    } else {
        State::Current
    })
}
fn latest() -> Option<State> {
    let json = crate::http::get(
        "api.github.com",
        "/repos/rokas-c/Pinpoint/releases/latest",
        512 * 1024,
    )?;
    compare(&json, env!("CARGO_PKG_VERSION"))
}
pub fn check() {
    {
        let mut state = STATE.lock().unwrap();
        if *state == State::Checking {
            return;
        }
        *state = State::Checking;
    }
    if std::thread::Builder::new()
        .spawn(|| {
            let result = latest().unwrap_or(State::Failed);
            *STATE.lock().unwrap() = result;
            crate::platform::update_ready();
        })
        .is_err()
    {
        *STATE.lock().unwrap() = State::Failed;
    }
}

#[test]
fn stable_releases_only() {
    let release = br#"{"tag_name":"v1.10.0","draft":false,"prerelease":false}"#;
    assert_eq!(
        compare(release, "1.9.9"),
        Some(State::Available([1, 10, 0]))
    );
    assert_eq!(compare(release, "1.10.0"), Some(State::Current));
    assert_eq!(compare(release, "2.0.0"), Some(State::Current));
    assert_eq!(compare(br#"{"message":"rate limit"}"#, "1.0.0"), None);
    assert_eq!(version("v1.5.0-beta"), None);
}
#[test]
#[ignore = "Uses the public GitHub release API"]
fn github_live() {
    let result = latest();
    println!("{result:?}");
    assert!(result.is_some());
}
