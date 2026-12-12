# Windows Mouse Highlighter

I modernized a legacy macOS mouse highlighter originally written in Swift by rebuilding it from scratch using Rust and egui library. It is currently working and left in this state for now, though it remains open for future improvements and new features. Feel free to fork or build upon it.

## Features

- **Highlight styles:** Circle, Spotlight, Ring, Crosshair, Pulse
- **Click effects:** Ripple, Color Flash, Shrink & Bounce
- Customizable color, size, opacity and per-style options
- Works across multiple monitors and DPI settings
- System tray menu, live-preview settings window, launch at login
- Toggle anytime with `Ctrl+Alt+Shift+H`

## Build

Requires [Rust](https://rustup.rs) and the Visual Studio Build Tools (C++ workload).

```powershell
cargo build --release
```

The executable is created at `target\release\win-mouse-highlighter.exe`.

## Usage

Run the executable. It lives in the system tray; right-click the tray icon to toggle the highlighter, change style or effect, or open **Settings**. Settings are stored in `%APPDATA%\WinMouseHighlighter\settings.json`.

## License

MIT
