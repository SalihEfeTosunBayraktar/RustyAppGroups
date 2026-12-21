# Performance

Measured 2026-12-21 on the development machine (Windows 11), release build (2.5 MB exe), with
[`scripts/measure.ps1`](../scripts/measure.ps1). The resident runs against a temporary `LOCALAPPDATA`, tray and
autostart off, popups are invisible probe popups (`APPGROUP_RS_POPUP_PROBE`) and form windows are created hidden
(`APPGROUP_RS_FORMS_HIDDEN`): nothing was shown and no input was sent. Two runs; numbers vary by about 0.1 to 0.5 MB.

Baseline: the installed AppGroup (C# / WinUI 3), resident idle, measured earlier the same day.

## Resident process

| Stage | Working set | Private bytes | Threads |
| --- | --- | --- | --- |
| AppGroup, resident idle (baseline) | 165 MB | 128 MB | 59 |
| RustyAppGroups, resident idle | 12.3 MB | 2.5 MB | 5 |
| RustyAppGroups, after 20 popup opens | 35.0 to 35.1 MB | 13.1 to 13.4 MB | 16 |
| RustyAppGroups, main + editor windows open (hidden) | 36.4 to 36.5 MB | 14.0 MB | 16 |
| RustyAppGroups, after closing them (working set trimmed on close) | 0.3 MB | 13.3 to 14.0 MB | 16 |

Target was <= 50 MB working set when resident: met at every stage: 13x less working set than AppGroup at idle and
4.7x less after 20 popups. The settings window cannot be opened without UI input, so it is not part of the
resident run; it is covered by the in-process probe below.

## Latency

| Measure | Result | Target |
| --- | --- | --- |
| Helper process (pinned shortcut click to exit), wall time incl. process spawn, 20 runs | median 36.4 to 37.1 ms, min 33.9, max 76 to 81 ms | n/a |
| Popup open in the resident, request received to first frame shown, first (cold) | 35 to 37 ms | n/a |
| Popup open in the resident, warm | median 4.9 to 5.1 ms, max 5.9 ms | <= 100 ms |

Warm click-to-first-frame is the helper time plus the warm open, about 42 ms, inside the 100 ms target. The probe
popup skips the slide animation and activation, so these are the render and show costs only; the slide itself
adds the configured 200 ms of motion that does not delay the first frame. AppGroup's own latency was not measured.

## Click to visible (Q12)

Measured 2026-12-21 with [`scripts/measure-click.ps1`](../scripts/measure-click.ps1): hidden resident in a temporary
data dir, isolated mutex/window class (`APPGROUP_RS_IPC_SUFFIX`), invisible probe popup, timing marks from
`APPGROUP_RS_TRACE` (`src/trace.rs`). The slide runs for real on the invisible window (fabricated click on the
taskbar strip). Medians of 9 to 11 warm runs; the machine was busy with other builds, so single numbers move by
about 10 ms.

| Stage (ms) | Before | After | Note |
| --- | --- | --- | --- |
| Process start to `main` of the helper | 36 to 55 | 36 to 55 | OS floor: an empty Rust exe takes 33 to 37 ms here; delay-loading the heavy DLLs was tried and saved only ~2 ms, so it was not kept |
| Helper `main` to message forwarded | < 1 | < 1 | FindWindow + WM_COPYDATA |
| Resident receives message to popup built | 6 | 6 | window, DWM, items, icon cache hits |
| Built to first frame shown | 5 | 5 | render + ShowWindow |
| First frame to fully visible (fade) | 150 | 90 | content fade |
| First frame to animation end (slide, translate) | about 350 | about 140 | `pop.in_done` 364 before, 154 to 162 after |
| Click to fully visible (estimate) | about 205 | about 145 | helper ~40 + resident ~11 + fade |

Root cause: the helper and the render path were already near the floor (about 55 ms, of which about 40 ms is the OS
process start); the time was the entrance animation (150 ms linear fade from opacity 0, 350 ms translate, 200 ms
slide), copied from AppGroup. Now 90 / 140 / 110 ms in `config/app.toml` `[animation]`; slide-out 150 to 100 ms.

Cold first popup after the resident starts: 53 to 70 ms in the resident (software render target 29 ms, DirectWrite
and format setup), plus icons arriving 230 to 250 ms later when the disk cache is empty. Not changed: prewarming
would add the 20 MB of Direct2D/DirectWrite pages to the idle working set.

## Where the memory goes

The 12 MB to 35 MB working set jump comes from the first popup: it loads Direct2D, DirectWrite, WIC and the icon
worker (shared DLL pages, counted in the working set). Private bytes after 20 popups are 13 MB.

In-process probe (`cargo test --lib mem_probe -- --ignored --nocapture`, hidden windows, trimmed baseline 7.1 MB private):

| Step | Private bytes added |
| --- | --- |
| Direct2D factory | about 0 MB |
| DirectWrite factory + text layout | about 0 MB |
| WIC factory | about 0 MB |
| Shell icon extraction on the worker | about 0.1 MB |
| Hidden main window created | 0.1 MB |
| Main window first paint | 4.8 MB |
| Editor created and painted | 9.5 to 10 MB |
| Settings created and painted | 9.8 to 16 MB |
| After closing all three and trimming | 16.5 MB (9.4 MB above baseline) |

Hypothesis check for the ~14 MB private that stays after the first form windows close:

- Refuted: factory initialisation (D2D, DWrite, WIC, shell) costs about 0 MB private.
- Refuted: heap fragmentation. `HeapCompact` on the process heap changed nothing.
- Observed: memory is added per window painted (render target and text/image caches), about 3 MB stays after one
  main window (stable over 3 open/close rounds, 10.1 to 10.9 MB), about 9 MB after main + editor + settings. It
  plateaus instead of growing with repeated cycles (Q5: 20.6 to 23.6 MB over 5 cycles).
- Not identified: which component keeps it (candidates: DirectWrite glyph and font caches in the shared factory,
  DLLs loaded by window creation). It is a fixed cost, well inside the 50 MB target, so no further work was done.

## Taskbar peek idle cost (Q27)

Measured 2026-12-21, release build (`CARGO_TARGET_DIR=target/q27`), hidden resident in a temp data dir with its own
`APPGROUP_RS_IPC_SUFFIX`, tray off, 60 s per run, nothing shown and no input sent (the cursor was wherever the user
had it: over the taskbar about 5% of the peek-on run, never in the peek-off run).

| Resident idle, 60 s | CPU time | Working set | Private bytes | Threads |
| --- | --- | --- | --- | --- |
| `EnableTaskbarPeek` false (no timer) | 0 ms/min | 16.2 MB | 2.7 MB | 2 |
| `EnableTaskbarPeek` true | 15.6 ms/min (about 0.03% of one core) | 21.1 MB | 4.0 MB | 11 |

How it stays cheap: a `SetTimer` on the resident window polls `GetCursorPos` + `WindowFromPoint` + class name every
150 ms (50 ms while the cursor is over a taskbar or a peek is pending/shown); this classify step measured a median
34 us. UI Automation (`ElementFromPointBuildCache`, AutomationId `Appid: AppGroupRs.Group.<hash>`) runs only over a
taskbar, once per button entered (cached by the button rectangle, skipped while the cursor rests off any button):
median 8 ms, max 29 ms per lookup (cross-process to Explorer, release, 88 samples across the live taskbar). The UIA
client is created on the first taskbar visit and stays: about 10 MB of working set (mostly shared
UIAutomationCore pages; +1.3 MB private and the extra UIA threads in the table above). No low-level mouse hook.
Live probe: `cargo test --release --lib live_taskbar_probe_cost -- --ignored --nocapture` (read-only, no cursor movement).
