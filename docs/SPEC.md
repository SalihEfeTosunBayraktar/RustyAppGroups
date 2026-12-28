# RustyAppGroups specification

Native Rust rewrite of AppGroup (iandiv/AppGroup, MIT, C# WinUI 3). Reference source, read-only:
`C:\MyProjects\AI-Assisted\AppGroup\AppGroup\`. File and line references below point there.

## Goal and baseline

- Same user-facing behaviour as AppGroup (taskbar-pinnable app groups opening a Windows 11 style popup), much lower resource use.
- Baseline measured 2026-12-21 on the installed AppGroup (`C:\Program Files\App Group\AppGroup.exe`, resident, idle):
  working set 165 MB, private bytes 128 MB, 59 threads.
- Reference for the same stack: twinkle-rs (Win32 + Direct2D) idles at 49 MB working set.
- Target: resident idle working set <= 50 MB; warm popup open (click to first frame) <= 100 ms.

## Stack and code rules

- Rust 2021, `windows` crate (same version and style as `C:\MyProjects\AI-Assisted\twinkle-rs`), Win32 + Direct2D + DirectWrite + WIC + DWM. No WebView, no Electron, no egui/wgpu.
- Reuse patterns from twinkle-rs where they fit (window class, tray, D2D helpers, DirectWrite helpers, SVG path icons, theme resolver, settings window, app picker). Copy and adapt; do not add a crate dependency on twinkle-rs.
- Clean Code / SRP: <= 220 lines per file, <= 40 lines per function, unit tests next to logic (`*_tests.rs`).
- The C runtime is linked statically (`.cargo/config.toml`): the exe starts on a PC without the Visual C++ runtime (Q41). A `RUSTFLAGS` variable would override it.
- No hard-coded user-visible strings, colors, sizes or timings: `config/app.toml`, `config/theme.toml`, `config/locales/{en,tr}.toml`, embedded at build time.
- UI icons are vector paths (SVG data from iconify, as in twinkle-rs `svg_path.rs`), no emoji, no icon fonts.
- Tests and probes never show visible windows or consoles (`CREATE_NO_WINDOW`, hidden/off-screen render targets). Never send keyboard input to a window that is not verified foreground.

## Decisions (differences from AppGroup)

| Topic | AppGroup | RustyAppGroups |
| --- | --- | --- |
| Data dir | `<exe>\config` or `%LOCALAPPDATA%\AppGroup` | `%LOCALAPPDATA%\appgroup-rs` always. AppGroup data is imported once, read-only (Q6). The two apps can coexist. |
| JSON schema | `appgroups.json` keyed by id string | Same schema and field names, so files stay compatible; unknown fields preserved on round-trip. |
| Single instance | title `FindWindowEx`, no mutex | Named mutex + hidden message window found by class name; `WM_COPYDATA` payloads keep AppGroup's format. |
| Resident windows | popup (parked at 2x work area), editor, main all pre-created | Only the message window and tray. Popup created at final size per open (or one reusable popup sized per open); main/editor/settings created on demand and destroyed on close. |
| Launching | `cmd.exe /c start` | `ShellExecuteExW` (`open`, `runas`); `shell:AppsFolder\<AUMID>` via shell execute. |
| Strings | English only | EN + TR locale files. |
| Update check / support nag | GitHub API of iandiv, ko-fi dialog | Nag not ported. An opt-in notice about our own releases is below (Q44). |
| Known bugs | hard-coded LocalAppData paths, import drops newer fields, DragTemp path mismatch, double cold start race | Not reproduced. |

## Feature inventory (parity list)

### Process model (`Program.cs`, `App.xaml.cs`, `NativeMethods.cs:480-812`)

- One binary. Pinned group shortcut runs `RustyAppGroups.exe "<GroupName>"`. The helper records `GetCursorPos` first, finds the resident process, sends `Name|x,y` via `WM_COPYDATA` (`dwData=100`, UTF-16) and exits before any heavy init. Cold: becomes resident.
- Args: none (show main), `"<GroupName>"`, `EditGroupWindow --id=N`, `LaunchAll --groupName="X"` / `--groupId=N`, `--silent` (autostart).
- Autostart: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\RustyAppGroups` = `"<exe>" --silent`, default on, reconciled on settings load.
- Main tray icon (Show, Exit; double-click shows main; re-add on `TaskbarCreated`). Optional per-group tray icons (`showOnTray`, uID 0x1000+id, left click opens popup, menu: Edit this Group, Launch All).
- Jump list on the pinned shortcut: Edit this Group, Launch All (`ICustomDestinationList`).

### Data (`JsonConfigHelper.cs`, `SettingsHelper.cs`, `AppPaths.cs`, `IconCache.cs`)

- `appgroups.json`: object keyed by id string; group fields `groupName, groupHeader, groupCol, groupIcon, showLabels(false), labelSize(12; 8,9,10,11,12,14), labelPosition(Bottom|Right), headerPosition(Top|Bottom), layout(Default|Card), path{ "<abs path>": {tooltip,args,icon} }, showOnTray, sortMode(Manual|Alphabetical)`. `path` key order = manual order. Ids are renumbered 1..N on reorder; never treat ids as stable.
- Sections (RustyAppGroups only, ignored by AppGroup): optional group keys `sections: [{id, name}]` and `sectionStyle: "Columns"` (absent = shelves), item key `section: <id>`; kept in the unknown-field maps so files without them round-trip unchanged. Items without a (known) section form an unnamed first band; empty sections are not drawn; popup drag-reorder is off for sectioned groups; grid icons ignore sections.
- `settings.json` (PascalCase): ShowSystemTrayIcon(true), RunAtStartup(true), CheckForUpdatesOnStartup(true), EnableWindowSlideAnimation(true), EnableContentSlideAnimation(true), AppTheme(System), PopupTheme(WindowsMode; Light|Dark|AppMode|WindowsMode), PopupAccentBackground(true), EnableLaunchAll(false). RustyAppGroups additions (default from `config/app.toml`): NotifyNewVersion(false, Q44), EnableItemHoverPreview(true, Q21 window thumbnails on item hover), EnableTaskbarPeek(true, Q27 hovering a pinned group button peeks its popup without a click).
- Layout under data dir: `Groups\<Name>\<Name>.lnk` (target exe, args `"<Name>"`, description `<Name> - AppGroup Shortcut`, icon = group ico, workdir exe dir), `Groups\<Name>\<Name>\<Name>_regular|grid|grid3.ico` + original image (hidden folder), `Icons\*.png` cache, `icon_cache.json` (`path|ticks|size` -> png), `StartAppShortcuts\*.lnk` (pruned at start).
- Subgroup = item `.lnk` whose description ends with `- AppGroup Shortcut`.

### Popup (`PopupWindow.xaml.cs`)

- Borderless topmost tool window, acrylic backdrop, not in Alt-Tab. Cells: button 40 (56 with bottom label; right label 180x40), icon 24, margin 4; width `groupCol` cells (min 2 with header unless right labels; min 188 for right labels); rows `ceil(n/col)`; header +40, padding +30/+20, card+header +15; DPI of click monitor; height capped at work area - 30.
- Layout Default/Card (card needs header), header Top/Bottom with group name and edit button; card colors in `PopupWindow.xaml.cs:1291-1306`.
- Positioning (`NativeMethods.cs:906-1090`): anchor = helper click point; monitor under click; taskbar edge from work vs monitor rect, `SHAppBarMessage` for auto-hide; spacing 6*dpi (10*dpi top; auto-hide 52/11); centred on click along the taskbar; clamped to work area. Sub-popup offset 10 px from click away from taskbar.
- Animations: window slide 110 ms expo-out only when opened from taskbar (AppGroup: 200 ms; shortened in Q12), stepped at refresh rate with `DwmFlush`; slide-out 100 ms circ-in (AppGroup 150); content fade 90 ms (150) + 40 px translate 140 ms (350) circ-out. Never change z-order of a visible topmost popup (AppGroup Q2 notification-area flicker).
- Theme: PopupTheme resolution via Personalize registry; accent background when WindowsMode + PopupAccentBackground + ColorPrevalence=1 (dark, tint accent dark2 at 0.8). Follow live theme changes.
- Dismiss on deactivate (with sub-popup chain: focus polling, 400 ms grace); re-request of same popup within 400 ms ignored; switching groups waits for close.
- Item click: close chain then launch; subgroup opens sub-popup. Alphabetical sort by title. Title = tooltip, else exe FileDescription, else file stem. Drag-reorder in popup writes JSON (and regenerates grid icon).
- Context menu: Open, Run as Administrator, Open File Location, separator, Edit this Group, Launch All (if enabled).
- Keyboard (Q42, not in AppGroup): typing filters by title (case-insensitive, `i ı İ I` all match), matches pack into the first cells while the window keeps its size. The first letter, or a click on the group name (which did nothing before), morphs the name in the same row into a field with magnifier and caret; the gear stays. Without a name row the popup grows by a band on the side away from the taskbar (upwards, items stay put; downwards at the top edge or without room, items slide down) and the field slides in. An empty field turns back after `idle_ms` (4 s); Esc clears the text, then turns back, then closes. Both slide animation settings off, or Windows animations off, switch at once; the caret uses the system blink rate and no timer runs while closed. Arrows select, Enter acts like a click, Backspace edits. Nothing is drawn until then; popup drag-reorder is off while filtered. A peek has no focus until clicked.
- Shortcut keys (Q43, not in AppGroup): `shortcut` text per group in `appgroups.json` (e.g. `Ctrl+Alt+1`, none by default; Ctrl, Alt or Win required, one group per combination). Recorded in the editor (the resident releases its keys meanwhile), registered by the resident with `RegisterHotKey`, re-registered when the file changes (directory change notification, started with the first key), released on exit; isolated test instances register none. A popup opened by a key is centred on the work area of the monitor under the cursor. Carried by .agz; on import a clashing key is dropped, a duplicated group gets none.
- New version notice (Q44, not in AppGroup): setting `NotifyNewVersion`, default false; AppGroup's `CheckForUpdatesOnStartup` is kept untouched and never used. When on, the resident asks `api.github.com` for the latest release (WinHTTP, background thread, short timeouts, User-Agent = app name) at most once per 24 h, remembered in `update.json`; failures are silent. A newer number shows one line with a button to the release page in the main window and a link in Settings. Nothing is downloaded.
- Running apps (Q45, not in AppGroup): after the popup is shown, a background thread matches items to open windows (the hover preview's exe/AUMID matching); matched items get a small line under the icon. Click, Enter and the menu's Open switch to the most recently used window (restored if minimised); middle click, Shift+click, Shift+Enter or "Open a new one" start as before. Never matched: subgroups, items or shortcuts with arguments of their own, a plain item whose exe another item starts with arguments, host programs (`popup_view.running.host_exes`), and browser web-app windows for the browser itself. Nothing is polled while closed; Launch All is unchanged.
- File drop (Q46, not in AppGroup): the popup is an OLE drop target for files and folders (the reorder drag is plain mouse input, separate). Per item and file type: can (accent outline and fill), cannot (faded, drop refused), unknown (normal, drop allowed). "Can": Windows offers the program for the extension (`SHAssocEnumHandlers`) or it declares it (`Applications\<exe>\SupportedTypes`, `RegisteredApplications` file associations, a package's manifest). "Cannot": it declares types and this is not among them, or it is a sub-group, document, link or one of `popup_view.drop.refused_exes` (shells and script hosts). Several files: all of them. Folders: programs on folders' context menus and Explorer (folders only) can, others are unknown. Looked up off the UI thread, cached `cache_minutes`. A program gets the paths quoted after its own arguments (`CommandLineToArgvW` rules, no shell; refused above `max_parameter_units`); a packaged app is activated with `ActivateForFile`. The offered effect is copy or link, never move. The popup stays while files are over it and closes when a drag that left ends; when focus leaves with a mouse button down, it waits for the release, so files can be picked up after the popup is open (global shortcut). Opening by hovering the taskbar button during a drag uses the existing hover preview and so needs that setting on; without it a permanent poll would be required, which is not added.
- Grayscale pinned-icon swap (`UseGrayscaleIcon`, `_bw.ico`) is intentionally not supported (Q31): the taskbar applies only one per-item icon update per global flush, so buttons got stuck grey. The key in an existing settings.json is preserved and ignored; a one-time startup cleanup restores pins and deletes leftover `_bw`/`_alt` icons.

### Icons (`IconHelper.cs`, `IconCache.cs`)

- PNG 256 cache. `.exe`/files: jumbo system image list; `.lnk` to `shell:AppsFolder\` via `IShellItemImageFactory`; other `.lnk`: UWP package logo, then IconLocation, then target; `.url`: `IconFile=` (http download with 5 s timeout or local); folders: jumbo. Per-file lock, 2 s timeout.
- Grid icon 256: first 4 (grid 2) or 9 (grid 3, needs >= 9 items); 2 items use a 2x2 grid filled row-major (left to right on top row, intentional divergence from AppGroup on user request, Q23); else `ceil(sqrt)` grid, icon `cell-10`, 5 px padding.
- ICO writer: PNG frames 256/128/64/32/16, 32bpp.
- Popup draws 256 px PNGs scaled at draw time (DPI correct).

### Main window, editor, settings (`MainWindow`, `EditGroupWindow`, `SettingsDialog`)

- Main: search (debounced substring), reload, add, menu (Import .agz, Import TaskbarGroups, Export, Force Taskbar Update, Settings); rows with icon, name, up to 7 item icons + "+N", edit, menu (Open File Location, Duplicate, Delete with confirm); drag-reorder; group icon draggable out (CF_HDROP of the group `.lnk`, Link effect) to taskbar/desktop/editor (subgroup); file watcher refresh; empty state. Upstream author links are not ported.
- Editor: name, icon chooser (Regular file / Grid 2|3), rename warning, item list with count, add via file picker (.exe .url .lnk), drop from Explorer / Start menu / `shell:AppsFolder` (`IDropTarget`, CF_HDROP + CFSTR_SHELLIDLIST, resolve AUMID or link target, create `StartAppShortcuts` lnk), per-item edit (title, args, icon, reset), remove, drag reorder; customize: sort, columns, layout, header + position, labels + size + position, show on tray. Save validates name/icon/unique/columns, writes ico, lnk, updates pinned taskbar lnk (`TaskbarManager.cs`), JSON, tray sync.
- Settings: run at startup, tray icon, window/content animation, app theme, popup theme, accent background, launch all, language (new: EN/TR).

### Backup and import (`BackupHelper.cs`, `TbgImporter.cs`)

- `.agz` = zip of `appgroups.json` + `Groups/**`. Import with preview, overwrite-by-name, drop missing paths after asking, rewrite icon paths and lnk targets, keep all fields.
- TaskbarGroups import (`config\<group>\ObjectData.xml`).
- One-time import of existing AppGroup data from `%LOCALAPPDATA%\AppGroup` (read-only source).
