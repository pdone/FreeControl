<p align="center">
  <img src="assets/icons/desktop/128x128.png" width="128" height="128" alt="FreeControl" />
</p>

<h1 align="center">FreeControl</h1>

<p align="center">
  <a href="https://github.com/pdone/FreeControl/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/pdone/FreeControl/ci.yml?style=for-the-badge" alt="Build status" /></a>
  <a href="https://github.com/pdone/FreeControl/releases/latest"><img src="https://img.shields.io/github/release/pdone/FreeControl?style=for-the-badge" alt="Latest release" /></a>
  <a href="https://github.com/pdone/FreeControl/releases"><img src="https://img.shields.io/github/downloads/pdone/FreeControl/total?style=for-the-badge" alt="Downloads" /></a>
  <a href="https://github.com/pdone/FreeControl"><img src="https://img.shields.io/github/stars/pdone/FreeControl?style=for-the-badge" alt="Stars" /></a>
  <a href="https://github.com/pdone/FreeControl/issues"><img src="https://img.shields.io/github/issues/pdone/FreeControl?style=for-the-badge" alt="Issues" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/pdone/FreeControl?style=for-the-badge" alt="License" /></a>
</p>

<p align="center">Control Android devices on PC</p>

<p align="center">
  <a href="README.md">中文</a> | English | <a href="https://fc.awaw.cc/">Website</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/covers/dark/en/cover@2x.png" />
    <img src="assets/covers/light/en/cover@2x.png" alt="FreeControl cover: device list, multi-device mirroring, parameter panels and runtime" width="100%" />
  </picture>
</p>

