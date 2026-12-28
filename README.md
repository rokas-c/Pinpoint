<p align="center">
  <img src="assets/icon.png" width="100" alt="">
</p>
<h1 align="center">Pinpoint</h1>
<p align="center">A native Rust crosshair for Windows and macOS</p>
<p align="center">
  <a href="https://github.com/rokas-c/Pinpoint/releases/latest/download/Pinpoint-Windows-x64.zip"><strong>Download for Windows</strong></a>
  · <a href="https://github.com/rokas-c/Pinpoint/releases/latest/download/Pinpoint-macOS-universal.zip"><strong>Download for Mac</strong></a>
  · <a href="https://github.com/rokas-c/Pinpoint/releases/latest">Release notes</a>
</p>

![Pinpoint switching presets, layers and zoom in the Windows editor](assets/editor.gif)

[View a still image](assets/preview.png)

Keep a crosshair in the center of a monitor or let it follow one game's active window. The overlay passes clicks through to your game. You can close the editor and keep playing.

## Getting started

| Platform | Install | Reopen the editor |
| --- | --- | --- |
| Windows 10 or 11, x64 | Extract the ZIP and open **Pinpoint.exe** | Click the sight icon in the system tray, under the arrow beside the clock |
| macOS 12 or later, Apple silicon and Intel | Unzip and move **Pinpoint.app** into Applications | Click the sight in the menu bar and choose **Open Pinpoint**, or click the Dock icon |

**Upgrading from an earlier version?** Quit the old instance before replacing it. On Windows, use the tray menu if available. On a Mac, press Command + Q. Pinpoint reads your existing presets on the next launch.

The Windows executable is unsigned. The universal Mac app is ad hoc signed and has no Apple notarization. Your operating system may ask you to verify the app or block it. You can also [build it locally](#build-from-source).

## Position your crosshair

1. Open a game in a window or borderless fullscreen.
2. Click **Global · Display 1** in the top bar. Choose **Global** for a fixed monitor, or select a running app. Use **Refresh** if you just opened it.
3. In **Settings**, choose a monitor for Global mode or fine-tune the horizontal and vertical offsets in physical pixels. **Center overlay** clears both offsets.
4. Close or minimize the editor. Use **Quit Pinpoint** to stop the overlay completely.

App mode follows the chosen app’s front window and disappears when you switch away. Windows uses the client area. On macOS, the window bounds may include a title bar. Exclusive fullscreen, games that restrict overlays, or windows the system cannot identify may prevent it from appearing. Check your game's rules before playing.

## Design a preset

- Pick a preset, then edit **Lines**, **Dot**, **Ring** and **Outline** independently. Choose the visible arms, line ends, rotation, gap, shape, opacity and colors. Click a color value to paste a six-digit hex code.
- Drag a slider, hover and scroll for one-unit changes, or click a number to type a value. Press Enter to apply or Escape to cancel.
- Drag presets up or down. **+** duplicates the selected design. Click the pencil to rename or hover over a row to delete. Keep up to nine presets.
- Undo up to 40 edits during a session, including deletions. A slider drag counts as one edit. **Reset** returns a preset to its original design.
- Open the **Grid** menu to check the crosshair against different backgrounds. Zoom affects only the preview. At **1×**, one pixel in the crosshair matches one physical display pixel, unless the preview needs to fit a large design.

Pinpoint saves edits automatically and restores the last selected preset. On Windows, enable **Launch at Windows sign-in** to start in the tray. Turn it off before moving the executable, then re-enable it from the new location.

## Shortcuts

| Action | Windows | macOS |
| --- | --- | --- |
| Toggle overlay globally | Ctrl + Alt + X | Control + Option + X |
| Next preset globally | Ctrl + Alt + N | Control + Option + N |
| Show or minimize globally | Ctrl + Alt + E | Control + Option + E |
| Select preset 1–9 | Ctrl + 1–9 | Command + 1–9 |
| Duplicate | Ctrl + D | Command + D |
| Rename | F2 | Command + R |
| Undo | Ctrl + Z | Command + Z |
| Redo | Ctrl + Shift + Z | Command + Shift + Z |

If a global shortcut is already taken, Pinpoint tries alternate letters. Settings lists the shortcuts registered in the current session.

## Rendering and privacy

The editor uses a transparent surface with Windows acrylic or native AppKit glass where available. The operating system controls blur. The editor respects reduced motion and requests animation frames only during transitions. Selection highlights, switches, panels and zoom animate independently of the in-game reticle. Hiding or minimizing releases the editor canvas.

Pinpoint uses a separate, click-through window. It does not inject code, read game memory or capture the desktop. Windows uses foreground and window events, with a timer fallback. macOS checks window geometry four times a second while the selected app is in front. Global mode needs no position polling.

Grid, Graphite, Snow and Prism work offline. Selecting **CS2**, **Rust** or **Tarkov** downloads the corresponding [store screenshot](assets/scenes/SOURCES.txt) from Steam’s image CDN over HTTPS on first use. The JPEG stays in the local `Scenes` folder for offline use. If the download fails, select the scene again to retry. The request uses a fixed image URL and includes no preset or app selection data.

Quit Pinpoint before backing up or replacing `profiles.json`. This file stores designs, the selected app identifier, display offsets, scene and zoom. On Windows the identifier is an executable path. On macOS it is a bundle ID or executable path.

| Platform | Local data folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Pinpoint` |
| macOS | `~/Library/Application Support/Pinpoint` |

## Build from source

Use stable Rust. On Windows, install the x64 MSVC toolchain and the Windows SDK with `rc.exe` on PATH. The GNU toolchain also works with `windres` and a compatible preprocessor. The resource compiler embeds the executable icon and version.

```sh
cargo test --locked --release
cargo build --locked --release
```

On macOS, install the Xcode command line tools. To build a universal app bundle, run the following from the repository root.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash macos/build.sh
dist/Pinpoint.app/Contents/MacOS/Pinpoint --smoke-test
```

The [build workflow](https://github.com/rokas-c/Pinpoint/actions/workflows/build.yml) runs tests and checks the packaged Mac app. The Windows tray test uses a temporary profile. Quit other instances before running `./tests/windows-tray.ps1` from PowerShell after a release build.

## License

Pinpoint’s original source code is licensed under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`). Copyright © 2026 rokas-c and contributors. You may redistribute and modify the code under those terms. It comes without warranty. The [LiquidGlass license](licenses/LiquidGlass-MIT.txt), [dependency notices](THIRD-PARTY-NOTICES.txt) and game screenshot rights remain separate.

## Credits

The [glass renderer](src/glass.rs) adapts the superellipse distance, lens and highlight functions in [OverShifted/LiquidGlass](https://github.com/OverShifted/LiquidGlass/blob/3797fa541c1f026c521a75885ee271f03bdf9f0f/assets/shaders/BatchRenderer2D.glsl) by Sepehr Kalanaki under the [MIT license](licenses/LiquidGlass-MIT.txt). See [dependency notices](THIRD-PARTY-NOTICES.txt).

Optional screenshots belong to Valve, Facepunch Studios and Battlestate Games. Pinpoint is an independent project.
