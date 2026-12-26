# Windows Mouse Highlighter

A lightweight, multi-monitor, DPI-aware Windows cursor highlighter built with Rust, Win32 API, `tiny-skia`, and `egui`.

## Features

- **Highlight styles:** Circle, Spotlight, Ring, Crosshair, Pulse
- **Click effects:** Ripple, Color Flash, Shrink & Bounce
- Customizable color, size, opacity, and per-style options
- Multi-monitor and per-monitor DPI support
- System tray menu, live-preview settings window, and optional launch at login
- Global hotkey toggle: `Ctrl+Alt+Shift+H`

## Download

Download the latest standalone Windows executable from the [GitHub Releases](https://github.com/Berkayselcukogluu/win-mouse-highlighter/releases) page.

## Build from Source

Requires [Rust](https://rustup.rs) and the Visual Studio Build Tools (Desktop development with C++).

```powershell
cargo test
cargo build --release
```

The executable is created at `target\release\win-mouse-highlighter.exe`.

## Usage

Run `win-mouse-highlighter.exe`. The app lives in the system tray — right-click the tray icon to toggle the highlighter, switch styles or click effects, or open **Settings**. Configuration is stored at `%APPDATA%\WinMouseHighlighter\settings.json`.

## License

MIT
