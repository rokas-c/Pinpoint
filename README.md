# Pinpoint

A native Rust crosshair overlay for Windows x64 and macOS 12+ on Apple Silicon and Intel.

[Download the latest release](https://github.com/rokas-c/Pinpoint/releases/latest) · [Build and test results](https://github.com/rokas-c/Pinpoint/actions/workflows/build.yml)

![Pinpoint showing the Classic crosshair at 2× against the procedural Prism background](assets/preview.png)

## Get started

| Platform | Download | Launch |
| --- | --- | --- |
| Windows 10/11 x64 | `Pinpoint-Windows-x64.zip` | Extract the folder and run **Pinpoint.exe** |
| macOS 12 or later | `Pinpoint-macOS-universal.zip` | Unzip and move **Pinpoint.app** into Applications |

The Windows app is unsigned. The Mac app is ad hoc signed and has no Apple notarization. Your operating system may ask you to verify the app or block it. You can also build from source.

Choose a preset and **minimize to play**. Closing the window exits the app.

While the editor is in front and covers the aiming point, the real overlay hides to keep the controls clear. Move the editor away from the center, switch to your game, or minimize to see the actual overlay. The overlay never takes focus or receives mouse input. Use borderless or windowed mode. Exclusive fullscreen or a game that blocks overlays may prevent it from appearing. Check the rules of the games you play.

## Editing

- **Reorder** by dragging a row up or down. The blue line shows the drop location. Reordering keeps the active design selected and changes the order used by the global shortcut.
- **Delete** by hovering over a row and clicking the trash icon, or press Delete on the selected preset. Confirm the name in the dialog. Pinpoint keeps at least one preset.
- **Duplicate** with the **+** beside Presets. The new copy starts with your current design. Use the pencil to rename a preset. There are nine slots.
- **Undo and redo** with the curved arrows. A slider drag counts as one edit. The last 40 design and preset edits, including deletions, are recoverable until you quit.
- **Reset** restores the starting design for that preset. For copies, that means the design at the time you made the copy.
- Each of **Lines**, **Dot**, **Ring** and **Outline** has a separate switch, opacity and color. The four arrow buttons show or hide individual arms. Switch Lines off entirely for a standalone dot or ring.
- Click a value to enter a number and press Enter. To fine-tune by one unit, hover over a slider and use the mouse wheel or arrow keys. Escape cancels a numeric edit.
- Click the hex value or rainbow circle to select a custom color. Paste a six-digit hex code and click Apply.
- The preview zoom only changes the editor. Choose 1× for actual physical pixels. Large reticles scale down to fit. Click the scene name to choose Prism, Graphite, Snow or Grid.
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

On macOS, Ctrl + Option replaces Ctrl + Alt. Settings save locally in `~/Library/Application Support/Pinpoint/profiles.json` on macOS and `%LOCALAPPDATA%\Pinpoint\profiles.json`. To back up presets, close Pinpoint and copy this file. To return to factory defaults, close Pinpoint and rename the file.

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

The release was compiled for x86_64-pc-windows-gnu. Dependency notices are in THIRD-PARTY-NOTICES.txt.
