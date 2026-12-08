//! Pure-Rust Native Windows Desktop Workbench Host for Photon-EDA (Phase 3).
//!
//! Hosts `UnifiedWorkbench` (HDL + Photonic + Physical Layout + Electro-Photonic Bridge)
//! inside a single Win32 desktop window using direct `user32.dll` + `gdi32.dll` FFI
//! (`StretchDIBits` blitting `PixelBuffer`) with zero external GUI crate dependencies.

#![allow(non_snake_case, non_camel_case_types, unsafe_op_in_unsafe_fn, dead_code)]

use crate::workbench::UnifiedWorkbench;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

type HWND = *mut c_void;
type HDC = *mut c_void;
type HBRUSH = *mut c_void;
type HFONT = *mut c_void;
type HMENU = *mut c_void;
type HINSTANCE = *mut c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type BOOL = i32;
type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_BORDER: u32 = 0x0080_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_READONLY: u32 = 0x0800;
const BS_PUSHBUTTON: u32 = 0x0000_0000;
const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_KEYDOWN: u32 = 0x0100;
const WM_TIMER: u32 = 0x0113;
const WM_SETTEXT: u32 = 0x000C;
const WM_GETTEXT: u32 = 0x000D;
const WM_GETTEXTLENGTH: u32 = 0x000E;
const VK_RETURN: usize = 0x0D;
const VK_SPACE: usize = 0x20;
const TIMER_ID_PLAY: usize = 1;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;
const SW_SHOW: i32 = 5;

const CMD_VIEW_COMPOSITE: usize = 2001;
const CMD_VIEW_HDL: usize = 2002;
const CMD_VIEW_PHOTONIC: usize = 2003;
const CMD_VIEW_PHYSICAL: usize = 2004;
const CMD_STEP: usize = 2005;
const CMD_RUN_10NS: usize = 2006;
const CMD_VERIFY_MZI: usize = 2007;
const CMD_VERIFY_QPU: usize = 2008;
const CMD_DRC: usize = 2009;
const CMD_TAB_SPECTRUM: usize = 2010;
const CMD_TAB_MODE: usize = 2011;
const CMD_TAB_HOM: usize = 2012;
const CMD_PLAY_PAUSE: usize = 2013;
const CMD_RESET: usize = 2014;
const CMD_DAC_MINUS: usize = 2015;
const CMD_DAC_PLUS: usize = 2016;
const CMD_THERMAL: usize = 2017;
const CMD_SIGNOFF: usize = 2018;
const CMD_VIEW_RESEARCH: usize = 2019;
const CMD_EXEC_INPUT: usize = 2020;

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Default)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wParam: WPARAM,
    lParam: LPARAM,
    time: u32,
    pt: POINT,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: u32,
    style: u32,
    lpfnWndProc: Option<WNDPROC>,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: *mut c_void,
    hCursor: *mut c_void,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: *mut c_void,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: BOOL,
    rcPaint: RECT,
    fRestore: BOOL,
    fIncUpdate: BOOL,
    rgbReserved: [u8; 32],
}

#[repr(C)]
struct BITMAPINFOHEADER {
    biSize: u32,
    biWidth: i32,
    biHeight: i32,
    biPlanes: u16,
    biBitCount: u16,
    biCompression: u32,
    biSizeImage: u32,
    biXPelsPerMeter: i32,
    biYPelsPerMeter: i32,
    biClrUsed: u32,
    biClrImportant: u32,
}

