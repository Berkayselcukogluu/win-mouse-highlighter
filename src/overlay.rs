use crate::{
    render::{Button, Click, Renderer},
    settings::*,
    tray::{Tray, TrayAction},
};
use std::{
    cell::RefCell,
    ffi::c_void,
    process::{Child, Command},
    ptr::null_mut,
    time::{Duration, Instant, SystemTime},
};
use tiny_skia::Pixmap;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
};

const TIMER_ID: usize = 1;
const HOTKEY_ID: i32 = 1;

struct Monitor {
    hwnd: HWND,
    rect: RECT,
    scale: f32,
    pixmap: Pixmap,
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    nonempty: bool,
    visible: bool,
}

impl Monitor {
    fn width(&self) -> i32 {
        self.rect.right - self.rect.left
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.rect.left && x < self.rect.right && y >= self.rect.top && y < self.rect.bottom
    }

    fn present(&mut self, screen: HDC) {
        let n = self.pixmap.data().len();
        let src = self.pixmap.data();
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, n) };
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let pos = POINT { x: self.rect.left, y: self.rect.top };
        let size = SIZE { cx: self.width(), cy: self.rect.bottom - self.rect.top };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let _ = UpdateLayeredWindow(
                self.hwnd,
                screen,
                Some(&pos as *const _),
                Some(&size as *const _),
                self.dc,
                Some(&origin as *const _),
                COLORREF(0),
                Some(&blend as *const _),
                ULW_ALPHA,
            );
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
            self.nonempty = false;
        }
    }

    fn destroy(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap);
        }
    }
}

struct Effect {
    x: i32,
    y: i32,
    button: Button,
    start: Instant,
}

struct App {
    settings: Settings,
    mtime: Option<SystemTime>,
    monitors: Vec<Monitor>,
    renderer: Renderer,
    effects: Vec<Effect>,
    tray: Option<Tray>,
    last_tray_try: Instant,
    child: Option<Child>,
    controller: HWND,
    screen: HDC,
    last_tick: Instant,
    last_check: Instant,
    last_topmost: Instant,
    last_cursor: (i32, i32),
    dirty: bool,
    interval: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static CLICKS: RefCell<Vec<(i32, i32, Button)>> = const { RefCell::new(Vec::new()) };
}

