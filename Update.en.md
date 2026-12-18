# Changelog

<a href="Update.md">中文</a> | English

## v2.10.0

### New

- Device page Display settings can now also hide individual device card fields: drag handle, device identifier, connection type, device status and last connected time.
- The seven global parameter pages in the sidebar are now grouped into a collapsible Global Params section, and the expanded state of the section and the sidebar is remembered across restarts.
- Display settings now includes a show/hide switch for Command preview in the bottom command bar.
- The brand row in the sidebar now shows the current version number directly, plus a dev badge on debug builds.

### Improved

- The Shortcuts note on the Control page now links to the official scrcpy shortcuts documentation.
- Controller bars now dock to the right side of the mirror window by default.
- The factory default keyboard injection mode is now uhid, which makes the computer keyboard act as a physical keyboard on the device, so you can type Chinese and other characters through the phone's input method. A Chinese input method active on the computer still captures keystrokes, so switch it to English first.
- Display settings now lists Device card fields first, and its entry uses a distinct icon instead of sharing the Settings gear.

### Fixed

- While an update download is in progress, clicking the overlay or pressing Esc no longer closes the dialog or stops the download; canceling explicitly now confirms that the download was canceled.

## v2.9.0

### New

- Settings now has Access control: set an access password and have the main window lock automatically on restart, when sent to the tray, or after a period of inactivity. While locked, a blurred overlay covers the content and only the correct password lets you continue, and the top bar also offers Lock now.
- Main-display mirror windows can now show an optional Controller: a floating bar with Home, Back, Menu, Screenshot, volume, mute and Power keys. On Windows it follows the mirror window and hides when the window is minimized, maximized or full screen, while other platforms let you drag it anywhere and remember its position; in Settings you can dock it left, right or bottom and choose which keys appear and in what order.
- The device page now has Display settings: hide individual toolbar and device-card entries you do not use, including Connect all, Disconnect all, Sort, Display mode, APP List, Parameters, Controller and Delete, or show or hide them all at once. This only affects whether an entry appears; connections, sorting, parameters and device data stay unchanged.

### Improved

- In the dark theme, primary buttons and selected segments now use a softer fill and ink, so their text no longer feels harsh while contrast stays clear.
- Device page descriptions are shorter, and the global-versus-device parameter scope note now appears in the Parameters button tooltip.
- Dialogs now share one header, scrolling area and footer structure with consistent spacing, and dialogs of the same kind have the same width.

### Fixed

- Fixed some dialogs shifting their content up by about 1 pixel when they opened; a dialog now stays exactly where it first appears.

## v2.8.0

### New

- Every app in APP List can now have its own launch parameters, including resolution, density and video encoding; they apply only when that app is opened in a new window, are remembered per package, and stay stored after you turn them off, with a one-click reset to defaults.
- The virtual display parameters now include an IME display policy: the keyboard can follow the window where you type, appear on the default display, or stay hidden; apps launched from APP List follow the window by default.

### Improved

- The two actions in APP List are now clearly distinct: Open prefers your existing main mirror window and starts one if none is running, while Open in new window always creates a separate virtual display window, merging app, device and global parameters in that order.
- Device cards no longer carry a Log button — prompts such as a failed connection link straight to the log — and APP List feedback now appears at the bottom of the screen.
- Clicking a selected device card again deselects it.

### Fixed

- Opening another mirror window for the same device no longer touches the phone screen's power, so closing that window neither lights up nor turns off the main mirror. (#155)

## v2.7.0

### New

- Settings now has an External Control card: turn on Enable local service and adapted external apps (such as the Fuyu plugin) can discover and connect to FreeControl on this computer, read device status, and connect or disconnect devices using each device's saved parameters. The service listens only on this computer and is off by default, and the switch takes effect immediately with no pairing information to copy.
- While the service is running, the card shows the local address and an API docs link to the read-only device interface reference in your browser; the address stays the same across restarts whenever possible.

## v2.6.0

### New

