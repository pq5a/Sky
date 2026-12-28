# Sky

A small web browser written in Rust. Pages are drawn by [Servo](https://servo.org), the browser
engine started at Mozilla, and JavaScript runs in SpiderMonkey, the engine Firefox uses.
There is no Chromium in it.

**[Download Sky.exe](https://github.com/pq5a/Sky/releases/latest)** (Windows, 64-bit)

If Windows says `VCRUNTIME140.dll` or `MSVCP140.dll` is missing, install the
[Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe) from Microsoft.

## What works

- Tabs, back, forward, reload
- An address bar that also searches (DuckDuckGo)
- Opening a page from the command line: `Sky.exe example.com`

| Shortcut | Action |
| --- | --- |
| Ctrl+L | Go to the address bar |
| Ctrl+T / Ctrl+W | New tab / close tab |
| Ctrl+R or F5 | Reload |
| Alt+Left / Alt+Right | Back / forward |

## Not there yet

- Video and audio
- Dropdown menus (`<select>`), page pop-ups (`alert`, `confirm`), file pickers and downloads
- Typing with an input method, such as for Chinese or Japanese
- Bookmarks, history and staying signed in after a restart

Servo is still young, so some sites look wrong or don't work. Don't use Sky for banking or other
sensitive accounts.

## Building it

You need Windows with:

- [Rust](https://rustup.rs)
- Visual Studio Build Tools 2022, with "Desktop development with C++"
- LLVM: `winget install LLVM.LLVM`
- CMake: `winget install Kitware.CMake`
- Python 3.11 or newer: `winget install Python.Python.3.13`
- About 20 GB of free disk space

Then run:

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1
```

This creates `Sky.exe` in the project folder. The first build compiles the whole engine, so it
takes a long time. After that, only Sky's own code is rebuilt.

## Working on it

See [CONTRIBUTING.md](CONTRIBUTING.md). Claude Code reads [CLAUDE.md](CLAUDE.md) on its own.

## License

[Mozilla Public License 2.0](LICENSE), the same as Servo.