fn class_name() -> PCWSTR {
    w!("WinMouseHighlighterWindow")
}

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let button = match wp.0 as u32 {
            WM_LBUTTONDOWN => Some(Button::Left),
            WM_RBUTTONDOWN => Some(Button::Right),
            WM_MBUTTONDOWN | WM_XBUTTONDOWN => Some(Button::Other),
            _ => None,
        };
        if let Some(b) = button {
            let info = &*(lp.0 as *const MSLLHOOKSTRUCT);
            CLICKS.with(|c| {
                if let Ok(mut c) = c.try_borrow_mut() {
                    c.push((info.pt.x, info.pt.y, b));
                }
            });
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER | WM_HOTKEY | WM_DISPLAYCHANGE => {
            APP.with(|a| {
                if let Ok(mut guard) = a.try_borrow_mut() {
                    if let Some(app) = guard.as_mut() {
                        match msg {
                            WM_TIMER => app.tick(),
                            WM_HOTKEY => app.toggle(),
                            _ => app.rebuild_monitors(),
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn enum_monitor(
    mon: HMONITOR,
    _: HDC,
    rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = &mut *(data.0 as *mut Vec<(HMONITOR, RECT)>);
    list.push((mon, *rect));
    TRUE
}

impl App {
    fn new(controller: HWND) -> Self {
        let settings = Settings::load();
        let tray = Tray::new(&settings);
        let mut app = App {
            interval: interval_for(&settings),
            mtime: Settings::modified(),
            settings,
            monitors: Vec::new(),
            renderer: Renderer::default(),
            effects: Vec::new(),
            tray,
            last_tray_try: Instant::now(),
            child: None,
            controller,
            screen: unsafe { GetDC(None) },
            last_tick: Instant::now(),
            last_check: Instant::now(),
            last_topmost: Instant::now(),
            last_cursor: (i32::MIN, i32::MIN),
            dirty: true,
        };
        app.rebuild_monitors();
        app
    }

    fn rebuild_monitors(&mut self) {
        for m in &mut self.monitors {
            m.destroy();
        }
        self.monitors.clear();
        let mut list: Vec<(HMONITOR, RECT)> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(enum_monitor), LPARAM(&mut list as *mut _ as isize));
        }
        for (mon, rect) in list {
            let (mut dx, mut dy) = (96u32, 96u32);
            unsafe {
                let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            }
            if let Some(m) = create_monitor(rect, dx as f32 / 96.0) {
                self.monitors.push(m);
            }
        }
        self.dirty = true;
    }

    fn toggle(&mut self) {
        self.settings.enabled = !self.settings.enabled;
        self.commit();
    }

    fn commit(&mut self) {
        self.settings.save();
        self.mtime = Settings::modified();
        self.sync_tray();
        self.apply_interval();
        self.dirty = true;
    }

    fn sync_tray(&self) {
        if let Some(t) = &self.tray {
            t.sync(&self.settings);
        }
    }

    fn apply_interval(&mut self) {
        let i = interval_for(&self.settings);
        if i != self.interval {
            self.interval = i;
            unsafe {
                SetTimer(self.controller, TIMER_ID, i, None);
            }
        }
    }

    fn open_settings(&mut self) {
        if let Some(c) = &mut self.child {
            if matches!(c.try_wait(), Ok(None)) {
                return;
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            self.child = Command::new(exe).arg("--settings").spawn().ok();
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;

        if now.duration_since(self.last_check) > Duration::from_millis(250) {
            self.last_check = now;
            let m = Settings::modified();
            if m != self.mtime {
                self.mtime = m;
                self.settings = Settings::load();
                self.sync_tray();
                self.apply_interval();
                self.dirty = true;
            }
        }

        if self.tray.is_none() && now.duration_since(self.last_tray_try) > Duration::from_secs(2) {
            self.last_tray_try = now;
            self.tray = Tray::new(&self.settings);
        }
        let (action, changed) = match &self.tray {
            Some(t) => t.poll(&mut self.settings),
            None => (TrayAction::None, false),
        };
        if changed {
            self.commit();
        }
        match action {
            TrayAction::OpenSettings => self.open_settings(),
            TrayAction::Quit => unsafe { PostQuitMessage(0) },
            TrayAction::None => {}
        }

        let clicks: Vec<_> = CLICKS.with(|c| c.borrow_mut().drain(..).collect());
        if self.settings.click_effects_enabled && self.settings.click_effect != ClickEffect::None {
            for (x, y, button) in clicks {
                self.effects.push(Effect { x, y, button, start: now });
            }
        }
        let duration = self.settings.effect_duration;
        let before = self.effects.len();
        self.effects
            .retain(|e| now.duration_since(e.start).as_secs_f32() < duration);
        if before != self.effects.len() {
            self.dirty = true;
        }

        if !self.settings.enabled {
            self.effects.clear();
            for m in &mut self.monitors {
                m.hide();
            }
            return;
        }

        if now.duration_since(self.last_topmost) > Duration::from_secs(2) {
            self.last_topmost = now;
            for m in &self.monitors {
                unsafe {
                    let _ = SetWindowPos(
                        m.hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        }

        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        let pulsing = self.settings.style == HighlightStyle::Pulse;
        if pulsing {
            self.renderer.advance(dt, &self.settings);
        }
        let cursor = (pt.x, pt.y);
        if !(self.dirty || pulsing || !self.effects.is_empty() || cursor != self.last_cursor) {
            return;
        }
        self.dirty = false;
        self.last_cursor = cursor;

        let spotlight = self.settings.style == HighlightStyle::Spotlight;
        for m in &mut self.monitors {
            let on = m.contains(cursor.0, cursor.1);
            let clicks: Vec<Click> = self
                .effects
                .iter()
                .filter(|e| m.contains(e.x, e.y))
                .map(|e| Click {
                    x: (e.x - m.rect.left) as f32,
                    y: (e.y - m.rect.top) as f32,
                    button: e.button,
                    age: now.duration_since(e.start).as_secs_f32(),
                })
                .collect();
            let needs = on || spotlight || !clicks.is_empty();
            if !needs && !m.nonempty {
                continue;
            }
            m.pixmap.fill(tiny_skia::Color::TRANSPARENT);
            if needs {
                let local = on.then(|| ((cursor.0 - m.rect.left) as f32, (cursor.1 - m.rect.top) as f32));
                self.renderer.draw(&mut m.pixmap, &self.settings, local, &clicks, m.scale);
            }
            m.nonempty = needs;
            m.present(self.screen);
        }
    }
}

fn interval_for(s: &Settings) -> u32 {
    if s.target_fps <= 30 { 33 } else { 16 }
}

fn create_monitor(rect: RECT, scale: f32) -> Option<Monitor> {
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let hinst = GetModuleHandleW(None).ok()?;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name(),
            w!("Highlight Overlay"),
            WS_POPUP,
            rect.left,
            rect.top,
            w,
            h,
            None,
            None,
            hinst,
            None,
        )
        .ok()?;
        let dc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        SelectObject(dc, bitmap);
        Some(Monitor {
            hwnd,
            rect,
            scale,
            pixmap: Pixmap::new(w as u32, h as u32)?,
            dc,
            bitmap,
            bits: bits as *mut u8,
            nonempty: false,
            visible: false,
        })
    }
}

pub fn run() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CreateMutexW(None, true, w!("Local\\WinMouseHighlighterSingleton"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let hinst = GetModuleHandleW(None).expect("module handle");
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: class_name(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let controller = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name(),
            w!("Controller"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            hinst,
            None,
        )
        .expect("controller window");

        let app = App::new(controller);
        let interval = app.interval;
        APP.with(|a| *a.borrow_mut() = Some(app));

        let _ = RegisterHotKey(
            controller,
            HOTKEY_ID,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            'H' as u32,
        );
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), hinst, 0).ok();
        SetTimer(controller, TIMER_ID, interval, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if let Some(h) = hook {
            let _ = UnhookWindowsHookEx(h);
        }
        let _ = UnregisterHotKey(controller, HOTKEY_ID);
        APP.with(|a| {
            if let Some(mut app) = a.borrow_mut().take() {
                for m in &mut app.monitors {
                    m.destroy();
                }
            }
        });
    }
}
