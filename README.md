<div align="center">

<img src="assets/logo.png" alt="RustyAppGroups logo" width="96" height="96" />

<h1>RustyAppGroups</h1>

<p>
  <strong>Taskbar app groups for Windows 11, rewritten in native Rust.</strong><br />
  Pin a group, click it, get a Windows 11 style popup: 12 MB idle instead of 165 MB, in a single ~3.6 MB portable <code>.exe</code>.
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyAppGroups/releases/latest"><img src="https://img.shields.io/badge/release-v0.1.7-4CC2FF?style=flat-square" alt="Release v0.1.7" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2011-0067C0?style=flat-square" alt="Windows 11" />
  <img src="https://img.shields.io/badge/size-~3.6%20MB-2ea043?style=flat-square" alt="Size ~3.6 MB" />
  <img src="https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square" alt="Built with Rust" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8b949e?style=flat-square" alt="MIT License" /></a>
  <a href="https://rustyard.store/apps/rustyappgroups/"><img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard"></a>
</p>

<p>
  <strong>English</strong> &middot; <a href="README.tr.md">Türkçe</a>
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyAppGroups/releases/latest">
    <img src="https://img.shields.io/badge/Download-RustyAppGroups.exe%20(v0.1.7)-0067C0?style=for-the-badge" alt="Download RustyAppGroups.exe (v0.1.7)" />
  </a>
</p>

</div>

<p align="center">
  A native Rust rewrite of <a href="https://github.com/iandiv/AppGroup">AppGroup</a> by IanDiv. See <a href="NOTICE.md">NOTICE</a>.
</p>

---

## Star History

<p align="center">
  <a href="https://star-history.com/#SalihEfeTosunBayraktar/RustyAppGroups&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=SalihEfeTosunBayraktar/RustyAppGroups&type=Date&theme=dark" />
      <img src="https://api.star-history.com/svg?repos=SalihEfeTosunBayraktar/RustyAppGroups&type=Date" alt="Star history chart" width="600" />
    </picture>
  </a>
</p>

---

## Screenshots

<table align="center">
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/popup-open.gif" alt="The popup sliding up from the taskbar button" width="380" /><br />
      <sub>The popup opening from its taskbar button (illustration)</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/search.gif" alt="Typing turns the group name into a search field" width="380" /><br />
      <sub>Type to search: the name becomes the search field (illustration)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/file-drop.gif" alt="A file dragged onto a group, apps that can open it light up" width="380" /><br />
      <sub>Drop files on an app: the ones that can open them light up (illustration)</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/main-dark.png" alt="Main window (Dark)" width="380" /><br />
      <sub><strong>Main window (Dark)</strong> &mdash; Item icons per group, drag a group icon to the taskbar</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/editor-dark.png" alt="Group editor (Dark)" width="380" /><br />
      <sub><strong>Group editor (Dark)</strong> &mdash; Name, icon style, items, drag and drop from Explorer or Start</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/sections-shelves.png" alt="Sections: shelves" width="380" /><br />
      <sub><strong>Sections: shelves</strong> &mdash; Named sections stacked as rows</sub>
    </td>
  </tr>
</table>

<details>
<summary><strong>More screenshots</strong></summary>
<br />

<table align="center">
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/popup-light.png" alt="Popup (Light)" width="380" /><br />
      <sub><strong>Popup (Light)</strong> &mdash; Windows 11 style flyout, light</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/popup-dark.png" alt="Popup (Dark)" width="380" /><br />
      <sub><strong>Popup (Dark)</strong> &mdash; Same popup in dark mode, optional accent background</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/main-light.png" alt="Main window (Light)" width="380" /><br />
      <sub><strong>Main window (Light)</strong> &mdash; Search, reorder, duplicate, delete groups</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/settings-light.png" alt="Settings (Light)" width="380" /><br />
      <sub><strong>Settings (Light)</strong> &mdash; Theme, animations, tray, language (EN / TR)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/sections-columns.png" alt="Sections: columns" width="380" /><br />
      <sub><strong>Sections: columns</strong> &mdash; Named sections side by side</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/running-apps.png" alt="Running apps marked with a line" width="380" /><br />
      <sub><strong>Running apps</strong> &mdash; A line marks an app with an open window (illustration)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/shortcut-key.png" alt="Shortcut key field in the group editor" width="380" /><br />
      <sub><strong>Shortcut key</strong> &mdash; A global key per group (illustration)</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/update-notice.png" alt="New version line in the main window" width="380" /><br />
      <sub><strong>New version notice</strong> &mdash; Off by default (illustration)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/menus.png" alt="The three menus in the app theme" width="380" /><br />
      <sub><strong>Menus</strong> &mdash; Drawn in the app's own light or dark theme</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="docs/gallery/bug-report.png" alt="Bug report" width="380" /><br />
      <sub><strong>Bug report</strong> &mdash; Shows what goes into the file before it is created</sub>
    </td>
  </tr>
</table>

</details>

---

## Why RustyAppGroups?

AppGroup is a great idea: group apps into one taskbar button and open them from a Windows 11 style popup. The original is a C# / WinUI 3 app and keeps a few hundred MB resident. RustyAppGroups keeps the behaviour and the data format and replaces the stack with Win32 + Direct2D + DirectWrite, so it stays small while it waits for your click.

