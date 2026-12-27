# Pinpoint

A native Rust crosshair overlay for Windows x64 and macOS 12+ on Apple Silicon and Intel.

[Download the latest release](https://github.com/rokas-c/Pinpoint/releases/latest) · [Build and test results](https://github.com/rokas-c/Pinpoint/actions/workflows/build.yml)

![Pinpoint showing the Classic crosshair in the transparent editor with Grid at 2×](assets/preview.png)

## Get started

| Platform | Download | Launch |
| --- | --- | --- |
| Windows 10/11 x64 | `Pinpoint-Windows-x64.zip` | Extract the folder and run **Pinpoint.exe** |
| macOS 12 or later | `Pinpoint-macOS-universal.zip` | Unzip and move **Pinpoint.app** into Applications |

The Windows app is unsigned. The Mac app is ad hoc signed and has no Apple notarization. Your operating system may ask you to verify the app or block it. You can also build from source.

## Choose where the crosshair appears

Click **Global · Display 1** in the top toolbar. This button shows the current target.

- **Global** keeps the crosshair on the selected monitor whenever the overlay is enabled, even over the editor. Pick the monitor in Settings.
- **Only while an app is in front** follows the foreground window of the chosen running game or app. Switch away and the overlay disappears. Switch back and it returns. Open the game first and click **Refresh** if needed. If you have multiple windows of the same app, the selection follows whichever of its windows is active.

Minimize the editor while playing. Closing Pinpoint stops the overlay. Use borderless or windowed mode. Exclusive fullscreen, games that restrict overlays, or windows the OS cannot identify may prevent it from appearing. Check your game's rules before use.

## Full-window glass

**Settings → Glass tint** adjusts the entire editor from 22% to 100%. Lower values let more of the desktop show through. Higher values give labels more contrast. The slider has no effect on the crosshair itself.

On Windows the editor uses per-pixel transparency. Turn on **Frost blur** in Settings for a softer acrylic effect. Leave it off if your compositor makes the background opaque. On macOS it uses AppKit's glass effect when supported and a visual effect view on older releases. The amount of blur varies with the OS, graphics environment and transparency settings. No screenshots of the desktop are used for this effect.

## Editing

- **Reorder** by dragging a row up or down. The blue line shows the drop location. Reordering keeps the active design selected and changes the order used by the global shortcut.
- **Delete** by hovering over a row and clicking the trash icon, or press Delete on the selected preset. Confirm the name in the dialog. Pinpoint keeps at least one preset.
- **Duplicate** with the **+** beside Presets. The new copy starts with your current design. Use the pencil to rename a preset. There are nine slots.
- **Undo and redo** with the curved arrows. A slider drag counts as one edit. The last 40 design and preset edits, including deletions, are recoverable until you quit.
- **Reset** restores the starting design for that preset. For copies, that means the design at the time you made the copy.
- Each of **Lines**, **Dot**, **Ring** and **Outline** has a separate switch, opacity and color. The four arrow buttons show or hide individual arms. Switch Lines off entirely for a standalone dot or ring.
- Click a value to enter a number and press Enter. To fine-tune by one unit, hover over a slider and use the mouse wheel or arrow keys. Escape cancels a numeric edit.
- Click the hex value or rainbow circle to select a custom color. Paste a six-digit hex code and click Apply.
- The preview zoom only changes the editor. Choose 1× for actual physical pixels. Large reticles scale down to fit. Click the scene name to choose Grid, Prism, Graphite or Snow. Grid is the first preview on a fresh install or upgrade from 1.1.
- In **Settings**, choose a monitor or enter X and Y offsets in physical pixels. Positive values move the reticle right and down. Center overlay resets both offsets.

## Shortcuts

| Action | Windows | macOS |
| --- | --- | --- |
| Toggle overlay globally | Ctrl + Alt + X | Control + Option + X |
| Cycle presets globally | Ctrl + Alt + N | Control + Option + N |
| Show or minimize globally | Ctrl + Alt + E | Control + Option + E |
| Select preset 1–9 in editor | Ctrl + 1–9 | Command + 1–9 |
| Duplicate | Ctrl + D | Command + D |
| Rename | F2 | Command + R |
| Undo | Ctrl + Z | Command + Z |
| Redo | Ctrl + Shift + Z | Command + Shift + Z |

If another application already uses a combination, Pinpoint tries alternate letters. Settings shows the shortcuts actually registered in this session.

The app saves presets, the preview, glass tint and the selected app identifier locally. Windows uses an executable path and macOS uses the bundle identifier or executable path. After transferring settings to a different machine, reselect the app if its path has changed.

Settings save locally in `~/Library/Application Support/Pinpoint/profiles.json` on macOS and `%LOCALAPPDATA%\Pinpoint\profiles.json`. To back up presets, close Pinpoint and copy this file. To return to factory defaults, close Pinpoint and rename the file.

## Implementation and build

The app uses Rust, Win32 layered windows or an AppKit panel and a blocking message loop. It uploads a small premultiplied pixel buffer when the design or position changes. The editor releases its drawing canvas, cached fonts and background when minimized. No continuous rendering loop, game memory access, injection, network access or desktop capture is used. Rust draws the icon, glass material and preview textures procedurally.

The material in [glass.rs](src/glass.rs) adapts the superellipse distance function, lens curve and directional glow from [OverShifted/LiquidGlass](https://github.com/OverShifted/LiquidGlass/blob/3797fa541c1f026c521a75885ee271f03bdf9f0f/assets/shaders/BatchRenderer2D.glsl) by Sepehr Kalanaki, under the [MIT license](licenses/LiquidGlass-MIT.txt). The Rust implementation adds pointer highlights and caches the large panels.

For a local Mac build, install Xcode command line tools and stable Rust. Run `cargo run --release` for the native architecture. To make a universal app bundle, run `rustup target add aarch64-apple-darwin x86_64-apple-darwin` followed by `bash macos/build.sh`.

Use stable Rust on Windows with the x64 MSVC toolchain and Windows SDK or the x86_64-pc-windows-gnu toolchain. From this folder, run the following commands.

```powershell
cargo test --locked --release
cargo build --locked --release
```

By default Cargo writes the binary to `target\release\pinpoint.exe`. To embed the Explorer icon and version metadata, make rc.exe (MSVC) or windres with its preprocessor (GNU) available on PATH. With a standalone windres and Git for Windows' cat.exe on PATH, set `$env:PINPOINT_PREPROCESSOR='cat.exe'` before building. Missing resource tools only affect the executable metadata and icon.

The overlay uses Windows foreground and location events. On macOS it listens for workspace changes and checks window geometry four times per second while a selected app is in front. Global mode does not poll. The Mac adapter reads the front app's on-screen window bounds, which can include title bars. Use an offset for games with custom frames.

Dependency notices are in THIRD-PARTY-NOTICES.txt.
