# Windows Mouse Highlighter

<!-- I modernized a legacy macOS mouse highlighter originally written in Swift by rebuilding it from scratch using Rust and egui. It is currently working and left in this state for now, though it remains open for future improvements and new features. Feel free to fork or build upon it. -->

A lightweight Windows app that highlights the mouse cursor and animates clicks, built for screen recordings, presentations and demos. A Windows take on [mac-mouse-highlighter](https://github.com/nikhilbhansali/mac-mouse-highlighter), written in Rust with egui.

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

## Publish to GitHub

Run these commands inside this folder:

```powershell
git init
git add .
git commit -m "Initial commit"
git branch -M main
git remote add origin https://github.com/Berkayselcukogluu/win-mouse-highlighter.git
git push -u origin main
```

Create an empty repository named `win-mouse-highlighter` on https://github.com/new first (without README, license or .gitignore).

## License

MIT
