# Notice

RustyAppGroups is a native Rust rewrite of **[AppGroup](https://github.com/iandiv/AppGroup)** by
**[IanDiv](https://github.com/iandiv)**.

- The idea, the user-facing behaviour (taskbar-pinned groups opening a Windows 11 style popup),
  the popup layout and positioning rules, and the `appgroups.json` data format all come from AppGroup.
- No AppGroup source code is included; the C# implementation was used as a reference while
  rewriting it with Win32 and Direct2D to reduce memory use.
- The orange application icon in `assets/` is an original design created for `RustyAppGroups`.
- AppGroup is released under the MIT License, Copyright (c) 2025 IanDiv. Its license text is kept in
  [LICENSE.upstream](LICENSE.upstream).

If you like the idea, please star and support the original project.