- Each device card now has APP List: it reads the launchable apps from the phone, supports search and sorting by default order, name or package, and can open an app in the current mirror or in a new window; with no mirror running, Open starts one. The chosen app applies to that launch only and does not overwrite your start-app settings. (#150)
- Multiple mirror windows can now run for the same device; they take part in disconnecting, logs and window arrangement like any other session.
- Apps in APP List can be pinned to a Pinned group at the top, and sorted by Recent; pins and each sort direction are remembered across restarts.

### Improved

- The sidebar page formerly called Advanced is now More, with a circled three-dot icon; same place, same contents.
- Session output is listed per window in Settings, so multiple sessions of the same device can be viewed and stopped individually; Disconnect on the device card ends all windows for that device.
- A dialog can be moved by dragging its top bar, and double-clicking that bar toggles maximize and restore; the whole icon row is draggable, and double-clicking it no longer closes the dialog by accident.
- The connection badge on a device card now sits on the name row; the parameter entry in compact mode is an icon, with a small badge showing whether parameters are enabled, and the parameter and rename buttons now have proper tooltips.
- APP List now matches the device list width; each sort mode remembers its own direction, and opening an app keeps the dialog open so you can launch the next one.
- The six dialogs bring back their scale-open animation, with the backdrop fading in in step.
- The About and update dialog can now be moved by dragging its top bar.

## v2.5.1

### Improved

- The delete-device confirmation, first-run guide and "unverified install" confirmation now fade in and out like the other dialogs, and clicking the backdrop outside the panel closes them. Clicking the backdrop is ignored while a deletion is in progress.
- The notification-area tray icon now picks the native size matching your system scaling instead of being shrunk and looking blurry. The color variant drops its rounded backing plate and becomes a solid silhouette with the same shape and footprint as the white and black ones.

### Fixed

- The factory display for keyboard, mouse and gamepad input now matches scrcpy's own defaults; the previously shown uhid never actually took effect, and choosing it now works for the first time. Existing uhid records are normalized to the new defaults on upgrade, so your current input behavior stays the same.

## v2.5.0

### New

- Tray on Windows: set "When closing" to "Minimize to tray" in Settings → Tray, and closing the window keeps the app in the notification area with mirroring still running; reopen it or quit from the tray menu. (#146)
- The tray icon can be color, white or black to match the taskbar.

### Improved

- When a wireless device reopens wireless debugging on a new port, the automatic retry after a failed connection now skips the port that just failed and tries the newly resolved one instead of being blocked by a stale record. (#147)

### Fixed

- USB devices with no serial number are no longer given a wireless address or service name; records already filled in incorrectly are corrected on the next probe.

## v2.4.1

### Improved

- The device list can switch between "Detailed" and "Compact"; Compact keeps only the key details so more devices fit on screen, and the choice is remembered across restarts.
- The window remembers its size and position from when you last closed it and reopens that way; a maximized window is not restored as maximized.
- A wireless device's port can be edited directly next to its connection label; if the original port cannot be reached when you click Connect, the app re-resolves it from the IP and tries once more before reporting an error.
- Connection, disconnect and delete failures now appear as short labels on the device card, with the full reason shown on hover or keyboard focus, so long error text no longer makes rows taller.
- "Last connected" now shows a relative time such as "3 hours ago".

## v2.4.0

### New

- The device list can now be sorted by online status, device name or last connected time. Choosing the current mode again flips between ascending and descending, and the choice is remembered across restarts.
- Manual order: drag a device by its handle to move it, or pick it up with the keyboard and move it with the arrow keys. A completed move switches to manual order; cancelling keeps the previous order.
- Sorting by last connected time uses the most recent time a session was started for each device, and that time is saved across restarts. Devices with no record are placed last.

## v2.3.4

### Improved

- Several options written on one line in "Extra arguments" are now split on spaces and each takes effect; before, the whole line was passed as a single option, so writing two made scrcpy refuse to start. Wrap a value that contains spaces in quotes (for example a window title): values that used to be accepted without quotes now need them.
- With a device's parameters enabled, an option written in both the device parameters and the global parameters now appears only once in the command, using the device value, as the documented device-first rule says; with those parameters disabled the global value is still used.

## v2.3.3

### Improved

- Only one copy of the app runs per user account: launching it again while it is already open just brings the existing window back to the front, instead of two copies overwriting each other's settings or losing a download in progress. To compare two versions side by side, use another user account or another machine.
- When an update download is slow, the progress area offers "Switch channel"; clicking it restarts the download from the next channel straight away. A channel you skipped is not tried again during the current run.
- On Windows portable builds, the file name follows the new version after an update (for example, `FreeControl_2.3.2_windows_x64.exe` becomes `FreeControl_2.3.3_windows_x64.exe`), so shortcuts that point at the old file name need to be pointed at the new one. A fixed name or a custom name keeps its own path.

## v2.3.2

### Improved

- The three switches that mirror negative options now say what they do — "Disable two-way sync", "Disable aspect ratio lock" and "Disable cleanup on exit" — instead of phrasing it as "when off"; all three start unticked, so doing nothing keeps the previous behavior.
- If you had turned any of these off yourself, your setting carries over after the upgrade and needs no re-entry.

## v2.3.1

### Improved

- Interface scale: the Settings page can enlarge the whole interface in four steps (100% / 115% / 130% / 150%), where text, icons, spacing and controls grow together rather than only the font size. The step is saved with your configuration, and the next start paints at it from the first frame.
- Segmented options now slide: when you switch a segmented control on the Settings page or in a dialog, the highlight moves to the new choice instead of jumping.
- With "check for updates automatically" turned off, the check-frequency row stays in place and is merely unavailable, instead of disappearing.
- When the sidebar grows a scrollbar, the icons in the collapsed rail are no longer squeezed narrower.
- The "About" dialog now only fades its backdrop in; the panel itself no longer scales.
- The Linux desktop entry now carries an application category, so the installed app lands in the right menu group.

## v2.3.0

> [!IMPORTANT]
> **Starting with this release the app is called FreeControl.** The executable, the window title, "About" and the docs all use FreeControl, while the first-generation product becomes FreeControl Legacy; the repository and website addresses follow. The data folder stays where it was, `%APPDATA%\FreeControl2` — your device list, parameters, theme and downloaded runtime need no moving, and it never collides with the first generation's folder. Update checks and the website now point at the new address `https://fc.awaw.cc/`.
>
> The version therefore jumps straight to 2.3.0: this rename changes the program file, the installers and the update address, which is a breaking change, and 2.0, 2.1 and 2.2 were never released. Your interface-font and interface-language choices go back to the defaults (follow the system); every other setting is kept.
>
> The installer file names now start with `FreeControl_` as well. So "Check for updates" on 1.2.0 and earlier reports that there is no update package available, and you need to download this release manually once; after that, automatic updates work again.

### New

- Interface and code fonts: choose separate fonts for the interface and code areas on the Settings page, with missing glyphs filled in by the matching system stack.

### Improved

- Device parameters open in a dialog that can be enlarged: changing one device's parameters no longer pushes the other devices down the list. The set covers 13 items in four sections, and the dialog shows the command that device will run.
- The "Add device" dialog fades in, and clicking the backdrop closes it.
- Global parameters and device parameters are now described the same way: the parameter pages set global parameters, and "Parameters" on a device card applies to that device only and takes priority over the global ones.
- The build is about 16% smaller: the portable Windows file drops from 7.3 MB to 6.1 MB, with no features removed.

### Fixed

- The detail panel for a parameter is wider, so long descriptions no longer wrap into many lines.
- The "?" help button on a field label now lines up with the text before it, including rows with code chips.

## v1.2.0

### New

- A macOS build: one dmg for Apple silicon and one for Intel; open it and drag the app into "Applications" to use it, allowing it through on first launch as the docs describe. Both "Check for updates" in "About" and the website downloads pick the build for your architecture.
- Interface language: switch the UI between Simplified Chinese and English on the Settings page, or follow the system. Headings, buttons and hints switch right away, with no restart.
- Wireless pairing and discovery: pair once with the pairing code, then list the devices on your network that have wireless debugging on in one click; the connection port is worked out by the app.
- Adding a device is one dialog now: USB, a manual address, a network scan and a pairing code all live in the same place, and you can name the device or each scan result up front.

### Improved

- Parameter dropdowns no longer use the system popup list but a list drawn inside the page: long lists scroll and the keyboard works, and the parameter help panel sits above the list instead of being covered by it.
- Device status now comes straight from the adb service: devices going online or offline and connection changes show up right away, and the actual online state is checked once more before connecting.
- Hover feedback and panel entrance timings were evened out, and switching between dark and light cross-fades the page once — not on first apply, and not with reduced motion on.
- Installer file names now carry the platform and architecture (for example `FreeControl2_1.2.0_windows_x64.exe` and `FreeControl2_1.2.0_macos_arm64.dmg`), so the releases page shows at a glance which file is for your system.
- On older versions, "Check for updates" reports that no update package is available; download this version once by hand, after which automatic updates resume.

### Fixed

- After switching the runtime to another directory, one click on "Connect" now succeeds, with no repeated retries.

## v1.1.0

### New

- Supports scrcpy 5.0.1, with controls for its six new parameters.
- In-app updates: click "Check for updates" in "About" to see whether a new version exists, download it in place and swap the program after verification. The portable builds on Windows and Linux restart on their own to finish; package builds are handed to the system installer.
- Automatic update checks: switch it on in "Settings" and the app looks for new versions in the background. When one is found it only opens the update window, without downloading or installing anything by itself.
- A native ARM64 build for Windows: Windows now ships one portable file per architecture, so ARM machines no longer run under emulation.
- Appearance: dark, light and follow-system, with an accent color from eight presets or one you pick yourself.
- A configurable runtime folder: point the app at a folder you already have instead of the one it downloads.
- Every parameter has a "?" detail: what it does, platform and version limits, conflicts with other options, and what the less obvious values mean. The line shown permanently keeps only the unit, the empty state and the switch polarity.

### Improved

- Logs no longer have a page of their own in the sidebar: session output, log-file options and log files are now three cards on the "Settings" page. The "Log" button on a device card jumps there and scrolls the session output into view.
- Parameter hints read the same everywhere: the permanently shown line no longer ends with a period, numeric fields spell out what "0" and "leave empty" mean, and the detail popovers share one shadow and entrance animation. A "?" detail covers the other entries while it is open, and clicking its trigger pins it in place.
- A command that is too long for the preview now scrolls sideways instead of being squeezed onto one line and cut off.
- The self-drawn line at the top of the window is gone, so screenshots no longer include it; the system frame on the left, right and bottom edges is unchanged.

### Fixed

- On Linux the three window buttons in the top-right corner could stop responding after a cold start until the window was maximized once.
- On Linux, virtual machines, software rendering and remote sessions could draw the first frame and then stop updating. The app now detects this at launch and avoids that rendering path on its own; for the setups it cannot detect, starting it with that rendering turned off still works around it.

## v1.0.1

### Improved

- Tooltips now appear next to the control they describe, with a small arrow pointing at it: no more grey system bubbles, and no more clipping by the sidebar or card edges. Tooltips that only repeated text already on screen, or merely said that something could be clicked, were removed.
- In the "About" dialog, "Support" became "License" (it opens the full license) and "Website" now points at the new site, moved to the first position.

### Fixed

- Opening the links in "About", or the folder that holds the logs and the runtime, no longer hangs for a moment, and the window no longer goes briefly unresponsive.
- The line at the top of the window is now drawn only when the system does not draw one. Windows 11 already draws its own, so the two used to stack into a line thicker than the other three edges; it now matches them. Windows 10 looks the same as before.

## v1.0.0

### New

- The first release: an Android mirroring tool that turns the common scrcpy parameters into UI controls. It is one portable file that relies on the WebView2 runtime that ships with Windows; scrcpy itself is not bundled and the runtime is fetched on demand.
- Device management: give each device an alias and keep its connection ID (USB or wireless); add, rename and delete, with connected / online / offline shown live.
- Connection control: connect and disconnect a single device, or all of them at once; several devices can mirror at the same time.
- A wireless device that drops off can be recovered in place: after being disconnected outside the app, click "Connect" on its card to connect and mirror again; when that fails, the reason is shown (port closed, address changed, timed out). An offline USB device cannot be connected.
- Parameter panels: the common options of six groups — source, video, audio, control, recording and window — are all controls, and the display source can be the main screen, a virtual display or a camera; the "Advanced" page has a box for parameters that do not have a control yet.
- Defaults are not pre-set for you: picture-related options start unset and are left to scrcpy, and audio forwarding is off by default.
- Per-device parameter overrides: give a single device its own parameter set, switch it on or off as a whole without touching the defaults; an enabled override is marked on the device card.
- Runtime: scrcpy and adb are fetched on demand; see where they are installed, open that folder, check for updates, and choose between "Download the best-fit version" and "Download the latest version".
- Download channels: several built-in channels that fall back in order when the direct one fails, showing which one is in use; switch channel or cancel while downloading, and nothing is written until it matches the official checksums.
- Top bar status: shows "n devices · x online · y connected"; click it to return to the devices page, click the indicator on the right to go to the runtime page.
- A log page: read each session's output one by one (finished sessions are kept too) and clear it at any time.
- Log retention: session output and key actions are written to log files, kept for 7 days / 30 days / forever (7 days by default), with a button to open the log folder. Clearing the session output only clears what is on screen; the files on disk are untouched.
- Command preview: the full command about to run is shown live at the bottom of the devices page and of every parameter page, and can be copied in one click.
- The sidebar collapses to an icon rail to free up width.
- The title bar is drawn by the app itself: the three window buttons sit at the right end of the top bar, empty space drags the window and a double click toggles maximize. Snap Layouts on Windows 11 is therefore unavailable.
- After the last device is disconnected the main window comes back to the front, even if you had switched to another program.
- Quitting the app does not stop the adb server: wireless connections survive the exit and are reused on the next start.
- The "About" dialog shows the current version and the scrcpy version it targets (each with a copy button), the tech stack, and links to the website, GitHub, the changelog and support.
