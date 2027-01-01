//! Win32 boundary. The resident process owns the input state. The optional editor
//! runs in a child process so closing it also frees fonts and the graphics context.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{
    engine::{Engine, Output, Recording},
    model::*,
    overlay::Overlay,
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::{Path, PathBuf},
    process::{Child, Command},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{
        Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*,
    },
};
const TRAY: u32 = WM_APP + 18;
pub const OPEN: u32 = WM_APP + 20;
pub const STOP: u32 = OPEN + 1;
pub const QUIT: u32 = OPEN + 2;
pub const LOAD: u32 = OPEN + 3;
pub const STATUS: u32 = OPEN + 5;
const FOCUS: u32 = OPEN + 6;
const MENU: u32 = OPEN + 7;
const REICON: u32 = OPEN + 8;
const MOTION: u32 = OPEN + 9;
const CLICK_POINT: u32 = OPEN + 10;
const CLASS: &str = "D4HelperRustResident4";
const TAG: usize = 0xD4A41101;
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn notice(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            w(s).as_ptr(),
            w("D4 Helper").as_ptr(),
            MB_ICONWARNING,
        );
    }
}
pub fn signal(hwnd: usize, msg: u32) -> bool {
    hwnd != 0 && unsafe { PostMessageW(hwnd as HWND, msg, 0, 0) != 0 }
}
pub fn status(hwnd: usize) -> usize {
    let mut n = 0;
    if hwnd != 0 {
        unsafe {
            SendMessageTimeoutW(hwnd as HWND, STATUS, 0, 0, SMTO_ABORTIFHUNG, 150, &mut n);
        }
    }
    n
}
thread_local! {
 static QUEUE:RefCell<VecDeque<(u32,usize,isize,Instant)>>=const{RefCell::new(VecDeque::new())};
 static HUD:RefCell<Overlay>=const{RefCell::new(Overlay::Keys(String::new(),Vec::new(),None))};
 static WATCHED:std::cell::Cell<(HWND, [u16; 2])>=const{std::cell::Cell::new((null_mut(), [0; 2]))};
 static TRACE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
 static TRAILING_MOVE:std::cell::Cell<Option<(POINT,Instant)>>=const{std::cell::Cell::new(None)};
 static LAST_SAMPLE:std::cell::Cell<Option<u32>>=const{std::cell::Cell::new(None)};
 static STATE:std::cell::Cell<usize>=const{std::cell::Cell::new(1)};
 static SIMULATED:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
 static TASKBAR:std::cell::Cell<u32>=const{std::cell::Cell::new(0)};
}
fn queue(t: u32, a: usize, b: isize) {
    queue_at(t, a, b, Instant::now());
}
const BACKGROUND_INPUT: u32 = OPEN + 11;
fn queue_input(k: u16, down: bool, point: Option<POINT>) {
    // Only unlock and emergency stop may pass through during a focus change.
    // Keep their origin even if the game is back before the queue is drained.
    let (target, controls) = WATCHED.get();
    if target.is_null() || target != unsafe { GetForegroundWindow() } {
        if controls.contains(&k) {
            queue(BACKGROUND_INPUT, k as usize, down as isize);
        }
        return;
    }
    flush_motion();
    if STATE.get() & 8 != 0
        && let Some(pt) = point
    {
        queue(CLICK_POINT, pt.x as usize, pt.y as isize);
    }
    queue(WM_INPUT, k as usize, down as isize);
}
fn queue_at(t: u32, a: usize, b: isize, when: Instant) {
    QUEUE.with_borrow_mut(|q| {
        if q.len() < 4096 {
            q.push_back((t, a, b, when))
        } else {
            q.clear();
            q.push_back((STOP, 0, 0, when))
        }
    })
}
unsafe extern "system" fn window(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    if msg != 0 && msg == TASKBAR.get() {
        queue(REICON, 0, 0);
        return 0;
    }
    match msg {
        TRAY => match lp as u32 {
            WM_LBUTTONDBLCLK => queue(OPEN, 0, 0),
            WM_RBUTTONUP => queue(MENU, 0, 0),
            _ => (),
        },
        STATUS => return STATE.get() as isize,
        0x801a => return SIMULATED.get() as isize,
        OPEN..=LOAD => queue(msg, 0, 0),
        WM_CLOSE | WM_ENDSESSION => queue(QUIT, 0, 0),
        WM_POWERBROADCAST if wp == 4 => {
            queue(STOP, 0, 0);
            return 1;
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}
unsafe extern "system" fn paint(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_NCHITTEST => return HTTRANSPARENT as isize,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut rc = RECT::default();
            GetClientRect(h, &mut rc);
            HUD.with_borrow(|state| state.paint(dc, rc.right, rc.bottom));
            EndPaint(h, &ps);
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}
unsafe extern "system" fn focus(_: HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    queue(FOCUS, h as usize, 0);
    PostThreadMessageW(GetCurrentThreadId(), WM_NULL, 0, 0);
}
fn normalized_key(k: u32) -> u32 {
    match k {
        160 | 161 => 16,
        162 | 163 => 17,
        164 | 165 => 18,
        n => n,
    }
}

// The editor only observes its own window messages. Preserve the Windows key code
// before egui merges numpad digits with the number row and drops modifier keys.
#[derive(Clone, Default)]
pub struct EditorKeys(std::rc::Rc<std::cell::Cell<Option<u16>>>);
impl EditorKeys {
    pub fn listener(&self) -> eframe::EventLoopBuilderHook {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        let keys = self.clone();
        Box::new(move |builder| {
            builder.with_msg_hook(move |ptr| {
                // SAFETY: winit supplies a valid MSG for the duration of this callback.
                let msg = unsafe { &*ptr.cast::<MSG>() };
                if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
                    keys.press(msg.wParam as u32, msg.lParam & (1 << 30) != 0);
                }
                false
            });
        })
    }
    pub fn press(&self, vk: u32, repeat: bool) {
        if !repeat && vk < 256 && self.0.get().is_none() {
            self.0.set(Some(normalized_key(vk) as u16));
        }
    }
    pub fn take(&self) -> Option<u16> {
        self.0.take()
    }
}
fn flush_motion() {
    if let Some((pt, when)) = TRAILING_MOVE.take() {
        queue_at(MOTION, pt.x as usize, pt.y as isize, when);
    }
}
fn sample_motion(pt: POINT, stamp: u32, when: Instant) {
    let delta = LAST_SAMPLE.get().map(|last| stamp.wrapping_sub(last));
    if delta.is_some_and(|ms| ms < 16) {
        TRAILING_MOVE.set(Some((pt, when)));
        return;
    }
    // Preserve the end of a quick flick followed by a pause.
    if delta.is_some_and(|ms| ms >= 32) {
        flush_motion();
    }
    LAST_SAMPLE.set(Some(stamp));
    TRAILING_MOVE.set(None);
    queue_at(MOTION, pt.x as usize, pt.y as isize, when);
}
unsafe extern "system" fn keyboard(code: i32, wp: usize, lp: isize) -> isize {
    if code >= 0 {
        let x = &*(lp as *const KBDLLHOOKSTRUCT);
        if x.flags & LLKHF_INJECTED == 0 && x.dwExtraInfo != TAG {
            let k = normalized_key(x.vkCode);
            if k < 256 {
                queue_input(
                    k as u16,
                    matches!(wp as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
                    None,
                )
            }
        }
    }
    if QUEUE.with_borrow(|q| !q.is_empty()) {
        PostThreadMessageW(GetCurrentThreadId(), WM_NULL, 0, 0);
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}
unsafe extern "system" fn mouse(code: i32, wp: usize, lp: isize) -> isize {
    if code >= 0 && (wp as u32 != WM_MOUSEMOVE || TRACE.get()) {
        let x = &*(lp as *const MSLLHOOKSTRUCT);
        if x.flags & LLMHF_INJECTED == 0 && x.dwExtraInfo != TAG {
            if wp as u32 == WM_MOUSEMOVE && WATCHED.get().0 == GetForegroundWindow() {
                sample_motion(x.pt, x.time, Instant::now());
            }
            let key = match wp as u32 {
                WM_LBUTTONDOWN | WM_LBUTTONUP => 1,
                WM_RBUTTONDOWN | WM_RBUTTONUP => 2,
                WM_MBUTTONDOWN | WM_MBUTTONUP => 4,
                WM_XBUTTONDOWN | WM_XBUTTONUP => {
                    if x.mouseData >> 16 == 2 {
                        6
                    } else {
                        5
                    }
                }
                WM_MOUSEHWHEEL => {
                    if (x.mouseData as i32) > 0 {
                        WHEEL_RIGHT
                    } else {
                        WHEEL_LEFT
                    }
                }
                WM_MOUSEWHEEL => {
                    if (x.mouseData as i32) > 0 {
                        UP
                    } else {
                        DOWN
                    }
                }
                _ => 0,
            };
            if key != 0 {
                queue_input(
                    key,
                    matches!(
                        wp as u32,
                        WM_LBUTTONDOWN
                            | WM_RBUTTONDOWN
                            | WM_MBUTTONDOWN
                            | WM_XBUTTONDOWN
                            | WM_MOUSEWHEEL
                            | WM_MOUSEHWHEEL
                    ),
                    Some(x.pt),
                )
            }
        }
    }
    if QUEUE.with_borrow(|q| !q.is_empty()) {
        PostThreadMessageW(GetCurrentThreadId(), WM_NULL, 0, 0);
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}
unsafe fn matches(h: HWND, plan: &Plan) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == 0 || pid == std::process::id() {
        return false;
    }
    let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if proc.is_null() {
        return false;
    }
    let mut buf = [0; 2048];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(proc);
    if ok == 0 {
        return false;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    plan.matches(
        path.rsplit('\\').next().unwrap_or_default(),
        &String::from_utf16_lossy(&buf[..n as usize]),
    )
}
// The editor requests one frame only after an explicit click. Never fall back
// to a desktop DC: only the configured game's client area belongs on the map.
struct GameSearch<'a> {
    plan: &'a Plan,
    found: HWND,
}
unsafe extern "system" fn game_window(h: HWND, lp: isize) -> i32 {
    let search = &mut *(lp as *mut GameSearch<'_>);
    if IsWindowVisible(h) != 0 && IsIconic(h) == 0 && matches(h, search.plan) {
        search.found = h;
        return 0;
    }
    1
}
pub fn capture_game(plan: &Plan) -> Result<eframe::egui::ColorImage> {
    unsafe {
        let mut search = GameSearch {
            plan,
            found: null_mut(),
        };
        EnumWindows(
            Some(game_window),
            (&mut search as *mut GameSearch<'_>) as isize,
        );
        let game = search.found;
        if game.is_null() {
            return Err(format!(
                "未找到可见的 {} 窗口。请打开游戏并检查方案的进程和标题，或载入游戏截图。",
                plan.process
            ));
        }
        let editor = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(editor, &mut pid);
        if pid != std::process::id() || SetForegroundWindow(game) == 0 {
            return Err("无法切换到游戏，请使用窗口模式或载入截图。".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(450));
        let result = if GetForegroundWindow() == game && matches(game, plan) {
            client_image(game)
        } else {
            Err("游戏窗口已切换，未截取画面。".into())
        };
        if GetForegroundWindow() == game {
            SetForegroundWindow(editor);
        }
        result
    }
}
unsafe fn client_image(h: HWND) -> Result<eframe::egui::ColorImage> {
    let mut area = RECT::default();
    if h.is_null() || GetClientRect(h, &mut area) == 0 || area.right < 2 || area.bottom < 2 {
        return Err("无法读取游戏窗口的尺寸。".into());
    }
    // DirectX games often return a flat gray surface from GetDC(hwnd). Capture
    // the already-composited desktop image first, then fall back to the window
    // DC for classic GDI games.
    let mut origin = POINT { x: 0, y: 0 };
    if ClientToScreen(h, &mut origin) != 0 {
        let desktop = GetDC(null_mut());
        if !desktop.is_null() {
            let image = copy_frame_at(desktop, origin.x, origin.y, area.right, area.bottom);
            ReleaseDC(null_mut(), desktop);
            if image.is_ok() {
                return image;
            }
        }
    }
    let src = GetDC(h);
    if src.is_null() {
        return Err("无法读取游戏画面，请使用窗口模式或载入截图。".into());
    }
    let image = copy_frame(src, area.right, area.bottom);
    ReleaseDC(h, src);
    image.map_err(|_| "游戏没有提供可读画面，请切换到无边框窗口模式或载入截图。".into())
}
unsafe fn copy_frame(src: HDC, width: i32, height: i32) -> Result<eframe::egui::ColorImage> {
    copy_frame_at(src, 0, 0, width, height)
}
unsafe fn copy_frame_at(
    src: HDC,
    source_x: i32,
    source_y: i32,
    width: i32,
    height: i32,
) -> Result<eframe::egui::ColorImage> {
    let scale = (2560.0 / width.max(height) as f64).min(1.);
    let w = (width as f64 * scale).round().max(1.) as i32;
    let h = (height as f64 * scale).round().max(1.) as i32;
    let dc = CreateCompatibleDC(src);
    if dc.is_null() {
        return Err("无法创建取点画布。".into());
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        return Err("无法创建游戏画面。".into());
    }
    let old = SelectObject(dc, bitmap);
    SetStretchBltMode(dc, HALFTONE);
    SetBrushOrgEx(dc, 0, 0, null_mut());
    let mut result = Err("没有截到游戏画面，请切换到无边框窗口模式或载入截图。".into());
    if !old.is_null()
        && !bits.is_null()
        && StretchBlt(
            dc, 0, 0, w, h, src, source_x, source_y, width, height, SRCCOPY,
        ) != 0
        && GdiFlush() != 0
    {
        let bytes = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize);
        if frame_is_informative(bytes) {
            let pixels = bytes
                .chunks_exact(4)
                .map(|p| eframe::egui::Color32::from_rgb(p[2], p[1], p[0]))
                .collect();
            result = Ok(eframe::egui::ColorImage::new(
                [w as usize, h as usize],
                pixels,
            ));
        }
    }
    if !old.is_null() {
        SelectObject(dc, old);
    }
    DeleteObject(bitmap);
    DeleteDC(dc);
    result
}
fn frame_is_informative(bytes: &[u8]) -> bool {
    let pixels = bytes
        .chunks_exact(4)
        .step_by((bytes.len() / 4 / 4096).max(1));
    let mut count = 0usize;
    let mut min_l = 255u8;
    let mut max_l = 0u8;
    let mut min_c = 255u8;
    let mut max_c = 0u8;
    for p in pixels {
        count += 1;
        let l = ((u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2])) / 3) as u8;
        min_l = min_l.min(l);
        max_l = max_l.max(l);
        let c = p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]);
        min_c = min_c.min(c);
        max_c = max_c.max(c);
    }
    count > 0 && (max_l.saturating_sub(min_l) >= 12 || max_c.saturating_sub(min_c) >= 12)
}

fn input(k: u16, down: bool) -> INPUT {
    let mut i = INPUT::default();
    if k <= 6 || k >= UP {
        let (flags, data) = match k {
            1 => (if down { 2 } else { 4 }, 0),
            2 => (if down { 8 } else { 16 }, 0),
            4 => (if down { 32 } else { 64 }, 0),
            5 | 6 => (if down { 128 } else { 256 }, (k - 4) as u32),
            _ => (
                if matches!(k, WHEEL_LEFT | WHEEL_RIGHT) {
                    MOUSEEVENTF_HWHEEL
                } else {
                    MOUSEEVENTF_WHEEL
                },
                if matches!(k, UP | WHEEL_RIGHT) {
                    120
                } else {
                    (-120i32) as u32
                },
            ),
        };
        i.r#type = INPUT_MOUSE;
        i.Anonymous.mi = MOUSEINPUT {
            mouseData: data,
            dwFlags: flags,
            dwExtraInfo: TAG,
            ..Default::default()
        }
    } else {
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki = KEYBDINPUT {
            wVk: k,
            dwFlags: if down { 0 } else { KEYEVENTF_KEYUP }
                | if matches!(k, 33..=40 | 45 | 46 | 111 | 144) {
                    KEYEVENTF_EXTENDEDKEY
                } else {
                    0
                },
            dwExtraInfo: TAG,
            ..Default::default()
        }
    }
    i
}
// Store client-relative positions so moving the game to another monitor or
// resizing its window does not move clicks into the desktop or title bar.
fn normalize_axis(px: i32, size: i32) -> Option<u16> {
    if size <= 1 || !(0..size).contains(&px) {
        return None;
    }
    let span = i64::from(size - 1);
    Some(((i64::from(px) * 65535 + span / 2) / span) as u16)
}
fn client_axis(value: u16, size: i32) -> i32 {
    ((i64::from(value) * i64::from(size - 1) + 32767) / 65535) as i32
}
unsafe fn record_point(
    h: HWND,
    mut pt: POINT,
    recording: &mut Recording,
    t: u64,
    anchor: bool,
) -> bool {
    let mut rect = RECT::default();
    if ScreenToClient(h, &mut pt) == 0 || GetClientRect(h, &mut rect) == 0 {
        return false;
    }
    let (Some(x), Some(y)) = (
        normalize_axis(pt.x, rect.right),
        normalize_axis(pt.y, rect.bottom),
    ) else {
        return false;
    };
    recording.position(x, y, t, anchor);
    true
}
fn desktop_axis(px: i32, origin: i32, size: i32) -> Option<i32> {
    let offset = i64::from(px) - i64::from(origin);
    if !(0..i64::from(size)).contains(&offset) {
        return None;
    }
    Some(((offset * 65536 + 32768) / i64::from(size)) as i32)
}
unsafe fn move_input(target: HWND, p: CursorPoint) -> Option<INPUT> {
    let mut r = RECT::default();
    if target.is_null()
        || GetForegroundWindow() != target
        || GetClientRect(target, &mut r) == 0
        || r.right <= 1
        || r.bottom <= 1
    {
        return None;
    }
    let mut pos = POINT {
        x: client_axis(p.x, r.right),
        y: client_axis(p.y, r.bottom),
    };
    if ClientToScreen(target, &mut pos) == 0 {
        return None;
    }
    let over = WindowFromPoint(pos);
    if over != target && IsChild(target, over) == 0 {
        return None;
    }
    let mut input = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    input.Anonymous.mi = MOUSEINPUT {
        dx: desktop_axis(
            pos.x,
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
        )?,
        dy: desktop_axis(
            pos.y,
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )?,
        dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        dwExtraInfo: TAG,
        ..Default::default()
    };
    Some(input)
}
#[derive(Default)]
struct Driver {
    held: [u64; 4],
    dry: bool,
    releasing: bool,
}
impl Driver {
    fn send(&mut self, target: HWND, k: u16, down: bool) -> bool {
        if !self.dry {
            if down && (target.is_null() || unsafe { GetForegroundWindow() } != target) {
                return false;
            }
            if unsafe { SendInput(1, &input(k, down), size_of::<INPUT>() as i32) } != 1 {
                return false;
            }
        }
        if self.dry {
            SIMULATED.set(SIMULATED.get() + 1)
        }
        if k < 256 {
            let word = &mut self.held[k as usize / 64];
            let bit = 1u64 << (k % 64);
            if down { *word |= bit } else { *word &= !bit }
        }
        true
    }
    fn release(&mut self) {
        for k in 0..256u16 {
            if self.held[k as usize / 64] & (1u64 << (k % 64)) != 0 {
                self.send(null_mut(), k, false);
            }
        }
        self.releasing = self.held != [0; 4];
    }
    fn flush(&mut self, engine: &mut Engine, h: HWND) -> bool {
        let mut ok = true;
        for event in engine.output.drain(..) {
            let sent = match event {
                Output::Key(k, down) => self.send(h, k, down),
                Output::Move(_) if self.dry => {
                    SIMULATED.set(SIMULATED.get() + 1);
                    true
                }
                Output::Move(p) => unsafe {
                    move_input(h, p)
                        .is_some_and(|input| SendInput(1, &input, size_of::<INPUT>() as i32) == 1)
                },
            };
            if !sent {
                ok = false;
                break;
            }
        }
        ok
    }
}
impl Drop for Driver {
    fn drop(&mut self) {
        self.release()
    }
}
unsafe fn make_window(class: &str, func: WNDPROC, overlay: bool) -> HWND {
    let name = w(class);
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: func,
        hInstance: instance,
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let style = if overlay {
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST
    } else {
        0
    };
    CreateWindowExW(
        WS_EX_TOOLWINDOW | style,
        name.as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        instance,
        null(),
    )
}
unsafe fn draw(h: HWND, target: HWND, e: &Engine, recording: bool, locked: bool) {
    if h.is_null() {
        return;
    }
    if target.is_null() || !e.focused || !e.desk.overlay && !recording && !locked {
        ShowWindow(h, SW_HIDE);
        return;
    }
    let state = if recording {
        Overlay::Recording(e.desk.current().name.clone(), key(e.desk.record))
    } else {
        let mut hud = Overlay::keys(e.desk.current(), |i| e.active().any(|idx| idx == i));
        hud.show_lock(e.desk.window_lock, locked, e.desk.overlay);
        hud
    };
    let monitor = MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST);
    let (mut dpi, mut dpi_y) = (96, 96);
    if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) != 0 {
        dpi = 96;
    }
    let scale = (dpi as f32 / 96.).clamp(1., 4.);
    let (width, height) = state.scaled_size(scale);
    if height == 0 {
        ShowWindow(h, SW_HIDE);
        return;
    }
    let mut rect = RECT::default();
    GetWindowRect(target, &mut rect);
    let mut previous = RECT::default();
    GetClientRect(h, &mut previous);
    HUD.with_borrow_mut(|s| *s = state);
    if previous.right != width || previous.bottom != height {
        let corner = (17. * scale).round() as i32;
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, corner, corner);
        if !region.is_null() && SetWindowRgn(h, region, 0) == 0 {
            DeleteObject(region);
        }
    }
    SetLayeredWindowAttributes(h, 0, ((e.desk.opacity as u32 * 255) / 100) as u8, LWA_ALPHA);
    SetWindowPos(
        h,
        HWND_TOPMOST,
        rect.left + (24. * scale).round() as i32,
        rect.top + (55. * scale).round() as i32,
        width,
        height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    InvalidateRect(h, null(), 1);
}
unsafe fn menu(h: HWND) {
    let m = CreatePopupMenu();
    for (id, label) in [
        (OPEN, "打开助手"),
        (STOP, "全部停止并解锁"),
        (QUIT, "退出助手"),
    ] {
        AppendMenuW(m, MF_STRING, id as usize, w(label).as_ptr());
    }
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    SetForegroundWindow(h);
    let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
    DestroyMenu(m);
    if n != 0 {
        queue(n as u32, 0, 0)
    }
}
unsafe extern "system" fn close_editor(h: HWND, lp: isize) -> i32 {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == lp as u32 && IsWindowVisible(h) != 0 {
        PostMessageW(h, WM_CLOSE, 0, 0);
    }
    1
}
unsafe extern "system" fn find_child(h: HWND, lp: isize) -> i32 {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == lp as u32 && IsWindowVisible(h) != 0 {
        ShowWindow(h, SW_RESTORE);
        SetForegroundWindow(h);
        return 0;
    }
    1
}
unsafe fn editor(child: &mut Option<Child>, h: HWND, path: &Path, dry: bool) {
    if let Some(c) = child
        && matches!(c.try_wait(), Ok(None))
    {
        EnumWindows(Some(find_child), c.id() as isize);
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut cmd = Command::new(exe);
    cmd.arg("--editor")
        .arg((h as usize).to_string())
        .arg("--config")
        .arg(path);
    if dry {
        cmd.arg("--dry-run");
    }
    match cmd.spawn() {
        Ok(c) => *child = Some(c),
        Err(err) => notice(&err.to_string()),
    }
}
unsafe fn remove_hooks(hooks: &mut [HHOOK; 2]) {
    for hook in hooks {
        if !hook.is_null() {
            UnhookWindowsHookEx(*hook);
            *hook = null_mut()
        }
    }
}
const LOCK_TIMEOUT: u64 = 2000;
const LOCK_RETRY: u64 = 200;
#[derive(Debug, PartialEq)]
enum LockAction {
    Ready(u64),
    Request,
    Wait,
    Cancel,
}
struct WindowLock {
    pid: u32,
    since: Option<u64>,
    retry: Option<u64>,
}
impl WindowLock {
    fn new(pid: u32) -> Self {
        Self {
            pid,
            since: None,
            retry: None,
        }
    }
    fn check(&mut self, pid: u32, foreground: bool, now: u64) -> LockAction {
        if pid == 0
            || self.pid != pid
            || self.since.is_some_and(|start| now >= start + LOCK_TIMEOUT)
        {
            return LockAction::Cancel;
        }
        if foreground {
            self.retry = None;
            return LockAction::Ready(self.since.take().map_or(0, |start| now - start));
        }
        let start = *self.since.get_or_insert(now);
        if self.retry.is_some_and(|due| now < due) {
            return LockAction::Wait;
        }
        self.retry = Some((now + LOCK_RETRY).min(start + LOCK_TIMEOUT));
        LockAction::Request
    }
}
unsafe fn window_pid(h: HWND) -> u32 {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    pid
}
#[derive(Default)]
struct Watch {
    target: HWND,
    hooks: [HHOOK; 2],
    lock: Option<WindowLock>,
    rec: Option<Recording>,
    hook_error: bool,
}
impl Watch {
    fn stop(&mut self, e: &mut Engine, drv: &mut Driver) {
        self.lock = None;
        self.rec = None;
        e.stop();
        // Discard unsent downs and release only keys actually sent.
        e.output.clear();
        drv.release();
    }
    unsafe fn attach(&mut self, e: &mut Engine, drv: &mut Driver) {
        self.stop(e, drv);
        e.focus(false);
        remove_hooks(&mut self.hooks);
        self.target = null_mut();
        WATCHED.set((null_mut(), [0; 2]));
        self.hook_error = false;
        let h = GetForegroundWindow();
        if !h.is_null() && matches(h, e.desk.current()) {
            self.hooks[0] =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), GetModuleHandleW(null()), 0);
            if self.hooks[0].is_null() {
                self.hook_error = true;
                return;
            }
            self.target = h;
            WATCHED.set((h, [e.desk.window_lock, e.desk.emergency]));
            e.focus(true);
            seed_keys(e);
        }
    }
    // A lock owns exactly one HWND. Never replace it with another window
    // matching the same plan. Retries use the resident's existing timer.
    unsafe fn sync(&mut self, e: &mut Engine, drv: &mut Driver, now: u64) {
        let Some(lock) = &mut self.lock else {
            self.attach(e, drv);
            return;
        };
        let h = self.target;
        let pid = window_pid(h);
        let foreground = GetForegroundWindow() == h && IsIconic(h) == 0;
        if !foreground && e.focused {
            self.rec = None;
            e.suspend();
            drv.release();
        }
        if drv.releasing || IsWindowVisible(h) == 0 || !matches(h, e.desk.current()) {
            self.attach(e, drv);
            return;
        }
        match lock.check(pid, foreground, now) {
            LockAction::Cancel => self.attach(e, drv),
            LockAction::Request => {
                if !drv.dry {
                    if IsIconic(h) != 0 {
                        ShowWindowAsync(h, SW_RESTORE);
                    }
                    SetForegroundWindow(h);
                }
            }
            LockAction::Wait => (),
            LockAction::Ready(elapsed) => {
                if !e.focused {
                    e.resume(elapsed);
                    seed_keys(e);
                }
            }
        }
    }
}
unsafe fn seed_keys(e: &mut Engine) {
    for &k in KEYS {
        if k < 256 {
            e.edge(k, GetAsyncKeyState(k as i32) < 0);
        }
    }
}
fn finish_recording(
    e: &mut Engine,
    mut r: Recording,
    now: u64,
    path: &Path,
    target: HWND,
) -> Result<()> {
    if e.desk.pointer == PointerMode::Path
        && let Some((pt, when)) = TRAILING_MOVE.take()
        && !target.is_null()
    {
        let t = now.saturating_sub(when.elapsed().as_millis() as u64);
        unsafe {
            record_point(target, pt, &mut r, t, false);
        }
    }
    let (rows, track) = r.finish(now);
    if rows.is_empty() && track.is_empty() {
        return Ok(());
    }
    let mut d = Desk::read(path)?;
    if d != e.desk {
        return Err("录制期间配置已更改".into());
    }
    let hot = d.free(d.active);
    let pos = d.active;
    d.plans[pos].binds.insert(
        0,
        Bind {
            name: if track.is_empty() {
                "按键录制"
            } else {
                "鼠标录制"
            }
            .into(),
            hot,
            on: false,
            rows,
            track,
            mute_track: false,
            loop_all: false,
            loop_gap_ms: 0,
        },
    );
    d.save(path)?;
    e.desk = d;
    Ok(())
}
pub fn run(path: PathBuf, desk: Desk, dry: bool, tray_only: bool, bench: bool) -> Result<()> {
    unsafe {
        let name = if dry { "D4HelperDryResident4" } else { CLASS };
        let existing = FindWindowW(w(name).as_ptr(), null());
        if !existing.is_null() {
            signal(existing as usize, OPEN);
            return Ok(());
        }
        let _instance = CreateMutexW(
            null(),
            0,
            w(if dry {
                "Local\\D4HelperDryResident4"
            } else {
                "Global\\D4HelperSingleInstance"
            })
            .as_ptr(),
        );
        if _instance.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return Err("已有助手在运行。请从托盘退出旧版后再启动，避免同时发送按键。".into());
        }
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let h = make_window(name, Some(window), false);
        if h.is_null() {
            return Err("无法创建消息窗口".into());
        }
        let overlay = make_window("D4RustOverlay4", Some(paint), true);
        let mut icon = LoadIconW(GetModuleHandleW(null()), 1 as _);
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION)
        }
        let mut tray = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: icon,
            ..Default::default()
        };
        let tip = w("D4 Helper · 双击打开，右键停止或退出");
        tray.szTip[..tip.len()].copy_from_slice(&tip);
        TASKBAR.set(RegisterWindowMessageW(w("TaskbarCreated").as_ptr()));
        let event = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(focus),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        if event.is_null() {
            return Err("无法监测前台窗口，已停止".into());
        }
        let mut timer = CreateWaitableTimerExW(
            null(),
            null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS,
        );
        if timer.is_null() {
            timer = CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS)
        }
        if timer.is_null() {
            return Err("无法创建调度计时器".into());
        }
        if Shell_NotifyIconW(NIM_ADD, &tray) == 0 {
            return Err("无法添加托盘图标，未启动快捷键".into());
        }
        let mut e = Engine::new(desk);
        let mut drv = Driver {
            dry,
            ..Default::default()
        };
        let mut watch = Watch::default();
        let mut child = None;
        let origin = Instant::now();
        let now = || origin.elapsed().as_millis() as u64;
        let mut dirty = true;
        let mut failed = false;
        let mut config_error = false;
        let mut release_due = None;
        let mut revision = 0usize;
        if tray_only && !dry {
            crate::update::tray_check();
        }
        if !tray_only {
            queue(OPEN, 0, 0)
        }
        if bench {
            e.focus(true);
            if let Some(b) = e.desk.current().binds.first() {
                e.trigger(b.hot, 0)
            }
        } else {
            queue(FOCUS, 0, 0)
        }
        'run: loop {
            let mut msg = MSG::default();
            for _ in 0..256 {
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if msg.message == WM_QUIT {
                    break 'run;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let mut click_point = None;
            while let Some((op, a, b, when)) = QUEUE.with_borrow_mut(VecDeque::pop_front) {
                // Use the hook arrival time, even when inputs were drained in one batch.
                let event_ms = || when.saturating_duration_since(origin).as_millis() as u64;
                match op {
                    QUIT => break 'run,
                    REICON => {
                        Shell_NotifyIconW(NIM_ADD, &tray);
                    }
                    OPEN | MENU | STOP => {
                        watch.stop(&mut e, &mut drv);
                        dirty = true;
                        if op == OPEN {
                            editor(&mut child, h, &path, dry)
                        }
                        if op == MENU {
                            menu(h)
                        }
                    }
                    LOAD => {
                        match Desk::read(&path) {
                            Ok(d) => {
                                watch.stop(&mut e, &mut drv);
                                e.desk = d;
                                revision += 1;
                                config_error = false;
                                failed = false;
                            }
                            Err(_) => config_error = true,
                        }
                        watch.attach(&mut e, &mut drv);
                        dirty = true
                    }
                    FOCUS if !bench => {
                        if !e.focused
                            || a != watch.target as usize
                            || GetForegroundWindow() != watch.target
                        {
                            watch.rec = None;
                            watch.sync(&mut e, &mut drv, now());
                            failed = false;
                            dirty = true;
                        }
                    }
                    CLICK_POINT => {
                        click_point = Some(POINT {
                            x: a as i32,
                            y: b as i32,
                        })
                    }
                    MOTION if !watch.target.is_null() && watch.target == GetForegroundWindow() => {
                        if let Some(r) = &mut watch.rec
                            && e.desk.pointer == PointerMode::Path
                        {
                            record_point(
                                watch.target,
                                POINT {
                                    x: a as i32,
                                    y: b as i32,
                                },
                                r,
                                event_ms(),
                                false,
                            );
                        }
                    }
                    WM_INPUT | BACKGROUND_INPUT if !watch.target.is_null() => {
                        let point = click_point.take();
                        let k = a as u16;
                        let down = b != 0;
                        let in_game =
                            op == WM_INPUT && e.focused && watch.target == GetForegroundWindow();
                        let lock_key = k != 0 && k == e.desk.window_lock;
                        if !in_game
                            && (watch.lock.is_none() || !(lock_key || k == e.desk.emergency))
                        {
                            continue;
                        }
                        let first = k >= UP || e.edge(k, down);
                        let t = if watch.rec.is_some() || k == e.desk.record {
                            event_ms()
                        } else {
                            now()
                        };
                        if down && !first && k != e.desk.emergency {
                            continue;
                        }
                        if k == e.desk.emergency && down {
                            watch.stop(&mut e, &mut drv);
                            dirty = true
                        } else if config_error || watch.hook_error || drv.releasing {
                            continue;
                        } else if lock_key && watch.rec.is_none() {
                            if first {
                                if !in_game {
                                    watch.stop(&mut e, &mut drv);
                                } else if watch.lock.is_some() {
                                    watch.lock = None;
                                } else {
                                    let pid = window_pid(watch.target);
                                    if pid != 0 {
                                        watch.lock = Some(WindowLock::new(pid));
                                    }
                                }
                                dirty = true;
                            }
                        } else if k == e.desk.record {
                            if first {
                                if let Some(r) = watch.rec.take() {
                                    failed = finish_recording(&mut e, r, t, &path, watch.target)
                                        .is_err();
                                    revision += 1
                                } else {
                                    watch.stop(&mut e, &mut drv);
                                    LAST_SAMPLE.set(None);
                                    TRAILING_MOVE.set(None);
                                    watch.rec = Some(Recording::new(t))
                                }
                                dirty = true
                            }
                        } else if let Some(r) = &mut watch.rec {
                            if e.desk.pointer != PointerMode::Buttons
                                && let Some(pt) = point
                                && !record_point(watch.target, pt, r, t, true)
                            {
                                // Never turn an off-window click into a click at the preceding position.
                                watch.rec = None;
                                dirty = true;
                                continue;
                            }
                            r.input(k, down, t)
                        } else if first
                            && e.desk
                                .current()
                                .binds
                                .iter()
                                .any(|binding| binding.on && binding.hot == k)
                        {
                            failed = false;
                            e.trigger(k, t);
                            dirty = true;
                        }
                    }
                    _ => (),
                }
            }
            let t = now();
            if !watch.target.is_null()
                && (if e.focused {
                    GetForegroundWindow() != watch.target
                } else {
                    watch
                        .lock
                        .as_ref()
                        .and_then(|lock| lock.retry)
                        .is_none_or(|due| t >= due)
                })
            {
                watch.sync(&mut e, &mut drv, t);
                dirty = true;
            }
            if watch
                .rec
                .as_ref()
                .is_some_and(|r| r.full() || t >= r.start + e.desk.limit as u64 * 1000)
            {
                failed =
                    finish_recording(&mut e, watch.rec.take().unwrap(), t, &path, watch.target)
                        .is_err();
                revision += 1;
                dirty = true
            }
            if dirty && !watch.target.is_null() {
                let want_mouse = watch.rec.is_some()
                    || e.desk.emergency <= 6
                    || e.desk.record <= 6
                    || (4..=6).contains(&e.desk.window_lock)
                    || e.desk.current().binds.iter().any(|b| b.on && b.hot <= 6);
                if want_mouse && watch.hooks[1].is_null() {
                    watch.hooks[1] =
                        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), GetModuleHandleW(null()), 0);
                    watch.hook_error = watch.hooks[1].is_null();
                    if watch.hook_error {
                        watch.stop(&mut e, &mut drv);
                    }
                } else if !want_mouse && !watch.hooks[1].is_null() {
                    UnhookWindowsHookEx(watch.hooks[1]);
                    watch.hooks[1] = null_mut()
                }
            }
            let count = e.active().count();
            if e.next().is_some_and(|time| time <= t) {
                e.advance(t)
            }
            dirty |= count != e.active().count();
            if !drv.flush(&mut e, watch.target) {
                // Losing focus between scheduling and SendInput is a normal transition.
                if GetForegroundWindow() != watch.target {
                    watch.sync(&mut e, &mut drv, now());
                } else {
                    watch.stop(&mut e, &mut drv);
                    failed = true;
                }
                dirty = true
            }
            if drv.releasing && release_due.is_some_and(|due| t >= due) {
                drv.release();
                release_due = None;
                dirty = true;
            }
            if !drv.releasing {
                release_due = None;
            } else if release_due.is_none() {
                release_due = Some(t + 100);
            }
            if dirty {
                TRACE.set(watch.rec.is_some() && e.desk.pointer == PointerMode::Path);
                if !TRACE.get() {
                    TRAILING_MOVE.set(None);
                }
                draw(
                    overlay,
                    watch.target,
                    &e,
                    watch.rec.is_some(),
                    watch.lock.is_some(),
                );
                let error = config_error || failed || watch.hook_error || drv.releasing;
                STATE.set(
                    1 | ((watch.lock.is_some() as usize) << 1)
                        | ((error as usize) << 2)
                        | ((watch.rec.is_some() as usize) << 3)
                        | (revision << 4),
                );
                dirty = false
            }
            if QUEUE.with_borrow(|q| !q.is_empty()) {
                continue;
            }
            let due = [
                watch
                    .rec
                    .as_ref()
                    .map(|r| r.start + e.desk.limit as u64 * 1000),
                e.next(),
                watch.lock.as_ref().and_then(|lock| lock.retry),
                release_due,
            ]
            .into_iter()
            .flatten()
            .min();
            let wait = if let Some(due) = due {
                let ns = (due as i128 * 10000 - origin.elapsed().as_nanos() as i128 / 100).max(1);
                let when = -(ns as i64);
                if SetWaitableTimer(timer, &when, 0, None, null(), 0) == 0 {
                    break;
                }
                1
            } else {
                0
            };
            if MsgWaitForMultipleObjectsEx(wait, &timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
                == WAIT_FAILED
            {
                break;
            }
        }
        if let Some(c) = child.as_mut()
            && matches!(c.try_wait(), Ok(None))
        {
            EnumWindows(Some(close_editor), c.id() as isize);
        }
        watch.stop(&mut e, &mut drv);
        remove_hooks(&mut watch.hooks);
        UnhookWinEvent(event);
        Shell_NotifyIconW(NIM_DELETE, &tray);
        DestroyWindow(overlay);
        DestroyWindow(h);
        CloseHandle(timer);
        CloseHandle(_instance);
        Ok(())
    }
}
// Never close another installation. Wait until hooks, pressed keys and the
// single-instance mutex have actually been released before replacing the EXE.
pub fn stop_for_install(hwnd: usize) -> Result<()> {
    unsafe {
        let h = FindWindowW(w(CLASS).as_ptr(), null());
        if h.is_null() || h as usize != hwnd || status(hwnd) & (2 | 8) != 0 {
            return Err("请先结束录制并解锁游戏窗口。".into());
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if handle.is_null() {
            return Err("无法确认托盘进程，请重启助手。".into());
        }
        let mut path = [0u16; 2048];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut len) != 0
            && same_exe(&path[..len as usize])
            && signal(hwnd, QUIT)
            && WaitForSingleObject(handle, 6000) == WAIT_OBJECT_0;
        CloseHandle(handle);
        if !ok {
            return Err("助手未能正常退出，已取消更新。".into());
        }
    }
    Ok(())
}
fn same_exe(path: &[u16]) -> bool {
    let found = PathBuf::from(String::from_utf16_lossy(path)).canonicalize();
    let current = std::env::current_exe().and_then(|p| p.canonicalize());
    matches!((found,current),(Ok(a),Ok(b)) if a==b)
}
pub fn stop_replacement(pid: u32) {
    unsafe {
        let h = FindWindowW(w(CLASS).as_ptr(), null());
        if !h.is_null() && window_pid(h) == pid {
            let _ = stop_for_install(h as usize);
        }
    }
}
/// Only ask a resident instance running this exact executable to exit.
pub fn quit_for_update() -> Result<()> {
    unsafe {
        for class in [CLASS, "D4HelperDryResident4"] {
            let h = FindWindowW(w(class).as_ptr(), null());
            if h.is_null() {
                continue;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if proc.is_null() {
                continue;
            }
            let mut path = [0u16; 2048];
            let mut size = path.len() as u32;
            let ok = QueryFullProcessImageNameW(proc, 0, path.as_mut_ptr(), &mut size);
            CloseHandle(proc);
            if ok != 0 && same_exe(&path[..size as usize]) {
                signal(h as usize, QUIT);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_background_exit_controls_can_enter_the_queue() {
        WATCHED.set((null_mut(), [122, 19]));
        for k in [112, 123, 5, 65, 122, 19] {
            queue_input(k, true, None);
        }
        let got =
            QUEUE.with_borrow_mut(|q| q.drain(..).map(|(op, k, _, _)| (op, k)).collect::<Vec<_>>());
        assert_eq!(got, [(BACKGROUND_INPUT, 122), (BACKGROUND_INPUT, 19)]);
        WATCHED.set((null_mut(), [0; 2]));
    }
    #[test]
    fn window_lock_retries_only_during_loss_and_expires() {
        let mut lock = WindowLock::new(7);
        assert_eq!(lock.check(7, true, 0), LockAction::Ready(0));
        assert_eq!(lock.retry, None);
        assert_eq!(lock.check(7, false, 100), LockAction::Request);
        assert_eq!(lock.check(7, false, 101), LockAction::Wait);
        assert_eq!(lock.check(7, false, 300), LockAction::Request);
        assert_eq!(lock.check(7, true, 315), LockAction::Ready(215));
        assert_eq!(lock.retry, None);
        assert_eq!(lock.check(7, false, 400), LockAction::Request);
        assert_eq!(lock.check(7, false, 2390), LockAction::Request);
        assert_eq!(lock.retry, Some(2400));
        assert_eq!(lock.check(7, true, 2400), LockAction::Cancel);
        assert_eq!(WindowLock::new(7).check(8, true, 0), LockAction::Cancel);
        assert_eq!(WindowLock::new(7).check(0, false, 0), LockAction::Cancel);
    }
    #[test]
    fn emergency_while_recovering_cancels_the_lock_and_all_output() {
        let mut watch = Watch {
            lock: Some(WindowLock::new(7)),
            ..Default::default()
        };
        let mut driver = Driver {
            dry: true,
            ..Default::default()
        };
        let mut d = Desk::default();
        d.plans[0].binds.push(Bind::preset(1, 112));
        let mut e = Engine::new(d);
        e.focus(true);
        e.trigger(112, 0);
        assert!(driver.flush(&mut e, null_mut()));
        e.suspend();
        driver.release();
        assert_eq!(driver.held, [0; 4]);
        let count = SIMULATED.get();
        watch.stop(&mut e, &mut driver);
        assert!(watch.lock.is_none() && !e.running() && e.output.is_empty());
        e.focus(true);
        assert!(driver.flush(&mut e, null_mut()));
        assert_eq!(SIMULATED.get(), count);
        e.trigger(112, 10);
        assert!(e.running());
        watch.stop(&mut e, &mut driver);
        assert!(driver.flush(&mut e, null_mut()));
        assert_eq!(SIMULATED.get(), count, "discard unsent key on stop");
    }
    #[test]
    fn dry_driver_release() {
        let mut driver = Driver {
            dry: true,
            ..Default::default()
        };
        let mut d = Desk::default();
        d.plans[0].binds.push(Bind::preset(1, 112));
        let mut e = Engine::new(d);
        e.focus(true);
        e.trigger(112, 0);
        assert!(driver.flush(&mut e, null_mut()));
        assert_eq!(driver.held[0], 4);
        e.focus(false);
        assert!(driver.flush(&mut e, null_mut()));
        assert_eq!(driver.held, [0; 4]);
    }
    #[test]
    fn motion_samples_keep_flick_end_and_timestamps_across_a_pause() {
        let start = Instant::now();
        LAST_SAMPLE.set(None);
        for ms in [0, 3, 6, 120, 132, 136, 141] {
            sample_motion(
                POINT { x: ms, y: -ms },
                ms as u32,
                start + std::time::Duration::from_millis(ms as u64),
            );
        }
        flush_motion();
        let samples = QUEUE.with_borrow_mut(|q| q.drain(..).collect::<Vec<_>>());
        assert_eq!(samples.len(), 5);
        for ((op, x, y, when), stamp) in samples.into_iter().zip([0, 6, 120, 136, 141]) {
            assert_eq!((op, x, y), (MOTION, stamp, -(stamp as isize)));
            assert_eq!((when - start).as_millis(), stamp as u128);
        }
        LAST_SAMPLE.set(None);
    }
    #[test]
    fn frame_detector_rejects_flat_gray_and_accepts_real_contrast() {
        let gray = vec![128u8; 320 * 180 * 4];
        assert!(!frame_is_informative(&gray));
        let mut colored = vec![0u8; 320 * 180 * 4];
        colored[0..4].copy_from_slice(&[0, 0, 255, 0]);
        assert!(frame_is_informative(&colored));
    }
    #[test]
    fn capture_reads_test_surface_colors_and_rejects_black_frames() {
        unsafe {
            let src = CreateCompatibleDC(null_mut());
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = 320;
            info.bmiHeader.biHeight = -180;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(src, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(src, bitmap);
            assert!(!old.is_null());
            PatBlt(src, 0, 0, 320, 180, BLACKNESS);
            assert!(copy_frame(src, 320, 180).is_err());
            for y in 10..40 {
                for x in 7..40 {
                    SetPixel(src, x, y, 0x000000FF);
                }
            }
            let frame = copy_frame(src, 320, 180).unwrap();
            SelectObject(src, old);
            DeleteObject(bitmap);
            DeleteDC(src);
            assert_eq!(frame.size, [320, 180]);
            assert_eq!(frame[(7, 11)], eframe::egui::Color32::RED);
            assert_eq!(frame[(7, 168)], eframe::egui::Color32::BLACK);
        }
    }
    #[test]
    fn client_relative_coordinates_and_virtual_desktop() {
        assert_eq!(normalize_axis(-1, 1920), None);
        assert_eq!(normalize_axis(1920, 1920), None);
        assert_eq!(normalize_axis(0, 0), None);
        for width in [720, 1920, 2560, 3840] {
            for px in [0, 1, width / 2, width - 1] {
                assert_eq!(client_axis(normalize_axis(px, width).unwrap(), width), px);
            }
        }
        assert_eq!(client_axis(normalize_axis(500, 1001).unwrap(), 2001), 1000);
        assert_eq!(desktop_axis(-1921, -1920, 3840), None);
        assert_eq!(desktop_axis(1920, -1920, 3840), None);
        for x in [-1920, -100, 0, 1919] {
            let dx = desktop_axis(x, -1920, 3840).unwrap();
            assert_eq!(dx * 3840 / 65536 - 1920, x);
        }
        unsafe {
            assert!(move_input(null_mut(), CursorPoint { at: 0, x: 0, y: 0 }).is_none());
        }
    }
    #[test]
    fn save_path_only_and_dry_replay() {
        let root = std::path::Path::new("target/verification/recorder");
        std::fs::create_dir_all(root).unwrap();
        let path = root.join("saved-path.json");
        let mut desk = Desk::default();
        desk.plans[0].binds.push(Bind::preset(0, 112));
        desk.save(&path).unwrap();
        let mut engine = Engine::new(desk);
        let mut r = Recording::new(1000);
        r.position(0, 0, 1010, false);
        r.position(65535, 65535, 1030, false);
        finish_recording(&mut engine, r, 1040, &path, null_mut()).unwrap();
        let desk = Desk::read(&path).unwrap();
        let b = &desk.current().binds[0];
        assert!(!b.on && b.rows.is_empty());
        assert_eq!(b.track[1].at, 20);
        assert_eq!(desk, engine.desk);
        engine.desk.plans[0].binds[0].on = true;
        engine.focus(true);
        let mut driver = Driver {
            dry: true,
            ..Default::default()
        };
        let before = SIMULATED.get();
        engine.trigger(b.hot, 0);
        assert!(driver.flush(&mut engine, null_mut()));
        engine.advance(20);
        assert!(driver.flush(&mut engine, null_mut()));
        assert!(!engine.running());
        assert_eq!(SIMULATED.get() - before, 2);
    }
    #[test]
    fn windows_encoding() {
        unsafe {
            assert_eq!(input(2, true).Anonymous.mi.dwFlags, MOUSEEVENTF_RIGHTDOWN);
            assert_eq!(input(2, false).Anonymous.mi.dwFlags, MOUSEEVENTF_RIGHTUP);
            assert_eq!(input(65, false).Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
            assert_eq!(input(DOWN, true).Anonymous.mi.mouseData as i32, -120);
            assert_eq!(
                input(WHEEL_LEFT, true).Anonymous.mi.dwFlags,
                MOUSEEVENTF_HWHEEL
            );
            assert_eq!(input(WHEEL_LEFT, true).Anonymous.mi.mouseData as i32, -120);
            assert_eq!(input(WHEEL_RIGHT, true).Anonymous.mi.mouseData, 120);
        }
    }
    #[test]
    fn match_target() {
        let mut p = Plan::new("demo");
        assert!(p.matches("DIABLO IV.EXE", "X"));
        assert!(!p.matches("other.exe", "Diablo IV"));
        p.title = "Diablo".into();
        assert!(!p.matches("Diablo IV.exe", "other"));
        assert!(p.matches("Diablo IV.exe", "diablo IV"))
    }
}