#[repr(C)]
struct BITMAPINFO {
    bmiHeader: BITMAPINFOHEADER,
    bmiColors: [u32; 1],
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn DefWindowProcW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn MoveWindow(hWnd: HWND, X: i32, Y: i32, nWidth: i32, nHeight: i32, bRepaint: BOOL) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn SendMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> *mut c_void;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: u32, lpTimerFunc: *const c_void) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: u32,
        bUnderline: u32,
        bStrikeOut: u32,
        iCharSet: u32,
        iOutPrecision: u32,
        iClipPrecision: u32,
        iQuality: u32,
        iPitchAndFamily: u32,
        pszFaceName: *const u16,
    ) -> HFONT;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn SetBkColor(hdc: HDC, color: u32) -> u32;
    fn StretchDIBits(
        hdc: HDC,
        xDest: i32,
        yDest: i32,
        DestWidth: i32,
        DestHeight: i32,
        xSrc: i32,
        ySrc: i32,
        SrcWidth: i32,
        SrcHeight: i32,
        lpBits: *const c_void,
        lpbmi: *const BITMAPINFO,
        iUsage: u32,
        rop: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

struct HostState {
    workbench: UnifiedWorkbench,
    logs: Vec<String>,
    is_playing: bool,
    hwnd_main: HWND,
    hwnd_canvas: HWND,
    hwnd_log: HWND,
    hwnd_input: HWND,
    hwnd_exec: HWND,
    hfont_ui: HFONT,
    dark_brush: HBRUSH,
}

// SAFETY: HostState is only accessed through the Mutex guarded on the Win32 GUI thread.
unsafe impl Send for HostState {}
// SAFETY: HostState is only accessed through the Mutex guarded on the Win32 GUI thread.
unsafe impl Sync for HostState {}

static HOST_STATE: OnceLock<Arc<Mutex<HostState>>> = OnceLock::new();

fn state_arc() -> Arc<Mutex<HostState>> {
    HOST_STATE.get().expect("host state initialized").clone()
}

/// Launches the native Windows Photon-EDA Unified Desktop Workbench.
pub fn launch_gui(mut workbench: UnifiedWorkbench) {
    // SAFETY: Standard Win32 application lifecycle on the main thread.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let initial_status = workbench.execute_command("status");

        let st = Arc::new(Mutex::new(HostState {
            workbench,
            logs: vec![
                "Photon-EDA Unified Desktop Workbench v0.2.0 (Phase 5 Interactive Cockpit)".into(),
                initial_status,
                "Tip: Hover/click any panel (HDL reg, waveform, MZI cell), scroll wheel to tune DAC, press Enter to run.".into(),
            ],
            is_playing: false,
            hwnd_main: std::ptr::null_mut(),
            hwnd_canvas: std::ptr::null_mut(),
            hwnd_log: std::ptr::null_mut(),
            hwnd_input: std::ptr::null_mut(),
            hwnd_exec: std::ptr::null_mut(),
            hfont_ui: CreateFontW(
                15,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                to_wide("Consolas").as_ptr(),
            ),
            dark_brush: CreateSolidBrush(rgb(13, 17, 26)), // #0D111A obsidian input well
        }));
        let _ = HOST_STATE.set(st.clone());

        let arrow = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        let hand = LoadCursorW(std::ptr::null_mut(), IDC_HAND);

        let main_cls = to_wide("PhotonEdaUnifiedMain");
        let wc_main = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0x0003,
            lpfnWndProc: Some(main_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: arrow,
            hbrBackground: CreateSolidBrush(rgb(17, 22, 34)), // #111622 obsidian panel
            lpszMenuName: std::ptr::null(),
            lpszClassName: main_cls.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        RegisterClassExW(&wc_main);

        let canvas_cls = to_wide("PhotonEdaUnifiedCanvas");
        let wc_canvas = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0x0003,
            lpfnWndProc: Some(canvas_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: hand,
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: canvas_cls.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        RegisterClassExW(&wc_canvas);

        let title = to_wide("Photon-EDA Unified Workbench [HDL + Photonic Quantum + Physical PDK]");
        let hwnd = CreateWindowExW(
            0,
            main_cls.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN,
            60,
            40,
            1320,
            840,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            eprintln!("Failed to create Photon-EDA GUI window.");
            return;
        }
        st.lock().unwrap_or_else(|e| e.into_inner()).hwnd_main = hwnd;

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN {
                let hinput = st.lock().unwrap_or_else(|e| e.into_inner()).hwnd_input;
                if msg.wParam == VK_RETURN && msg.hwnd == hinput {
                    let cmd = read_input_box();
                    if !cmd.trim().is_empty() {
                        run_gui_command(&cmd);
                    }
                    continue;
                } else if msg.wParam == VK_SPACE && msg.hwnd != hinput {
                    run_gui_command("step");
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let instance = GetModuleHandleW(std::ptr::null());
            let buttons: [(&str, usize); 18] = [
                ("Composite", CMD_VIEW_COMPOSITE),
                ("HDL Sim", CMD_VIEW_HDL),
                ("Photonic", CMD_VIEW_PHOTONIC),
                ("Physical", CMD_VIEW_PHYSICAL),
                ("Research", CMD_VIEW_RESEARCH),
                ("Step", CMD_STEP),
                ("Run 10ns", CMD_RUN_10NS),
                ("Play/Pause", CMD_PLAY_PAUSE),
                ("Reset", CMD_RESET),
                ("DAC -", CMD_DAC_MINUS),
                ("DAC +", CMD_DAC_PLUS),
                ("Verify MZI", CMD_VERIFY_MZI),
                ("Verify QPU", CMD_VERIFY_QPU),
                ("Thermal", CMD_THERMAL),
                ("DRC", CMD_DRC),
                ("Signoff", CMD_SIGNOFF),
                ("Spectrum", CMD_TAB_SPECTRUM),
                ("HOM Dip", CMD_TAB_HOM),
            ];
            let btn_cls = to_wide("BUTTON");
            let mut bx = 8;
            let font = state_arc().lock().unwrap_or_else(|e| e.into_inner()).hfont_ui;
            for (label, id) in buttons {
                let bw = 68;
                let hb = CreateWindowExW(
                    0,
                    btn_cls.as_ptr(),
                    to_wide(label).as_ptr(),
                    WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON,
                    bx,
                    6,
                    bw,
                    28,
                    hwnd,
                    id as HMENU,
                    instance,
                    std::ptr::null_mut(),
                );
                SendMessageW(hb, WM_SETFONT, font as WPARAM, 1);
                bx += bw + 4;
            }

            let canvas_cls = to_wide("PhotonEdaUnifiedCanvas");
            let hcanvas = CreateWindowExW(
                0,
                canvas_cls.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                8,
                40,
                1280,
                560,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            let edit_cls = to_wide("EDIT");
            let hlog = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                8,
                608,
                1280,
                130,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );
            SendMessageW(hlog, WM_SETFONT, font as WPARAM, 1);

            let hinput = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                to_wide("verify_qpu qft4").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL,
                8,
                744,
                1140,
                28,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );
            SendMessageW(hinput, WM_SETFONT, font as WPARAM, 1);

            let hexec = CreateWindowExW(
                0,
                btn_cls.as_ptr(),
                to_wide("Execute").as_ptr(),
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON,
                1156,
                744,
                130,
                28,
                hwnd,
                CMD_EXEC_INPUT as HMENU,
                instance,
                std::ptr::null_mut(),
            );
            SendMessageW(hexec, WM_SETFONT, font as WPARAM, 1);

            {
                let arc = state_arc();
                let mut st = arc.lock().unwrap_or_else(|e| e.into_inner());
                st.hwnd_canvas = hcanvas;
                st.hwnd_log = hlog;
                st.hwnd_input = hinput;
                st.hwnd_exec = hexec;
            }
            refresh_log_box();
            0
        }
        WM_SIZE => {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let w = (r.right - r.left).max(400);
            let h = (r.bottom - r.top).max(360);
            let (hcanvas, hlog, hinput, hexec) = {
                let arc = state_arc();
                let st = arc.lock().unwrap_or_else(|e| e.into_inner());
                (st.hwnd_canvas, st.hwnd_log, st.hwnd_input, st.hwnd_exec)
            };
            let log_h = 130;
            let cmd_h = 28;
            let canvas_h = (h - 40 - log_h - cmd_h - 24).max(160);
            MoveWindow(hcanvas, 8, 40, w - 16, canvas_h, 1);
            MoveWindow(hlog, 8, 40 + canvas_h + 6, w - 16, log_h, 1);
            MoveWindow(hinput, 8, 40 + canvas_h + 6 + log_h + 6, w - 156, cmd_h, 1);
            MoveWindow(hexec, w - 140, 40 + canvas_h + 6 + log_h + 6, 132, cmd_h, 1);
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, rgb(237, 242, 247)); // #EDF2F7 text/primary
            SetBkColor(hdc, rgb(13, 17, 26)); // #0D111A input well
            state_arc().lock().unwrap_or_else(|e| e.into_inner()).dark_brush as LRESULT
        }
        WM_COMMAND => {
            let cmd_id = wparam & 0xFFFF;
            if cmd_id == CMD_PLAY_PAUSE {
                let now_playing = {
                    let arc = state_arc();
                    let mut st = arc.lock().unwrap_or_else(|e| e.into_inner());
                    let playing = !st.is_playing;
                    st.is_playing = playing;
                    st.logs.push(if playing {
                        "[gui] Live auto-clock STARTED (100ms ticks)".into()
                    } else {
                        "[gui] Live auto-clock PAUSED".into()
                    });
                    playing
                };
                if now_playing {
                    SetTimer(hwnd, TIMER_ID_PLAY, 100, std::ptr::null());
                } else {
                    KillTimer(hwnd, TIMER_ID_PLAY);
                }
                refresh_log_box();
                return 0;
            }
            let cmd_str = match cmd_id {
                CMD_VIEW_COMPOSITE => Some("view composite".to_string()),
                CMD_VIEW_HDL => Some("view hdl".to_string()),
                CMD_VIEW_PHOTONIC => Some("view photonic".to_string()),
                CMD_VIEW_PHYSICAL => Some("view physical".to_string()),
                CMD_VIEW_RESEARCH => Some("view research".to_string()),
                CMD_STEP => Some("step".to_string()),
                CMD_RUN_10NS => Some("run 10ns".to_string()),
                CMD_RESET => Some("reset".to_string()),
                CMD_DAC_MINUS => Some("tune -256".to_string()),
                CMD_DAC_PLUS => Some("tune 256".to_string()),
                CMD_VERIFY_MZI => Some("verify_closed_loop".to_string()),
                CMD_VERIFY_QPU => Some("verify_qpu qft4".to_string()),
                CMD_THERMAL => Some("thermal on".to_string()),
                CMD_DRC => Some("drc".to_string()),
                CMD_SIGNOFF => Some("signoff qft4".to_string()),
                CMD_TAB_SPECTRUM => Some("tab spectrum".to_string()),
                CMD_TAB_MODE => Some("tab mode".to_string()),
                CMD_TAB_HOM => Some("tab hom".to_string()),
                CMD_EXEC_INPUT => Some(read_input_box()),
                _ => None,
            };
            if let Some(cmd) = cmd_str {
                if !cmd.trim().is_empty() {
                    run_gui_command(&cmd);
                }
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ID_PLAY {
                run_gui_command("step");
            }
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ID_PLAY);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn canvas_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect);
            let w = (rect.right - rect.left).max(1) as usize;
            let h = (rect.bottom - rect.top).max(1) as usize;

            let buf = {
                let arc = state_arc();
                let st = arc.lock().unwrap_or_else(|e| e.into_inner());
                st.workbench.render_active_view(w, h)
            };

            // Convert PixelBuffer Rgba -> 32-bit BGRA top-down DIB
            let mut bgra = Vec::with_capacity(buf.pixels.len() * 4);
            for px in &buf.pixels {
                bgra.push(px.b);
                bgra.push(px.g);
                bgra.push(px.r);
                bgra.push(px.a);
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: buf.width as i32,
                    biHeight: -(buf.height as i32), // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: 0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [0],
            };

            StretchDIBits(
                hdc,
                0,
                0,
                w as i32,
                h as i32,
                0,
                0,
                buf.width as i32,
                buf.height as i32,
                bgra.as_ptr() as *const c_void,
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );

            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect);
            let w = (rect.right - rect.left).max(1) as usize;
            let h = (rect.bottom - rect.top).max(1) as usize;
            if x >= 0 && y >= 0 {
                let changed = {
                    let arc = state_arc();
                    let mut st = arc.lock().unwrap_or_else(|e| e.into_inner());
                    let prev = st.workbench.hovered_info.clone();
                    let next = st.workbench.handle_canvas_hover(x as usize, y as usize, w, h);
                    prev != next
                };
                if changed {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            let wheel_delta = ((wparam >> 16) as i16) as i32;
            let key_flags = wparam & 0xFFFF;
            let step_lsb = if (key_flags & 0x04) != 0 { 32 } else { 256 };
            let delta = if wheel_delta >= 0 { step_lsb } else { -step_lsb };
            run_gui_command(&format!("tune {delta}"));
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect);
            let w = (rect.right - rect.left).max(1) as usize;
            let h = (rect.bottom - rect.top).max(1) as usize;

            let click_msg = if x >= 0 && y >= 0 {
                let arc = state_arc();
                let mut st = arc.lock().unwrap_or_else(|e| e.into_inner());
                st.workbench.handle_canvas_click(x as usize, y as usize, w, h)
            } else {
                None
            };
            if let Some(msg_txt) = click_msg {
                {
                    let arc = state_arc();
                    let mut st = arc.lock().unwrap_or_else(|e| e.into_inner());
                    st.logs.push(msg_txt);
                }
                refresh_log_box();
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn read_input_box() -> String {
    let hinput = state_arc().lock().unwrap_or_else(|e| e.into_inner()).hwnd_input;
    let len = SendMessageW(hinput, WM_GETTEXTLENGTH, 0, 0) as usize;
    let mut buf = vec![0u16; len + 1];
    SendMessageW(hinput, WM_GETTEXT, (len + 1) as WPARAM, buf.as_mut_ptr() as LPARAM);
    String::from_utf16_lossy(&buf[..len])
}

unsafe fn run_gui_command(cmd: &str) {
    let hcanvas = {
        let arc = state_arc();
        let mut st = arc.lock().unwrap_or_else(|e| e.into_inner());
        let out = st.workbench.execute_command(cmd);
        st.logs.push(format!("> {cmd}"));
        for line in out.lines() {
            st.logs.push(line.to_string());
        }
        st.hwnd_canvas
    };
    refresh_log_box();
    InvalidateRect(hcanvas, std::ptr::null(), 0);
}

unsafe fn refresh_log_box() {
    let (hlog, text) = {
        let arc = state_arc();
        let st = arc.lock().unwrap_or_else(|e| e.into_inner());
        let tail: Vec<&String> = st.logs.iter().rev().take(18).collect::<Vec<_>>().into_iter().rev().collect();
        let joined = tail.into_iter().cloned().collect::<Vec<_>>().join("\r\n");
        (st.hwnd_log, joined)
    };
    let wide = to_wide(&text);
    SendMessageW(hlog, WM_SETTEXT, 0, wide.as_ptr() as LPARAM);
}