| | AppGroup (WinUI 3) | RustyAppGroups (Native Rust) |
| :--- | :--- | :--- |
| **Working set, resident idle** | 165 MB | **12.3 MB** |
| **Working set, after 20 popup opens** | n/a | **35 MB** |
| **Private bytes, resident idle** | 128 MB | **2.5 MB** |
| **Threads, idle** | 59 | **5** |
| **Warm popup, request to first frame** | n/a | **~5 ms** (helper process ~37 ms) |
| **UI stack** | WinUI 3 + .NET | **Win32 + Direct2D + DirectWrite** |
| **Windows** | main, editor, popup kept alive | **created on demand, freed on close** |

Method and caveats: [docs/PERFORMANCE.md](docs/PERFORMANCE.md). Feature coverage against AppGroup: [docs/PARITY.md](docs/PARITY.md).

## Features

- **Taskbar groups:** every group is a shortcut you pin to the taskbar; clicking it opens the popup at the click position, on the right monitor and taskbar edge.
- **Popup:** default or card layout, header on top or bottom, labels below or right, 2 to N columns, slide and fade animations, light, dark or accent background, drag to reorder, subgroups.
- **Type to search:** just start typing in the open popup (or click the group's name); the name turns into a search field. Arrow keys select, Enter starts, Esc clears the text, then brings the name back, then closes.
- **Shortcut keys:** give a group its own global key (for example Ctrl+Alt+1) in the editor; it opens that popup while RustyAppGroups runs in the background.
- **Running apps:** an app with an open window has a small line under its icon; a click switches to that window. Middle click, Shift+click or the right-click menu opens a new one.
- **Drop files on an app:** drag files over the open popup; apps that can open them light up, the others fade, and apps Windows knows nothing about (portable tools) stay as they are and still take the drop.
- **New version notice (off by default):** switch it on in Settings and the app asks GitHub once a day for the latest release, sending nothing about you; it only shows a line with a link.
- **Sections:** split a group into named, colored shelves or columns.
- **Group editor:** regular or 2x2 / 3x3 grid group icon, add apps by file picker or drag and drop from Explorer, the Start menu and `shell:AppsFolder`, or from the running apps, per-item title, arguments and icon.
- **Tray and jump list:** optional tray icon, optional per-group tray icons, jump list tasks "Edit this Group" and "Launch All", launch as administrator, open file location.
- **Backup:** export and import `.agz` archives with a preview, import from TaskbarGroups.
- **Bug report:** Settings > About > Bug report writes a `.txt` you can attach to an [issue](https://github.com/SalihEfeTosunBayraktar/RustyAppGroups/issues). It lists what is collected first and asks (you can turn the question off), leaves out your name, group and app names, paths and links, and is never sent on its own.
- **English and Turkish** interface, follows the Windows language or your choice.

## Quick Start

1. Download **`RustyAppGroups.exe`** from the [Latest Release](https://github.com/SalihEfeTosunBayraktar/RustyAppGroups/releases/latest) and run it from any folder. No installer or runtime needed.
2. Click **+** in the main window, name the group, add some apps and save.
3. Drag the group icon from the main window to the taskbar (or open `%LOCALAPPDATA%\appgroup-rs\Groups\<Name>` and pin the shortcut). Click the pinned button to open the popup.
4. Command line: `RustyAppGroups.exe "<Group>"` opens a popup, `RustyAppGroups.exe LaunchAll --groupName="<Group>"` starts every item, `--silent` starts the resident without a window (used by autostart), `--help` and `--version` print and exit.

Data lives in `%LOCALAPPDATA%\appgroup-rs` (`appgroups.json`, `settings.json`, `Groups\`, `Icons\`).

## Migrating from AppGroup

RustyAppGroups never touches AppGroup's data and can run next to it. Use **Import from AppGroup** in the main window menu to bring your groups over once (it only reads `%LOCALAPPDATA%\AppGroup`); `appgroups.json` uses the same schema, and AppGroup `.agz` backups can be imported too. Re-pin the new group shortcuts, since pins point at the exe that created them.

## Build from Source

Requires Windows 11 and Rust (MSVC toolchain):

```powershell
cargo test
cargo clippy --all-targets
cargo build --release
```

Output binary: `target\release\RustyAppGroups.exe`

## Architecture

```text
src/
  model/ config/    # appgroups.json / settings.json types, embedded TOML config and EN/TR locales
  process/ tray/    # single instance, WM_COPYDATA helper path, router, tray icons, autostart
  popup/            # Direct2D popup: layout, placement, animation, theme, menu, drag reorder
  forms/            # declarative Direct2D toolkit behind main, editor, settings and import windows
  icons/            # STA icon worker, PNG cache, grid icon composer, ICO writer
  diagnostics/      # bug report file: recent events, removal of personal data
  group_ops/ shell/ # save, delete, duplicate, taskbar sync, .lnk and jump list writers
  backup/ import/   # .agz archives, TaskbarGroups and AppGroup data import
```

## Credits

- [AppGroup](https://github.com/iandiv/AppGroup) by IanDiv (MIT). The idea, the behaviour, the popup design and the data format of RustyAppGroups come from this project. If you like it, please star the original. See [NOTICE](NOTICE.md).
- Vector UI glyphs come from [Iconify](https://iconify.design/) icon sets.

## License

Licensed under the [MIT License](LICENSE). The upstream AppGroup license notice is kept in [LICENSE.upstream](LICENSE.upstream).
