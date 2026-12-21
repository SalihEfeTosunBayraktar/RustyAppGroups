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
| appgroup-rs, resident idle | 12.3 MB | 2.5 MB | 5 |
| appgroup-rs, after 20 popup opens | 35.0 to 35.1 MB | 13.1 to 13.4 MB | 16 |
| appgroup-rs, main + editor windows open (hidden) | 36.4 to 36.5 MB | 14.0 MB | 16 |
| appgroup-rs, after closing them (working set trimmed on close) | 0.3 MB | 13.3 to 14.0 MB | 16 |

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
