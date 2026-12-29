use std::{env, path::PathBuf, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        println!("cargo:rerun-if-changed=macos/window.m");
        let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            _ => panic!("unsupported macOS architecture"),
        };
        let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("window.o");
        assert!(
            Command::new("xcrun")
                .args([
                    "clang",
                    "-arch",
                    arch,
                    "-mmacosx-version-min=12.0",
                    "-O2",
                    "-fobjc-arc",
                    "-c",
                    "macos/window.m",
                    "-o"
                ])
                .arg(&obj)
                .status()
                .unwrap()
                .success()
        );
        println!("cargo:rustc-link-arg={}", obj.display());
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=Carbon");
        println!("cargo:rustc-link-lib=framework=GameController");
        println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=objc");
        return;
    }
    println!("cargo:rerun-if-changed=assets/pinpoint.rc");
    println!("cargo:rerun-if-changed=assets/pinpoint.ico");
    println!("cargo:rerun-if-changed=assets/pinpoint.manifest");
    println!("cargo:rerun-if-env-changed=PINPOINT_PREPROCESSOR");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let resource = out.join(if msvc { "icon.res" } else { "icon.o" });
    let status = if msvc {
        Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&resource)
            .arg("assets/pinpoint.rc")
            .status()
    } else {
        let mut rc = Command::new("windres");
        if let Ok(pre) = env::var("PINPOINT_PREPROCESSOR") {
            rc.arg(format!("--preprocessor={pre}"));
        }
        rc.args(["-i", "assets/pinpoint.rc", "-O", "coff", "-o"])
            .arg(&resource)
            .status()
    };
    if status.is_ok_and(|s| s.success()) {
        println!("cargo:rustc-link-arg={}", resource.display())
    } else {
        println!(
            "cargo:warning=Resource compiler unavailable. Building without the Explorer icon."
        );
    }
}
