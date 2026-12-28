# Parity checklist

Checked 2026-12-21 against the "Feature inventory" of [SPEC](SPEC.md) by reading the code (grepping for the
behaviour, not for names) and the unit tests. Statuses: **implemented** (code and tests exist), **partial**
(works, a named part is missing), **missing**. "Live" means exercised on a real desktop; nothing was run
visibly (project rule), so every UI behaviour below is verified by unit tests and offscreen renders only.
Rows 26 and 27 were completed after that pass (rechecked 2026-12-26).

## Process model

| # | Behaviour | Status | Notes |
| --- | --- | --- | --- |
| 1 | One binary; helper records cursor, forwards `Name\|x,y` via `WM_COPYDATA` (dwData 100, UTF-16), exits before heavy init | implemented | Helper wall time 37 ms median ([PERFORMANCE](PERFORMANCE.md)) |
| 2 | Args: none, `"<Group>"`, `EditGroupWindow --id=N`, `LaunchAll --groupName/--groupId`, `--silent` | implemented | `process/cli.rs` with tests |
| 3 | Autostart `Run\RustyAppGroups` = `"<exe>" --silent`, default on, reconciled on load | implemented | Reconciled at start and after settings changes |
| 4 | Main tray icon: Show, Exit, click/double-click shows main, re-add on `TaskbarCreated` | implemented | Single left-click opens main directly (Q24) |
| 5 | Per-group tray icons (`showOnTray`, uID 0x1000+id, click opens popup, menu Edit / Launch All) | implemented | Plan logic unit tested; not seen live |
| 6 | Jump list on the pinned shortcut: Edit this Group, Launch All | implemented | Store content verified; not on a real pinned button |

## Data

