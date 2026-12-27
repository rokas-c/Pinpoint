# Pinpoint

A native Rust crosshair overlay for Windows x64 and macOS 12+ on Apple Silicon and Intel.

On macOS open **Pinpoint.app**. On Windows use **Pinpoint.exe**. Choose a preset, and minimize the editor to play. Closing the window exits the app. Launching the executable a second time restores the existing window.

While the editor is in front and covers the aiming point, the real overlay hides to keep the controls clear. Move the editor away from the center, switch to your game, or minimize to see the actual overlay. The overlay never takes focus or receives mouse input. Use borderless or windowed mode. Exclusive fullscreen or a game that blocks overlays may prevent it from appearing. Check the rules of the games you play.

## Editing

- Drag a preset up or down to change the order. Hover over the row to delete it. Use Undo and Redo to recover changes.

- Select a preset to edit it in place. The **+** beside Presets copies the selected design into a new slot. Up to nine presets are stored. Use the pencil or F2 to rename, and the trash icon to delete.
- **Reset** restores the starting design for that preset. For copies, that means the design at the time you made the copy.
- Each of **Lines**, **Dot**, **Ring** and **Outline** has a separate switch, opacity and color. The four arrow buttons show or hide individual arms. Switch Lines off entirely for a standalone dot or ring.
- Click a value to enter a number and press Enter. To fine-tune by one unit, hover over a slider and use the mouse wheel or arrow keys. Escape cancels a numeric edit.
- Click the hex value or rainbow circle to select a custom color. Paste a six-digit hex code with Ctrl+V. Click Apply.
- The preview zoom only changes the editor. Choose 1× for actual physical pixels. Large reticles scale down to fit. Click the scene name to choose Prism, Graphite, Snow or Grid.
- In **Settings**, choose a monitor or enter X and Y offsets in physical pixels. Positive values move the reticle right and down. Center overlay resets both offsets.

## Global shortcuts

| Action | Preferred shortcut |
| --- | --- |
| Toggle overlay | Ctrl + Alt + X |
| Next preset | Ctrl + Alt + N |
| Show or minimize the editor | Ctrl + Alt + E |

If another application already uses a combination, Pinpoint tries alternate letters. Settings shows the shortcuts actually registered in this session.

On macOS, Ctrl + Option replaces Ctrl + Alt. Settings save locally in `~/Library/Application Support/Pinpoint/profiles.json` on macOS and `%LOCALAPPDATA%\Pinpoint\profiles.json`. To back up presets, close Pinpoint and copy this file. To return to factory defaults, close Pinpoint and rename the file.

## Implementation and build

The app uses Rust, Win32 layered windows or an AppKit panel and a blocking message loop. It uploads a small premultiplied pixel buffer when the design or position changes. The editor releases its drawing canvas, cached fonts and background when minimized. No continuous rendering loop, game memory access, injection, network access or desktop capture is used. Rust draws the icon, glass material and preview textures procedurally.

The design takes inspiration from [Apple’s Liquid Glass presentation](https://developer.apple.com/videos/play/wwdc2025/219/). The Windows implementation is independent of Apple frameworks and artwork.

For a local Mac build, install Xcode command line tools and stable Rust. Run `cargo run --release` for the native architecture. To make a universal app bundle, run `rustup target add aarch64-apple-darwin x86_64-apple-darwin` followed by `bash macos/build.sh`.

Use stable Rust on Windows with the x64 MSVC toolchain and Windows SDK or the x86_64-pc-windows-gnu toolchain. From this folder, run the following commands.

```powershell
cargo test --locked --release
cargo build --locked --release
```

By default Cargo writes the binary to `target\release\pinpoint.exe`. To embed the Explorer icon and version metadata, make rc.exe (MSVC) or windres with its preprocessor (GNU) available on PATH. With a standalone windres and Git for Windows' cat.exe on PATH, set `$env:PINPOINT_PREPROCESSOR='cat.exe'` before building. Missing resource tools only affect the executable metadata and icon.

The release was compiled for x86_64-pc-windows-gnu. Dependency notices are in THIRD-PARTY-NOTICES.txt.