FreeControl is a graphical shell around [scrcpy](https://github.com/Genymobile/scrcpy): the device list, parameter configuration, multi-device mirroring and runtime management all live in one desktop app, so you no longer type commands by hand.

## Features

- **Devices & connections**
  - **Device list**: one alias per device, mapped to a USB serial or `IP:port`, with add, rename and remove plus live online status
  - **Wireless pairing and discovery**: pair once with the on-device code, or list the devices on your network with wireless debugging on in one click
  - **Sorting and display**: sort by online status, name or last connection, or drag to reorder; switch the list between detailed and compact
  - **Display settings**: show or hide the toolbar and device-row entries one by one, with show-all and hide-all in one click
  - **Connection control**: connect or disconnect one device or all of them; several devices mirror at once, with processes and output managed by the app
- **Mirroring & parameters**
  - **App list**: read the launchable apps on the device, search, pin and sort them, then open one on the current mirror or in a new window
  - **Parameter panels**: the common options of six groups as controls, each mapped to its scrcpy long option name, with a "?" detail on every field
  - **Device parameters**: a device's own parameter set, taking priority over global parameters, switched on or off as a whole
  - **Floating controller**: a configurable quick-button strip per main-display session, with Home, Back, Menu, Screenshot, volume, mute and power by default; show or hide it per device from the device card, configure buttons and dock side in Settings, and on Windows it docks to the mirror window while floating freely elsewhere
  - **Command preview**: the exact command about to run, shown at the bottom and copyable
- **Runtime & maintenance**
  - **Runtime**: scrcpy and adb fetched on demand, channels tried in order and downloads verified against the official checksums
  - **In-app updates**: check for and download a new version from "About", verify it and replace in place, with an optional startup check
  - **Logs**: per-session output persisted, kept for 7 days / 30 days / forever
- **Appearance & language**
  - **Appearance**: light/dark themes and accent color, following the system by default, with a sidebar that collapses to an icon rail
  - **Interface scale**: four steps (100% / 115% / 130% / 150%) that grow text, icons and spacing together
  - **Interface and code fonts**: choose separate fonts for the interface and code areas, with missing glyphs falling back to the system stack
  - **Interface language**: Chinese or English, or follow the system
- **System integration**
  - **Tray (Windows)**: keep the app in the notification area when the window closes so mirroring continues
  - **Access control**: after setting an access password, lock automatically after an idle period, on restart or when sent to the tray, and lock immediately from the top bar
  - **External control**: once the local service is on, adapted external apps can discover the app and read or change device connections

## Interface

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/en/devices.png" />
        <img src="assets/screenshots/light/en/devices.png" alt="Devices page: device list and connection controls" />
      </picture><br />
      Devices — device list, connection control and sorting
    </td>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/en/apps.png" />
        <img src="assets/screenshots/light/en/apps.png" alt="App list dialog: search and open an app on the device" />
      </picture><br />
      App list — search the apps on a device and open one on the current mirror or in a new window
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/en/video.png" />
        <img src="assets/screenshots/light/en/video.png" alt="Video parameter page" />
      </picture><br />
      Parameters — the common options as controls
    </td>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/en/advanced.png" />
        <img src="assets/screenshots/light/en/advanced.png" alt="More page: launch app, network and custom arguments" />
      </picture><br />
      More — launch app, network and custom arguments
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/en/environment.png" />
        <img src="assets/screenshots/light/en/environment.png" alt="Runtime page" />
      </picture><br />
      Runtime — where scrcpy and adb are fetched
    </td>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/en/settings.png" />
        <img src="assets/screenshots/light/en/settings.png" alt="Settings page: appearance, fonts, interface language, controller, access control, external control, updates, tray and log settings" />
      </picture><br />
      Settings — appearance, fonts, language, controller, access control, external control, updates, tray and logs
    </td>
  </tr>
</table>

## Quick Start

### Download and run

Get the latest version from [Releases](https://github.com/pdone/FreeControl/releases/latest):

- **Windows 10 / 11** — grab `_windows_x64.exe` or `_windows_arm64.exe`, put it in any writable directory and double-click it; no installer is produced, and the app relies on the WebView2 runtime (install it with Microsoft's Evergreen bootstrapper if missing).
- **Linux** — run the AppImage directly; hand the deb to your system package manager.
- **macOS 11 and later** — pick `_macos_arm64.dmg` for Apple silicon or `_macos_x64.dmg` for Intel, open it and drag the app into Applications; the interface runs on the system WebKit (Safari 16.2 or newer).

You also need an Android device with USB debugging enabled.

The macOS artifacts are not notarized, so Gatekeeper blocks the first launch. Clear it either way: open System Settings → Privacy & Security and click Open Anyway, or run `xattr -dr com.apple.quarantine /Applications/FreeControl.app`.

### First run

1. **Get the runtime** — on first launch, go to the "Runtime" page and fetch scrcpy and adb.
2. **Add a device** — on the "Devices" page, add one: for USB, enter the serial listed by `adb devices`; for wireless, enter `IP:port` directly, or use "Network scan" / "Pairing code" to discover and pair a device. Devices and scan results can carry an alias.
3. **Connect and mirror** — click "Connect" on the device card. Several devices can be connected at once; the command preview at the bottom shows the exact command being run.
4. **Adjust as needed** — change the global parameters on the parameter pages, or set device parameters for a single device (they take priority over global parameters). The "App list" button on a device card opens an app, and can start another mirror window for it.

### Build from source

You additionally need Node.js 24 and npm, a stable Rust toolchain, and the platform build dependencies: the MSVC build tools on Windows, system libraries such as webkit2gtk on Linux, or the Xcode command-line tools on macOS (see `.github/workflows/ci.yml` for the list). Run `npm install` at the repo root, then build for your platform:

- **Windows** — `npm run app:build`, artifact at `src-tauri/target/release/FreeControl.exe`.
- **Linux** — `npm run tauri build -- --bundles appimage,deb`, artifacts under `src-tauri/target/release/bundle/`.
- **macOS** — `npm run tauri build -- --bundles dmg`, artifact under `src-tauri/target/release/bundle/dmg/`.

The macOS artifacts are ad-hoc signed and not notarized, so the first launch needs the clearance described above. For local development, `npm run app:dev` starts the whole app (the UI runs at `http://localhost:1420`) and the common commands are also registered as editor tasks in `.vscode/tasks.json`; the dev build shares the instance identity with the released app, so quit the running app first.

## Project Structure

```
FreeControl/
├─ src/                    Frontend (Svelte + Vite + TypeScript)
│  ├─ components/          UI components (devices, parameter pages, dialogs, settings and logs)
│  ├─ lib/                 Frontend logic (parameter model, command building, validation, config, UI strings)
│  └─ assets/fonts/        Fonts bundled with the frontend
├─ src-tauri/              Backend (Rust + Tauri 2)
│  ├─ src/                 Command layer and platform code (device, scrcpy, config, download, session, logging, external control)
│  ├─ capabilities/        Window capability manifest
│  └─ tauri.conf.json      App and bundling config — the single source of the version number
├─ assets/
│  ├─ icons/               Brand asset package (single source, with the icon build pipeline and its docs)
│  └─ screenshots/         UI screenshots (dark and light sets, six each in zh and en)
├─ scripts/                Build-time scripts (icon sync, string and version checks, release notes)
├─ doc/                    Reference material (scrcpy docs, promo copy, first-generation archive)
├─ tests/                  Test fixtures
├─ ui-design/              UI baseline prototype (read-only reference; the screenshots above come from it)
├─ .vscode/                Editor task entries (they only reference the script names in package.json)
├─ .github/workflows/      CI and release packaging
├─ openspec/               Specs and change artifacts
└─ Update.md               Changelog (Update.en.md holds the English one)
```

## FAQ

<details>
<summary><b>A device will not connect</b></summary>

**USB** — make sure the device has "Developer options" and "USB debugging" enabled, the cable is intact, the driver is fine on Windows (no yellow warning in Device Manager), and `adb devices` lists it. If "Developer options" is missing, tap "Build number" seven times in "Settings" - "About phone".

**Wireless** — in "Add device", choose "Network scan" or "Pairing code"; you can also choose "Manual (IP:Port)" to enter the connection address directly. On Android 11 and above, tap "Pair device with pairing code" in the device's "Wireless debugging"; the app finds the device and fills in the pairing address (pick one if several are found), so you only enter the 6-digit code. If nothing is found, enter the pairing address manually. The app then resolves the connection port and connects. You can set an optional alias for the device or for each scan result while adding, so there is no need to rename it on the device card. The port changes when the device restarts or wireless debugging is toggled: if the stored port fails, Connect automatically re-resolves it and retries once; if that still fails, or you already know the port, click the pencil next to the connection ID to enter it manually. Devices still using `adb tcpip 5555` are found by the scan, or you can enter `IP:port` yourself. The device and the computer must be on the same network.

</details>

<details>
<summary><b>It says scrcpy or adb is missing</b></summary>

Fetch them on the "Runtime" page. Neither ships with the app; both are downloaded into the application data directory on demand, or you can point that page at an existing custom directory.

</details>

<details>
<summary><b>How do I update to a new version</b></summary>

Open "About" and click "Check for updates", or turn on "Check for updates automatically" on the "Settings" page — the app downloads and verifies the new version, then restarts to finish. On Linux the package build is handed to the system installer once downloaded. On macOS the dmg is downloaded and verified, then opened by Finder so you can drag the app into Applications over the old version; the app does not quit on its own.

</details>

<details>
<summary><b>How are version numbers assigned?</b></summary>

Version numbers look like `v<major>.<minor>.<patch>`. A higher minor number means the release brings new capabilities (for example, the font selection on the Settings page); a higher patch number means fixes and polish only; the major number moves only for incompatible changes. Every release is recorded in the changelog.

</details>

<details>
<summary><b>The download fails or hangs on one channel</b></summary>

A failed direct connection falls back to the next channel; you can also switch channels in place from the progress area. Channels that cannot be reached are skipped for the rest of the run instead of retried.

</details>

<details>
<summary><b>The window is blank after launch on Windows</b></summary>

Make sure the WebView2 runtime is installed (usually included with Windows 10 / 11).

</details>

<details>
<summary><b>The window stops updating after launch on Linux</b></summary>

On setups such as virtual machines, software rendering or remote sessions, the window may draw its first frame and then stop updating (clicks still take effect). The app detects this at launch and avoids that rendering path on its own, so most such setups need nothing from you; if you still hit it, start the app with `WEBKIT_DISABLE_DMABUF_RENDERER=1 FreeControl` — the detection is heuristic, so some setups fall through.

</details>

<details>
<summary><b>Where does the data live</b></summary>

All of it is under the application data root (`%APPDATA%/FreeControl2` on Windows, a directory of the same name under the XDG data root on Linux, `~/Library/Application Support/FreeControl2` on macOS):

| Path | Purpose |
|---|---|
| `config.json` | The single configuration file (with a `schemaVersion`): device list, global parameters, device parameters, log retention |
| `logs/yyyy-MM-dd.log` | Persisted session output and key actions of the app itself |
| `scrcpy-{OS}-v{version}/` | The scrcpy and adb runtime downloaded on demand (when no custom directory is set) |

Everything you can change in the UI lands in `config.json`.

</details>

<details>
<summary><b>How do I reset to the factory defaults</b></summary>

Delete `config.json` and start the app again: the device list, the parameters and the retention policy all go back to their factory values.

</details>

<details>
<summary><b>Where are the logs</b></summary>

The "Settings" page has a one-click shortcut to the log directory; the files live under `logs/` in the application data root and are named by date.

</details>

<details>
<summary><b>adb is still running after I quit the app</b></summary>

That is intentional: quitting does not stop the adb server, so wireless connections survive the exit and are reused on the next launch.

</details>

<details>
<summary><b>Does the app keep running after I close the window</b></summary>

By default, no: closing the main window quits the app and ends running mirroring sessions. In Settings → Tray, set When closing to Minimize to tray and closing the window only hides the app in the notification area while mirroring continues. To quit for good, right-click the tray icon and choose Quit. The tray and this setting appear on Windows only.

</details>

<details>
<summary><b>Can I run two versions at the same time</b></summary>

Only one instance runs per user account: launching the app again while it is already running just brings the existing window back to the front. Portable copies and the renamed build from an update share the same instance; to compare two versions side by side, use another user account or another machine.

</details>

## License

[MIT](LICENSE)

## Acknowledgements

- [scrcpy](https://github.com/Genymobile/scrcpy) — mirroring and device control are entirely its doing; this project is a shell around it.
- [Tauri](https://tauri.app/), [Svelte](https://svelte.dev/), [Vite](https://vite.dev/), [lucide](https://lucide.dev/) — the app shell and UI.
- [FreeControl Legacy](https://github.com/pdone/FreeControlBackup), its predecessor — this project is a rework built on the interaction lessons from it.
- [rayburst](https://github.com/AnInsomniacy/rayburst) — parts of this project's feature design reference it.
- [escrcpy](https://github.com/viarotel-org/escrcpy) — parts of this project's feature design reference it.
- [MangoDisk](https://github.com/harry0703/mangodisk) — its disk-cleanup capability supports local debugging and builds of this project.