| # | Behaviour | Status | Notes |
| --- | --- | --- | --- |
| 7 | `appgroups.json` schema, `path` key order, unknown fields kept, ids renumbered | implemented | Real-fixture round trip test |
| 8 | `settings.json` PascalCase fields and defaults | implemented | `CheckForUpdatesOnStartup` is stored and unused; the optional notice has its own key (Q44) |
| 9 | Data layout: `Groups\<Name>\...` lnk and ico set, hidden icon folder, `Icons\`, `StartAppShortcuts\` pruned at start | implemented | Prune added in Q7 (`group_ops/prune.rs`, test) |
| 10 | `icon_cache.json` (`path\|ticks\|size` to png) | implemented | |
| 11 | Subgroup = item `.lnk` whose description ends with `- AppGroup Shortcut` | implemented | |

## Popup

| # | Behaviour | Status | Notes |
| --- | --- | --- | --- |
| 12 | Borderless topmost tool window, acrylic, not in Alt-Tab | implemented | Acrylic not seen live |
| 13 | Cell metrics, header/card extras, DPI of click monitor, height cap | implemented | `popup/metrics.rs` tests, 14 renders |
| 14 | Layout Default/Card, header Top/Bottom, edit button, card colours | implemented | |
| 15 | Positioning: monitor under click, taskbar edge, auto-hide via `SHAppBarMessage`, spacing, clamp, sub-popup offset | implemented | Tests for every edge and auto-hide; live unseen |
| 16 | Slide in/out, content fade + translate, never re-z-order a visible topmost popup | implemented | Frames stepped with `DwmFlush`; live unseen |
| 17 | Theme resolution, accent background, live follow of theme changes | implemented | `WM_SETTINGCHANGE` handler |
| 18 | Dismiss on deactivate with sub-popup chain, 400 ms grace, re-request guard, switch waits for close | implemented | Guard logic tested |
| 19 | Item click closes chain then launches; subgroup opens sub-popup; alphabetical sort; title from tooltip / FileDescription / stem | implemented | |
| 20 | Drag-reorder in popup writes JSON and regenerates grid icon | implemented | Logic tested; drag unseen |
| 21 | Context menu: Open, Run as Administrator, Open File Location, Edit this Group, Launch All (if enabled) | implemented | |
| 22 | Grayscale pinned-icon swap while open | not supported (intentional) | Removed in Q31: the Windows 11 taskbar applies only one per-item icon update per global flush, so a stuck-grey button could not be avoided |
| 23 | Mixed-DPI monitors: popup follows `WM_DPICHANGED` | partial | Popup does not handle it (forms do); only matters when a slide origin lies on a monitor of another DPI. Not queued: not in the SPEC list |

## Icons

| # | Behaviour | Status | Notes |
| --- | --- | --- | --- |
| 24 | 256 px PNG cache; exe/file/folder via jumbo list; AppsFolder lnk via `IShellItemImageFactory` | implemented | Real system files in tests |
| 25 | Other `.lnk`: UWP package logo, then IconLocation, then target | partial | IconLocation and target work; the UWP manifest logo lookup is replaced by `IShellItemImageFactory` |
| 26 | `.url` icons: `IconFile=` http download (5 s) or local file | implemented | `icons/remote.rs` with local listener tests |
| 27 | Per-file lock with 2 s timeout | implemented | A hung shell call is abandoned and the icon worker replaced (`icons/worker.rs`, test) |
| 28 | Grid icon: grid 2 / grid 3 (>= 9 items), 2 items row-major on top row, `cell-10`, 5 px padding | implemented | Intentional divergence from AppGroup's diagonal 2-item placement on user request (Q23) |
| 29 | ICO writer, PNG frames 256/128/64/32/16, 32 bpp | implemented | Loaded back with `LoadImageW` |
| 30 | Popup draws 256 px PNGs scaled at draw time | implemented | |

## Main window, editor, settings

| # | Behaviour | Status | Notes |
| --- | --- | --- | --- |
| 31 | Main: debounced search, reload, add, menu (Import .agz / TaskbarGroups, Export, Force Taskbar Update, Settings) | implemented | |
| 32 | Main rows: icon, name, up to 7 item icons + "+N", edit, menu (Open File Location, Duplicate, Delete with confirm), empty state | implemented | |
| 33 | Drag-reorder rows; drag the group icon out as `CF_HDROP` of the lnk | implemented | Logic tested; real taskbar drop unseen |
| 34 | Refresh when `appgroups.json` changes on disk | implemented | mtime poll timer, not a directory watch |
| 35 | Editor: name, icon chooser, rename warning, item list, add via picker (.exe .url .lnk), per-item edit/reset, remove, drag reorder | implemented | |
| 36 | Editor customize: sort, columns, layout, header + position, labels + size + position, show on tray | implemented | Columns is a text box, not a stepper (cosmetic) |
| 37 | Drops from Explorer / Start menu / `shell:AppsFolder` (CF_HDROP + SHELLIDLIST, AUMID, `StartAppShortcuts` lnk) | implemented | Resolution tested; real drag unseen |
| 38 | Save validates name/icon/unique/columns, writes ico, lnk, pinned lnk, JSON, tray | implemented | |
| 39 | Settings: startup, tray, animations, app theme, popup theme, accent, launch all, language | implemented | |
| 40 | Open windows recolour when the app theme changes | implemented | Fixed in Q7 (`WM_FORMS_THEME`) |

## Backup and import

| # | Behaviour | Status | Notes |
| --- | --- | --- | --- |
| 41 | `.agz` export and import with preview, overwrite-by-name, ask before dropping missing paths, path rewrite | implemented | Round trip keeps every field |
| 42 | TaskbarGroups import (`ObjectData.xml`) | implemented | Fixture based, no real export tried |
| 43 | One-time import of existing AppGroup data, read-only source | implemented | Tested on a copy of the real data; first-run offer unseen |

## Not ported by decision

ko-fi support nag and the upstream author links (SPEC "Decisions").

## Summary

43 behaviours: 40 implemented, 2 partial, 1 not supported by choice (row 22), 0 missing. The partial rows are 23 and 25.

## Beyond AppGroup

| Behaviour | Status | Notes |
| --- | --- | --- |
| Type to search, arrows and Enter in the popup (Q42) | implemented | Hidden-window message tests and offscreen renders; live focus on a real taskbar click unseen |
| Global shortcut key per group (Q43) | implemented | Model, registration, editor and import tests; a real key press from another app unseen |
| New version notice, off by default (Q44) | implemented | Decision, daily limit, version and screen tests; one real request answered v0.1.4 |
| Running apps marked, a click switches to their window (Q45) | implemented | Matching and click tests without real windows, offscreen renders; switching on a real desktop unseen |
| Files dragged onto an app (Q46), apps that cannot open them fade | implemented | Decision, quoting, highlight and hold tests, offscreen renders; no real drag performed |
