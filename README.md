# NumCalc

**English** · [Українська](README.uk.md) · [Русский](README.ru.md)

A lightweight expression calculator for Windows. It pops up when you press NumLock, takes up a single line and ships as one file of about 0.5 MB. Written in Rust on plain Win32, with no frameworks.

![Skins](docs/skins.png)

## Features

- The result appears as you type; history, variables, percentages (`1200-15%` = 1020).
- Nine modes: line, simple, business, programmer, scientific, machining, unit converter, dates and time, statistics.
- Machining mode: cutting data, threads, ISO 286 tolerances and fits, hole coordinates, tapers, ball mills, helical interpolation, weight, hardness.
- Interface and help in English, Ukrainian, Russian and Polish (menu → Language).
- Opens with NumLock, double NumLock or Scroll Lock. NumLock stays on while the program is running.
- 10 skins, a choice of fonts, number pad on the left or right.
- Your own functions in `.udf` files and your own materials list.

![Machining mode](docs/machine.png)

> Machining results are for reference only. Before cutting, check the cutting data against the tool catalogue and the dimensions against the drawing.

## Installation

Download the archive from [Releases](https://github.com/GomerZp/NumCalc/releases) and extract it to a folder you can write to: `numcalc.ini` (settings) and `numcalc_history.txt` (history) are kept next to the program.

The program has no digital signature, so Windows may say "Unknown publisher". Right-click the archive → Properties → Unblock, then extract it.

## Main keys

| Key | Action |
|---|---|
| NumLock (configurable) | show or hide |
| Enter | save to history |
| Ctrl+Enter | copy the result |
| Up / Down, F4 | past expressions |
| Ctrl+1…9 | calculator mode |
| Ctrl+K | keypad |
| Ctrl+D | next skin |
| F10 | menu |
| F1 | full help |
| Esc | hide |

## Your own functions

All `*.udf` files next to the program are read at startup. See `udf/Функции.udf` for an example:

```
MileToKm(X)=X*1.609344 //miles to kilometres
```

## Building

1. Install [Build Tools for Visual Studio](https://visualstudio.microsoft.com/downloads/) with the "Desktop development with C++" workload.
2. Install [rustup](https://rustup.rs).
3. Run `cargo build --release`, or press Ctrl+Shift+B in VS Code.

The required Rust version (1.77.2) is downloaded automatically: it is the last one that officially supports Windows 7. The result is `target\release\numcalc.exe`.

Tests: `cargo test`.

The icon, manifest and version information live in `app.res`. After editing `app.rc`, rebuild it with `rc.exe /fo app.res app.rc` or `windres -c 65001 app.rc -O res -o app.res`.

## Releasing a new version

1. Change the version in `Cargo.toml` and `app.rc`, then rebuild `app.res`.
2. Push a tag: `git tag v0.14.0` and `git push origin v0.14.0`. GitHub Actions builds the archive and creates the release.

## Layout

| File | Contents |
|---|---|
| `src/calc.rs` | expression parsing and evaluation |
| `src/forms.rs`, `shop.rs`, `stats.rs` | calculation forms |
| `src/modes.rs` | modes and key layouts |
| `src/hotkey.rs` | hotkey detection |
| `src/skins.rs` | skins |
| `src/lang.rs`, `help*.txt`, `materials_*.txt` | translations |
| `src/config.rs` | settings and files |
| `src/win.rs` | window, menu, tray; the only Windows-specific part |

## Limitations

The hotkey does not work while a window running as administrator is active.

## Credits

The idea comes from NumLock Calculator by Vladimir Potapov. This is a separate project: the code was written from scratch and is not affiliated with the original author.

## License

[MIT](LICENSE)
