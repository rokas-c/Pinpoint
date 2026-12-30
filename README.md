<p align="center">
  <img src="assets/icon.png" width="100" alt="">
</p>
<h1 align="center">Pinpoint</h1>
<p align="center"><strong>Free, open-source custom crosshair overlay for Windows and macOS</strong></p>
<p align="center">
  <a href="https://github.com/rokas-c/Pinpoint/releases/latest/download/Pinpoint-Windows-x64.zip"><strong>Download for Windows</strong></a>
  · <a href="https://github.com/rokas-c/Pinpoint/releases/latest/download/Pinpoint-macOS-universal.zip"><strong>Download for Mac</strong></a>
  · <a href="https://rokas-c.github.io/Pinpoint/">Website</a>
  · <a href="https://github.com/rokas-c/Pinpoint/releases/latest">Release notes</a>
</p>

Pinpoint puts a click-through crosshair at the center of your monitor or a single game window. Create a dot, ring or custom reticle, then switch designs automatically when you change games. Pinpoint runs natively on Windows and Mac, is written in Rust, and works without an account.

![Pinpoint crosshair editor on Windows switching presets, colors and zoom against the preview grid](assets/editor.gif)

[Still screenshot](docs/preview.png) · [Copy a crosshair code](https://rokas-c.github.io/Pinpoint/#presets) · [Set up game profiles](#switch-presets-by-game) · [Try aim practice](#crosshair-testing)

**Looking for a free alternative to Crosshair X?** Start with a preset, compare it on light and dark backgrounds, then try a 20-second aim drill. Close the editor to keep the overlay running in the Windows tray or Mac menu bar.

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

## Editor controls

The table uses Windows keys. On Mac, use **Command + K** for search, **Command + B** for the sidebar, and **Command + Shift + M** for the floating editor. Command + M minimizes the window. Click the menu bar sight for preset selection and editor controls.

The first time you open the editor, choose a crosshair from the gallery. Use the arrow keys or click a design and select **Use preset**. Existing profiles open directly in the editor.

| Control | What it does |
| --- | --- |
| **Ctrl + K** or the magnifying glass | Search commands and presets. Type a name, use the arrows and press Enter. Search for **starter** to reopen the gallery. |
| **Ctrl + B** or the sidebar icon | Collapse the sidebar to a strip of crosshairs, or expand it. Hover over an icon for its name. |
| **Ctrl + M** or the small window icon | Float a mini editor above other windows. Drag its title bar, switch presets and adjust a layer’s size, opacity, color or visibility. Press Escape or click the expand icon to return. |
| Right-click a preset | Select, rename, duplicate, copy a share code, link a game, open Testing or delete the preset. |
| Right-click the tray icon | Select a preset directly, toggle the overlay, open either editor or quit. |
| **Settings → Reduce motion** | Skip editor transitions and moving highlights. Preset changes apply instantly to the overlay regardless of this setting. |

Click the hex value in the editor and select **Eyedropper** to sample one screen pixel at the pointer. Click to pick a color, then select **Apply**. Escape cancels the sample. The eyedropper keeps no screen image.

## Customize your crosshair

- Pick a preset, then edit **Lines**, **Dot**, **Ring** and **Outline** independently. Choose the visible arms, line ends, rotation, gap, shape, opacity and colors. Click a color value to paste a six-digit hex code.
- Drag a slider, hover and scroll for one-unit changes, or click a number to type a value. Press Enter to apply or Escape to cancel.
- Drag presets up or down. **+** duplicates the selected design. Click the pencil to rename or hover over a row to delete. Keep up to nine presets.
- Undo up to 40 edits during a session, including deletions. A slider drag counts as one edit. **Reset** returns a preset to its original design.
- Open the **Grid** menu to check the crosshair against different backgrounds. Zoom affects only the preview. At **1×**, one pixel in the crosshair matches one physical display pixel, unless the preview needs to fit a large design.

Pinpoint saves edits automatically and restores the last selected preset. On Windows, enable **Launch at Windows sign-in** to start in the tray. Turn it off before moving the executable, then re-enable it from the new location.

## Switch presets by game

Open the game, pick a preset and choose **Game profiles** in the sidebar. Click the game to assign it. Its preset name appears beside it. To change the assignment, select a different preset and repeat. Click an already checked game to unlink it, even after the game closes.

In **Global** mode the overlay uses the focused game's design on the selected monitor. Switching to an unassigned app restores your manual selection. If you limit the overlay to one app, that visibility restriction still applies. Renaming or moving presets preserves assignments. Duplicating a preset copies just its design.

## Gaming controls

On Mac, use **Control + Option** in place of **Ctrl + Alt**. On a supported gamepad, hold Options or Menu and tap D-pad left or right. Right-click switching listens for secondary clicks while enabled. The wheel listens for movement and scrolling only while open. Controller support enables gamepad input in the background.

Select a preset and open **Gaming** in the sidebar. New global shortcuts, mouse input and controller support start off. Enable what you use and close the sheet with **Done**.

| Control | How it works |
| --- | --- |
| Hold to hide | Hold Ctrl + Alt + H. Release H to restore the overlay. |
| While holding right click | Select **Switch preset**, then use the arrows next to **Aiming preset** to choose your second crosshair. Hold the right mouse button to switch and release it to return. You can also select **Hide crosshair** or **Off**. |
| Crosshair wheel | Hold Ctrl + Alt + W, move the mouse toward a preset or scroll, then release W. Return to the center or press Escape to cancel. The game still receives mouse input. |
| Preset shortcut | Assign Ctrl + Alt + 1 through 9. The selector skips numbers already assigned. A shortcut stays with the preset when you drag it to another row. |
| Controller | On an XInput controller, hold View / Back and tap D-pad left or right. The game can also respond to those buttons. |

Switching by shortcut, wheel or controller in a linked game temporarily overrides its preset until focus changes. In other apps the selection becomes the saved manual preset. Hidden profiles and the main overlay switch always take priority. If a key shows **Unavailable**, try a different number or free the shortcut in the other app and re-enable it.

### Game profiles and calibration

**Game profiles** lists linked games first, followed by running apps on Mac. On Windows, it also suggests installed games. Opening it on Windows or choosing **Refresh** checks known executable locations in local Steam libraries and common install folders for Counter-Strike 2, Rust, Escape from Tarkov, Halo Infinite and Destiny 2. If a game is missing, launch it and refresh. Detection never assigns a preset automatically.

Link a game and click the sliders icon on its row to hide the sight in that game, select a specific monitor or set a separate position. The default monitor follows the main display setting or selected app window. A fixed monitor overrides window centering and falls back to the default while disconnected.

Open **Gaming → Calibrate** for the default position or **Game settings → Calibrate** for one game. The grid magnifies small adjustments. Arrow keys move one physical pixel, Shift + arrow moves ten, **Center** zeros both axes and **Revert** restores the starting position. **Use default** in Game settings clears the game's offset override.

**Gaming → Game guide** includes display suggestions and links to [Valve](https://help.steampowered.com/en/faqs/view/09a0-4879-4353-ef95), [Facepunch](https://support.facepunchstudios.com/hc/en-us/articles/6142365522577-Can-I-use-third-party-crosshairs-in-Rust), [Halo Support](https://support.halowaypoint.com/hc/en-us/articles/4407649252116-Guide-to-Halo-Infinite-Game-Settings) and [Bungie](https://help.bungie.net/hc/en-us/articles/360049199891-Destiny-2-PC-and-Third-Party-Application-Feature-Compatibility). Display recommendations do not guarantee permission or compatibility. Check current game, server and tournament rules.

## Crosshair testing

Open **Testing** in the sidebar. Choose a preset with the top-left arrows. Changes here leave your saved designs, active game profiles and editor selection alone. The regular overlay hides while the testing window is focused. Click **Editor** to return.

- **Aim practice** runs for 20 seconds. Choose stationary, moving or disappearing targets. Disappearing targets last 900 ms. Click the red targets with your crosshair. Accuracy counts hits divided by shots. Average reaction measures time from target appearance to a successful hit, including the time to move the mouse. Expired targets are counted separately. Try holding right click in the range after configuring **Gaming → Switch preset**.
- **Compare** shows two designs over the same scene. Click either side to put both crosshairs at the same spot.
- **Visibility** estimates contrast at the selected point and against light and dark backgrounds. The 0–100 score uses the opacity-weighted mean of the crosshair pixels’ luminance contrast after compositing at 1×. Equal luminance scores zero and each pixel reaches full credit at 7:1. This is a comparison aid. It does not measure aim skill or certify accessibility. The three color vision previews approximate protanopia, deuteranopia and tritanopia using [Machado, Oliveira and Fernandes (2009)](https://doi.org/10.1109/TVCG.2009.113).
- **Movement** simulates strafing, five-shot recoil or both at three speeds inside the editor. The preview has no connection to your game controls.

Choose **Grid** for the background menu, including light, dark and seven game scenes. **+ Image** opens a local PNG or JPEG up to 24 MiB, 8,192 pixels per side and 16 megapixels. The image stays in memory until you leave Testing. Pinpoint does not upload it. Escape stops a round or animation, closes a menu, or returns to the editor.

## Share a crosshair

Try [Ice Dot, Lime T or Amber Ring](https://rokas-c.github.io/Pinpoint/#presets). Copy a preset code on the website, open **Share preset** in Pinpoint and choose **Import code**.

Choose **Share preset → Copy code** and send the 42-character `PP1-` code. To receive a design, copy its code and choose **Share preset → Import code**, then name the new preset. Import requires one free slot and supports Undo. Codes contain the design only. Names, game paths, offsets and settings stay local.

## Check for updates

**Settings → Updates** shows the installed version and a **Check now** button. Pinpoint checks the public GitHub release API at launch and every 24 hours while running. Turn off **Check automatically** to use manual checks only. The request sends no game or preset data. When a newer stable release is available, choose **Get update** to open the official GitHub download page. Quit Pinpoint before replacing the app.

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

If one of the three built-in global shortcuts is already taken, Pinpoint tries alternate letters. Settings lists the shortcuts registered in the current session.

## Rendering and privacy

The editor uses a transparent surface with Windows acrylic or native AppKit glass where available. The operating system controls blur. The editor respects reduced motion and requests animation frames for transitions and active testing drills. Selection highlights, switches, panels and zoom animate independently of the in-game reticle. Hiding or minimizing releases the editor canvas.

Pinpoint uses a separate, click-through window. It does not inject code or read game memory. The eyedropper uses the native Mac color sampler or reads a single pixel on Windows. Windows uses foreground and window events, with a timer fallback. macOS checks window geometry four times a second while the selected app is in front. Global mode needs no position polling. On Windows, Pinpoint registers for raw mouse input only while ADS is enabled with the overlay on or while the wheel is open. It uses movement only for the open wheel. XInput polling runs only when controller support is enabled and slows down when no controller is connected.

Grid, Graphite, Snow and Prism work offline. Selecting **CS2**, **Rust** or **Tarkov** downloads the corresponding [store screenshot](assets/scenes/SOURCES.txt) from Steam’s image CDN over HTTPS on first use. The JPEG stays in the local `Scenes` folder for offline use. If the download fails, select the scene again to retry. The request uses a fixed image URL and includes no preset or app selection data.

Quit Pinpoint before backing up or replacing `profiles.json`. This file stores designs, the selected app identifier, display offsets, scene and zoom. On Windows the identifier is an executable path. On macOS it is a bundle ID or executable path.

| Platform | Local data folder |
| --- | --- |
| Windows | `PinpointData` beside `Pinpoint.exe` |
| macOS | `~/Library/Application Support/Pinpoint` for an installed app, or `PinpointData` beside a portable app |

### Portable storage on macOS

For an installed copy, keep `Pinpoint.app` in Applications. To carry your setup, quit Pinpoint and move the app into its own writable folder outside Applications. Launch it there to copy your existing profiles and downloaded scenes into `PinpointData`. Take both the app and that folder with you. If macOS runs a downloaded app from a temporary location, Pinpoint uses Application Support. No files are saved inside the signed app bundle.

### Portable storage on Windows

Run `Pinpoint.exe` from a writable folder. Pinpoint stores profiles and downloaded scenes in `PinpointData` beside the executable. When upgrading, it copies existing profiles and cached scenes from `%LOCALAPPDATA%\Pinpoint` once and leaves the originals in place. A profile that already travels with the app takes priority.

Quit Pinpoint from the tray before copying **both** `Pinpoint.exe` and `PinpointData` to another computer or unplugging a drive. Windows sign-in preferences stay on the original PC. You may need to relink games installed at different paths.

If the folder is read-only, Pinpoint saves to `%LOCALAPPDATA%\Pinpoint` on that PC instead. For a read-only drive with an existing portable profile, it keeps a separate local copy under `ReadOnly-…`. Changes made there stay on that PC.

### Windows displays and rendering

The monitor selector shows resolution and refresh rate. Pinpoint uses the primary display while your chosen monitor is disconnected and returns to it when Windows reports the same monitor ID again. Selecting another display replaces that preference.

On Windows Server and Remote Desktop, Pinpoint uses per-pixel transparency because acrylic can turn opaque. Windows DirectComposition handles the editor layers, including panel motion and opacity. Rust draws the text, controls and crosshair. The animation clock follows the editor display up to 360 Hz and stops when transitions finish. Actual frame rates depend on the machine. To troubleshoot graphics drivers, quit Pinpoint and set the environment variable `PINPOINT_SOFTWARE=1` before launching it again.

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

### Signing a Windows release

With the Windows SDK installed, set `PINPOINT_SIGNING_THUMBPRINT` to the thumbprint of your code-signing certificate in the Windows personal certificate store. Run `./sign-windows.ps1 -Exe ./target/release/pinpoint.exe` before packaging. The script uses SignTool to sign and timestamp a temporary copy. It replaces the executable only after verifying the publisher and timestamp. Use a publicly trusted certificate for distribution. Signing alone cannot guarantee a warning-free download.

## License

Pinpoint’s original source code is licensed under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`). Copyright © 2026 rokas-c and contributors. You may redistribute and modify the code under those terms. It comes without warranty. The [LiquidGlass license](licenses/LiquidGlass-MIT.txt), [dependency notices](THIRD-PARTY-NOTICES.txt) and game screenshot rights remain separate.

## Credits

The [glass renderer](src/glass.rs) adapts the superellipse distance, lens and highlight functions in [OverShifted/LiquidGlass](https://github.com/OverShifted/LiquidGlass/blob/3797fa541c1f026c521a75885ee271f03bdf9f0f/assets/shaders/BatchRenderer2D.glsl) by Sepehr Kalanaki under the [MIT license](licenses/LiquidGlass-MIT.txt). See [dependency notices](THIRD-PARTY-NOTICES.txt).

Optional screenshots belong to Valve, Facepunch Studios and Battlestate Games. Pinpoint is an independent project.
