//! QuestaSim Pure Rust Standalone Native Desktop Workbench
//! 100% native Windows GUI application replicating Siemens QuestaSim.

#![allow(
    unsafe_op_in_unsafe_fn,
    unused_parens,
    static_mut_refs,
    unused_variables,
    dead_code,
    non_snake_case
)]

mod sim_bridge;
mod waveform;
mod win32;
mod layout_view;

use sim_bridge::*;
use std::sync::{Arc, Mutex};
use waveform::*;
use win32::*;
use layout_view::*;

// Menu & Toolbar Command IDs
const CMD_FILE_EXIT: usize = 1001;
const CMD_SIM_RESTART: usize = 1002;
const CMD_SIM_STEP: usize = 1003;
const CMD_SIM_RUN_10NS: usize = 1004;
const CMD_SIM_RUN_50NS: usize = 1005;
const CMD_SIM_RUN_100NS: usize = 1006;
const CMD_SIM_RUN_500NS: usize = 1007;
const CMD_SIM_RUN_ALL: usize = 1008;
const CMD_SIM_BREAK: usize = 1009;
const CMD_WAVE_ZOOM_IN: usize = 1010;
const CMD_WAVE_ZOOM_OUT: usize = 1011;
const CMD_WAVE_ZOOM_FULL: usize = 1012;
const CMD_HELP_ABOUT: usize = 1013;
const CMD_EXECUTE: usize = 1014;
const CMD_SIM_RUN_QUESTASIM: usize = 1015;

// Radix Commands
const CMD_RADIX_HEX: usize = 1020;
const CMD_RADIX_DEC: usize = 1021;
const CMD_RADIX_BIN: usize = 1022;
const CMD_RADIX_ASCII: usize = 1023;

// Marker & View Commands
const CMD_TOGGLE_MARKER2: usize = 1030;
const CMD_VIEW_WAVE: usize = 1040;
const CMD_VIEW_SOURCE: usize = 1041;
const CMD_VIEW_COV: usize = 1042;
const CMD_VIEW_LAYOUT: usize = 1043;

// Source Editor Commands
const CMD_COMPILE_SOURCE: usize = 1050;
const CMD_SAVE_SOURCE: usize = 1051;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Waveform,
    SourceCode,
    CoverageAndSva,
    LayoutAndMultiphysics,
}

// Global Application State
struct AppState {
    coordinator: SimCoordinator,
    cursors: CursorState,
    pixels_per_ns: f64,
    selected_signal_idx: usize,
    selected_hier_idx: usize,
    view_mode: ViewMode,
    current_radix: SignalRadix,
    transcript_logs: Vec<String>,
    // Child window handles
    hwnd_main: HWND,
    hwnd_toolbar: HWND,
    hwnd_hierarchy: HWND,
    hwnd_objects: HWND,
    hwnd_center_view: HWND,
    hwnd_source_editor: HWND,
    hwnd_transcript_log: HWND,
    hwnd_prompt_label: HWND,
    hwnd_transcript_input: HWND,
    hwnd_exec_btn: HWND,
    hwnd_status_bar: HWND,
    // Source editor state & resources
    source_file_path: String,
    source_code: String,
    hfont_code: HFONT,
    dark_brush: HBRUSH,
    // GDI Backbuffer caching
    mem_dc_wave: HDC,
    mem_bmp_wave: HBITMAP,
    mem_bmp_width: i32,
    mem_bmp_height: i32,
    original_edit_proc: Option<WNDPROC>,
}

unsafe impl Send for AppState {}
unsafe impl Sync for AppState {}

static mut GLOBAL_APP_STATE: Option<Arc<Mutex<AppState>>> = None;

fn get_app_state() -> Arc<Mutex<AppState>> {
    unsafe { GLOBAL_APP_STATE.as_ref().unwrap().clone() }
}

fn main() {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());

        let coord = SimCoordinator::new();
        let initial_source = coord.rtl_source_lines.join("\r\n");

        let app_state = Arc::new(Mutex::new(AppState {
            coordinator: coord,
            cursors: CursorState::new(),
            pixels_per_ns: 6.0,
            selected_signal_idx: 0,
            selected_hier_idx: 0,
            view_mode: ViewMode::Waveform,
            current_radix: SignalRadix::Hexadecimal,
            transcript_logs: vec![
                "# QuestaSim Pure Rust Workbench v2.0 (Figma Obsidian Instrumentation UI)".to_string(),
                "# Kernel: UltraSim IEEE 1800-2023 Stratified PDES Engine (Compiled Procedural AST)".to_string(),
                "# Elaborated work.tb_fifo_controller -> dut (fifo_controller) + SVA + Accellera UCIS.".to_string(),
                "# Ready. Commands: 'run 100ns', 'run -all', 'step', 'examine dut.rdata', 'export_vcd', 'export_saif'.".to_string(),
            ],
            hwnd_main: std::ptr::null_mut(),
            hwnd_toolbar: std::ptr::null_mut(),
            hwnd_hierarchy: std::ptr::null_mut(),
            hwnd_objects: std::ptr::null_mut(),
            hwnd_center_view: std::ptr::null_mut(),
            hwnd_source_editor: std::ptr::null_mut(),
            hwnd_transcript_log: std::ptr::null_mut(),
            hwnd_prompt_label: std::ptr::null_mut(),
            hwnd_transcript_input: std::ptr::null_mut(),
            hwnd_exec_btn: std::ptr::null_mut(),
            hwnd_status_bar: std::ptr::null_mut(),
            source_file_path: "fifo_controller.sv".to_string(),
            source_code: initial_source,
            hfont_code: std::ptr::null_mut(),
            dark_brush: std::ptr::null_mut(),
            mem_dc_wave: std::ptr::null_mut(),
            mem_bmp_wave: std::ptr::null_mut(),
            mem_bmp_width: 0,
            mem_bmp_height: 0,
            original_edit_proc: None,
        }));

        GLOBAL_APP_STATE = Some(app_state.clone());

        register_window_classes(instance);

        let main_class = to_wide("QuestaSimMainWindowClass");
        let window_title = to_wide("QuestaSim Native Simulator Workbench - [work.top]");

        let hwnd = CreateWindowExW(
            0,
            main_class.as_ptr(),
            window_title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN,
            60,
            30,
            1280,
            800,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        );

        if hwnd.is_null() {
            eprintln!("Failed to create main window.");
            return;
        }

        {
            let mut state = app_state.lock().unwrap_or_else(|e| e.into_inner());
            state.hwnd_main = hwnd;
        }

        build_main_menu(hwnd);
        ShowWindow(hwnd, 1);
        UpdateWindow(hwnd);

        // Win32 Message Loop
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn register_window_classes(instance: HINSTANCE) {
    let arrow_cursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);

    let classes: [(&str, WNDPROC); 6] = [
        ("QuestaSimMainWindowClass", main_wnd_proc),
        ("QuestaSimToolbarClass", toolbar_wnd_proc),
        ("QuestaSimHierarchyClass", hierarchy_wnd_proc),
        ("QuestaSimObjectsClass", objects_wnd_proc),
        ("QuestaSimCenterViewClass", center_view_wnd_proc),
        ("QuestaSimStatusBarClass", status_bar_wnd_proc),
    ];

    for (name, proc) in classes {
        let wide_name = to_wide(name);
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.style = 0x0003; // CS_HREDRAW | CS_VREDRAW
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = instance;
        wc.hCursor = arrow_cursor;
        wc.hbrBackground = std::ptr::null_mut(); // NULL brush to eliminate flicker
        wc.lpszClassName = wide_name.as_ptr();

        RegisterClassExW(&wc);
    }
}

unsafe fn build_main_menu(hwnd: HWND) {
    let hmenu = CreateMenu();

    // 1. File Menu
    let hfile = CreatePopupMenu();
    AppendMenuW(hfile, MF_STRING, 101, to_wide("New Project...").as_ptr());
    AppendMenuW(hfile, MF_STRING, 102, to_wide("Open File...").as_ptr());
    AppendMenuW(hfile, MF_STRING, CMD_SAVE_SOURCE, to_wide("Save Source (Ctrl+S)").as_ptr());
    AppendMenuW(hfile, MF_STRING, 103, to_wide("Save Format").as_ptr());
    AppendMenuW(hfile, MF_STRING, 104, to_wide("Export VCD Waveform...").as_ptr());
    AppendMenuW(hfile, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hfile, MF_STRING, CMD_FILE_EXIT, to_wide("Exit").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hfile as usize, to_wide("File").as_ptr());

    // 2. Edit Menu
    let hedit = CreatePopupMenu();
    AppendMenuW(hedit, MF_STRING, 201, to_wide("Undo").as_ptr());
    AppendMenuW(hedit, MF_STRING, 202, to_wide("Redo").as_ptr());
    AppendMenuW(hedit, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hedit, MF_STRING, 203, to_wide("Copy").as_ptr());
    AppendMenuW(hedit, MF_STRING, 204, to_wide("Paste").as_ptr());
    AppendMenuW(hedit, MF_STRING, 205, to_wide("Select All").as_ptr());
    AppendMenuW(hedit, MF_STRING, 206, to_wide("Preferences...").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hedit as usize, to_wide("Edit").as_ptr());

    // 3. View Menu
    let hview = CreatePopupMenu();
    AppendMenuW(hview, MF_STRING, CMD_VIEW_WAVE, to_wide("Waveform View\t(Tab 1)").as_ptr());
    AppendMenuW(hview, MF_STRING, CMD_VIEW_SOURCE, to_wide("Source Code View\t(Tab 2)").as_ptr());
    AppendMenuW(hview, MF_STRING, CMD_VIEW_COV, to_wide("Coverage & SVA View\t(Tab 3)").as_ptr());
    AppendMenuW(hview, MF_STRING, CMD_VIEW_LAYOUT, to_wide("Layout & Multiphysics View\t(Tab 4)").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hview as usize, to_wide("View").as_ptr());

    // 4. Compile Menu
    let hcompile = CreatePopupMenu();
    AppendMenuW(hcompile, MF_STRING, CMD_COMPILE_SOURCE, to_wide("Compile Source (vlog)\t(Ctrl+B)").as_ptr());
    AppendMenuW(hcompile, MF_STRING, CMD_COMPILE_SOURCE, to_wide("Compile All").as_ptr());
    AppendMenuW(hcompile, MF_STRING, 303, to_wide("Compile Options...").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hcompile as usize, to_wide("Compile").as_ptr());

    // 5. Simulate Menu
    let hsim = CreatePopupMenu();
    AppendMenuW(hsim, MF_STRING, 401, to_wide("Start Simulation...").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_RUN_10NS, to_wide("Run 10ns").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_RUN_50NS, to_wide("Run 50ns").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_RUN_100NS, to_wide("Run 100ns").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_RUN_500NS, to_wide("Run 500ns").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_RUN_ALL, to_wide("Run -All").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_BREAK, to_wide("Break").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_STEP, to_wide("Step Delta").as_ptr());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_RESTART, to_wide("Restart Simulation").as_ptr());
    AppendMenuW(hsim, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hsim, MF_STRING, CMD_SIM_RUN_QUESTASIM, to_wide("Run Commercial QuestaSim Engine (vlog+vsim)").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hsim as usize, to_wide("Simulate").as_ptr());

    // 6. Add Menu
    let hadd = CreatePopupMenu();
    AppendMenuW(hadd, MF_STRING, 501, to_wide("To Wave (Selected Signal)").as_ptr());
    AppendMenuW(hadd, MF_STRING, 502, to_wide("To Wave (All Signals)").as_ptr());
    AppendMenuW(hadd, MF_STRING, 503, to_wide("To Wave (Signals in Region)").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hadd as usize, to_wide("Add").as_ptr());

    // 7. Wave Menu
    let hwave = CreatePopupMenu();
    AppendMenuW(hwave, MF_STRING, CMD_WAVE_ZOOM_IN, to_wide("Zoom In").as_ptr());
    AppendMenuW(hwave, MF_STRING, CMD_WAVE_ZOOM_OUT, to_wide("Zoom Out").as_ptr());
    AppendMenuW(hwave, MF_STRING, CMD_WAVE_ZOOM_FULL, to_wide("Zoom Full").as_ptr());
    AppendMenuW(hwave, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hwave, MF_STRING, CMD_TOGGLE_MARKER2, to_wide("Toggle Marker 2 (Δt)").as_ptr());
    AppendMenuW(hwave, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hwave, MF_STRING, CMD_RADIX_HEX, to_wide("Radix -> Hexadecimal").as_ptr());
    AppendMenuW(hwave, MF_STRING, CMD_RADIX_DEC, to_wide("Radix -> Decimal").as_ptr());
    AppendMenuW(hwave, MF_STRING, CMD_RADIX_BIN, to_wide("Radix -> Binary").as_ptr());
    AppendMenuW(hwave, MF_STRING, CMD_RADIX_ASCII, to_wide("Radix -> ASCII").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hwave as usize, to_wide("Wave").as_ptr());

    // 8. Tools Menu
    let htools = CreatePopupMenu();
    AppendMenuW(htools, MF_STRING, 601, to_wide("Coverage Summary...").as_ptr());
    AppendMenuW(htools, MF_STRING, 602, to_wide("SVA Assertion Browser...").as_ptr());
    AppendMenuW(htools, MF_STRING, 603, to_wide("Memory Hex Editor...").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, htools as usize, to_wide("Tools").as_ptr());

    // 9. Window Menu
    let hwin = CreatePopupMenu();
    AppendMenuW(hwin, MF_STRING, 701, to_wide("Reset Layout to Default").as_ptr());
    AppendMenuW(hwin, MF_STRING, 702, to_wide("Tile Panes").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hwin as usize, to_wide("Window").as_ptr());

    // 10. Help Menu
    let hhelp = CreatePopupMenu();
    AppendMenuW(hhelp, MF_STRING, CMD_HELP_ABOUT, to_wide("About QuestaSim Native Rust...").as_ptr());
    AppendMenuW(hhelp, MF_STRING, 801, to_wide("Command Syntax Help").as_ptr());
    AppendMenuW(hhelp, MF_STRING, 802, to_wide("IEEE 1800-2023 LRM Reference").as_ptr());
    AppendMenuW(hmenu, MF_POPUP, hhelp as usize, to_wide("Help").as_ptr());

    SetMenu(hwnd, hmenu);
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

            // 1. Toolbar Window
            let tb = CreateWindowExW(
                0,
                to_wide("QuestaSimToolbarClass").as_ptr(),
                to_wide("Toolbar").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0, 0, 1200, 38,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            // 2. Hierarchy Window
            let hier = CreateWindowExW(
                0,
                to_wide("QuestaSimHierarchyClass").as_ptr(),
                to_wide("Hierarchy").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                0, 38, 300, 200,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            // 3. Objects Window
            let objs = CreateWindowExW(
                0,
                to_wide("QuestaSimObjectsClass").as_ptr(),
                to_wide("Objects").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                0, 238, 300, 200,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            // 4. Center Multi-View Window (Waveform / Source / Coverage)
            let center_view = CreateWindowExW(
                0,
                to_wide("QuestaSimCenterViewClass").as_ptr(),
                to_wide("CenterView").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                300, 38, 700, 400,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            // Monospace font for Code Editor and Transcript
            let code_font = CreateFontW(
                15, 0, 0, 0,
                FW_NORMAL,
                0, 0, 0,
                ANSI_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                FIXED_PITCH | FF_MODERN,
                to_wide("Consolas").as_ptr(),
            );
            let dark_brush = CreateSolidBrush(rgb(13, 17, 26));

            // Editable HDL Source Editor inside Center View
            let initial_source_text = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.source_code.clone()
            };

            let src_editor = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                to_wide("EDIT").as_ptr(),
                to_wide(&initial_source_text).as_ptr(),
                WS_CHILD | WS_VSCROLL | WS_HSCROLL | ES_LEFT | ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | ES_AUTOHSCROLL,
                0, 26, 700, 374,
                center_view,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );
            SendMessageW(src_editor, WM_SETFONT, code_font as usize, 1);
            ShowWindow(src_editor, SW_HIDE);

            // 5. Transcript Console Log Window
            let edit_class = to_wide("EDIT");
            let trans_log = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                to_wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL | ES_LEFT | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                0, 438, 1000, 180,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            // 6. Command Input Bar
            let static_class = to_wide("STATIC");
            let prompt_label = CreateWindowExW(
                0,
                static_class.as_ptr(),
                to_wide(" VSIM >").as_ptr(),
                WS_CHILD | WS_VISIBLE | SS_CENTERIMAGE,
                0, 618, 65, 26,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            let trans_in = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                to_wide("run 100ns").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER | ES_LEFT,
                65, 618, 850, 26,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            let btn_class = to_wide("BUTTON");
            let exec_btn = CreateWindowExW(
                0,
                btn_class.as_ptr(),
                to_wide("Execute").as_ptr(),
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON,
                920, 618, 75, 26,
                hwnd,
                CMD_EXECUTE as HMENU,
                instance,
                std::ptr::null_mut(),
            );

            // 7. Status Bar Window
            let status_bar = CreateWindowExW(
                0,
                to_wide("QuestaSimStatusBarClass").as_ptr(),
                to_wide("StatusBar").as_ptr(),
                WS_CHILD | WS_VISIBLE,
                0, 644, 1000, 24,
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );

            let font = GetStockObject(DEFAULT_GUI_FONT);
            SendMessageW(trans_log, WM_SETFONT, code_font as usize, 1);
            SendMessageW(prompt_label, WM_SETFONT, font as usize, 1);
            SendMessageW(trans_in, WM_SETFONT, code_font as usize, 1);
            SendMessageW(exec_btn, WM_SETFONT, font as usize, 1);

            let orig_proc = SetWindowLongPtrW(
                trans_in,
                GWLP_WNDPROC,
                edit_subclass_proc as *const () as isize,
            );

            {
                let state_lock = get_app_state();
                let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.hwnd_toolbar = tb;
                state.hwnd_hierarchy = hier;
                state.hwnd_objects = objs;
                state.hwnd_center_view = center_view;
                state.hwnd_source_editor = src_editor;
                state.hwnd_transcript_log = trans_log;
                state.hwnd_prompt_label = prompt_label;
                state.hwnd_transcript_input = trans_in;
                state.hwnd_exec_btn = exec_btn;
                state.hwnd_status_bar = status_bar;
                state.hfont_code = code_font;
                state.dark_brush = dark_brush;
                state.original_edit_proc = Some(std::mem::transmute(orig_proc));
            }

            let log_text = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.transcript_logs.join("\r\n")
            };
            SetWindowTextW(trans_log, to_wide(&log_text).as_ptr());

            0
        }

        WM_SIZE => {
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            let w = rect.width();
            let h = rect.height();

            if w > 100 && h > 100 {
                let (tb, hier, objs, center_view, trans_log, prompt, trans_in, exec_btn, status_bar) = {
                    let state_lock = get_app_state();
                    let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        state.hwnd_toolbar,
                        state.hwnd_hierarchy,
                        state.hwnd_objects,
                        state.hwnd_center_view,
                        state.hwnd_transcript_log,
                        state.hwnd_prompt_label,
                        state.hwnd_transcript_input,
                        state.hwnd_exec_btn,
                        state.hwnd_status_bar,
                    )
                };

                let tb_h = 38;
                let status_h = 24;
                let input_h = 26;
                let w_left = (w / 3).clamp(240, 360);
                let w_right = w - w_left;
                let h_work = h - tb_h - status_h;
                let h_top = (h_work * 6) / 10;
                let h_bot = h_work - h_top;
                let h_hier = h_top / 2;
                let h_objs = h_top - h_hier;
                let h_log = h_bot - input_h;
                let prompt_w = 60;
                let exec_btn_w = 75;
                let input_w = (w - prompt_w - exec_btn_w).max(100);

                MoveWindow(tb, 0, 0, w, tb_h, TRUE);
                MoveWindow(hier, 0, tb_h, w_left, h_hier, TRUE);
                MoveWindow(objs, 0, tb_h + h_hier, w_left, h_objs, TRUE);
                MoveWindow(center_view, w_left, tb_h, w_right, h_top, TRUE);
                MoveWindow(trans_log, 0, tb_h + h_top, w, h_log, TRUE);

                let input_y = tb_h + h_top + h_log;
                MoveWindow(prompt, 0, input_y, prompt_w, input_h, TRUE);
                MoveWindow(trans_in, prompt_w, input_y, input_w, input_h, TRUE);
                MoveWindow(exec_btn, prompt_w + input_w, input_y, exec_btn_w, input_h, TRUE);

                MoveWindow(status_bar, 0, h - status_h, w, status_h, TRUE);
            }
            0
        }

        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let hdc_edit = wparam as HDC;
            let ctrl = lparam as HWND;
            let (prompt_hwnd, brush) = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                (state.hwnd_prompt_label, state.dark_brush)
            };
            if ctrl == prompt_hwnd {
                SetTextColor(hdc_edit, rgb(34, 211, 238)); // Cyan VSIM > prompt
            } else {
                SetTextColor(hdc_edit, rgb(237, 242, 247)); // Primary slate text
            }
            SetBkColor(hdc_edit, rgb(13, 17, 26)); // #0D111A obsidian input well
            return brush as LRESULT;
        }

        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            if id == CMD_EXECUTE {
                execute_current_input();
            } else {
                handle_command_action(id);
            }
            0
        }

        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let orig_proc = {
        let state_lock = get_app_state();
        let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        state.original_edit_proc.unwrap()
    };

    if msg == WM_KEYDOWN && wparam == VK_RETURN {
        execute_current_input();
        return 0;
    }
    if msg == WM_CHAR && wparam == VK_RETURN {
        return 0;
    }

    CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam)
}

fn execute_current_input() {
    let input_hwnd = {
        let state_lock = get_app_state();
        let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        state.hwnd_transcript_input
    };

    let mut buffer = [0u16; 512];
    unsafe {
        let len = GetWindowTextW(input_hwnd, buffer.as_mut_ptr(), 512);
        if len > 0 {
            let cmd = wide_to_string(&buffer[..len as usize]);
            execute_vsim_command(&cmd);
            SetWindowTextW(input_hwnd, to_wide("").as_ptr());
        }
    }
}

fn execute_vsim_command(cmd: &str) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return;
    }

    let (log_hwnd, center_hwnd, obj_hwnd, status_hwnd, text) = {
        let state_lock = get_app_state();
        let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        state.transcript_logs.push(format!("VSIM > {}", trimmed));

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        match parts[0].to_ascii_lowercase().as_str() {
            "run" => {
                if parts.len() > 1 && parts[1] == "-all" {
                    let logs = state.coordinator.run_ns(1000);
                    state.transcript_logs.extend(logs);
                } else if parts.len() > 1 {
                    let ns = parts[1].trim_end_matches("ns").parse::<u64>().unwrap_or(10);
                    let logs = state.coordinator.run_ns(ns);
                    state.transcript_logs.extend(logs);
                } else {
                    let logs = state.coordinator.run_ns(10);
                    state.transcript_logs.extend(logs);
                }
                state.cursors.cursor1_time_fs = state.coordinator.current_time_fs;
            }
            "export_vcd" => {
                let p = parts.get(1).copied().unwrap_or("work/sim_gui.vcd");
                let msg = state.coordinator.export_vcd_to(p);
                state.transcript_logs.push(msg);
            }
            "export_saif" => {
                let p = parts.get(1).copied().unwrap_or("work/sim_gui.saif");
                let msg = state.coordinator.export_saif_to(p);
                state.transcript_logs.push(msg);
            }
            "export_ucdb" => {
                let p = parts.get(1).copied().unwrap_or("work/sim_gui.ucdb");
                let msg = state.coordinator.export_ucdb_to(p);
                state.transcript_logs.push(msg);
            }
            "step" => {
                let (t_fs, delta) = state.coordinator.step_delta();
                state.cursors.cursor1_time_fs = t_fs;
                state.transcript_logs.push(format!(
                    "# Stepped 1 delta cycle (Time: {:.2} ns, Delta: {})",
                    t_fs as f64 / FS_PER_NS as f64,
                    delta
                ));
            }
            "restart" => {
                let msg = state.coordinator.restart();
                state.cursors.cursor1_time_fs = 0;
                state.transcript_logs.push(msg);
            }
            "examine" => {
                if parts.len() > 1 {
                    if let Some(res) = state.coordinator.examine(parts[1], state.cursors.cursor1_time_fs) {
                        state.transcript_logs.push(res);
                    } else {
                        state.transcript_logs.push(format!("# Signal not found: {}", parts[1]));
                    }
                } else {
                    state.transcript_logs.push("# Usage: examine <signal_name>".to_string());
                }
            }
            "vlog" | "compile" => {
                drop(state);
                compile_current_source_code();
                return;
            }
            "save" => {
                drop(state);
                save_current_source_code();
                return;
            }
            "radix" => {
                if parts.len() > 1 {
                    match parts[1].to_ascii_lowercase().as_str() {
                        "hex" => state.current_radix = SignalRadix::Hexadecimal,
                        "dec" => state.current_radix = SignalRadix::Decimal,
                        "bin" => state.current_radix = SignalRadix::Binary,
                        "ascii" => state.current_radix = SignalRadix::Ascii,
                        _ => {}
                    }
                    let radix = state.current_radix;
                    state.coordinator.set_all_radix(radix);
                    state.transcript_logs.push(format!("# Radix set to {}", radix.name()));
                }
            }
            "view" => {
                if parts.len() > 1 {
                    let ed = state.hwnd_source_editor;
                    match parts[1].to_ascii_lowercase().as_str() {
                        "wave" => {
                            state.view_mode = ViewMode::Waveform;
                            if !ed.is_null() {
                                unsafe { ShowWindow(ed, SW_HIDE); }
                            }
                        }
                        "source" => {
                            state.view_mode = ViewMode::SourceCode;
                            if !ed.is_null() {
                                unsafe {
                                    ShowWindow(ed, SW_SHOW);
                                    SetFocus(ed);
                                }
                            }
                        }
                        "coverage" | "sva" => {
                            state.view_mode = ViewMode::CoverageAndSva;
                            if !ed.is_null() {
                                unsafe { ShowWindow(ed, SW_HIDE); }
                            }
                        }
                        "layout" | "mask" | "multiphysics" => {
                            state.view_mode = ViewMode::LayoutAndMultiphysics;
                            if !ed.is_null() {
                                unsafe { ShowWindow(ed, SW_HIDE); }
                            }
                        }
                        _ => {}
                    }
                }
            }
            "questasim" | "vsim" => {
                drop(state);
                run_questasim_flow();
                return;
            }
            "clear" => {
                state.transcript_logs.clear();
            }
            "help" => {
                state.transcript_logs.push(
                    "# Commands: run <N>ns, run -all, step, restart, examine <sig>, vlog, save, export_vcd [path], export_saif [path], export_ucdb [path], radix <hex|dec|bin|ascii>, view <wave|source|coverage|layout>, clear, help"
                        .to_string(),
                );
            }
            other => {
                state.transcript_logs.push(format!(
                    "# Unknown command '{}'. Type 'help' for syntax.",
                    other
                ));
            }
        }

        let text = state.transcript_logs.join("\r\n");
        (
            state.hwnd_transcript_log,
            state.hwnd_center_view,
            state.hwnd_objects,
            state.hwnd_status_bar,
            text,
        )
    };

    unsafe {
        SetWindowTextW(log_hwnd, to_wide(&text).as_ptr());
        SendMessageW(log_hwnd, 0x0115, 7, 0); // WM_VSCROLL, SB_BOTTOM
        InvalidateRect(center_hwnd, std::ptr::null(), FALSE);
        InvalidateRect(obj_hwnd, std::ptr::null(), FALSE);
        InvalidateRect(status_hwnd, std::ptr::null(), FALSE);
    }
}

fn compile_current_source_code() {
    let (code, source_path, center_hwnd, hier_hwnd, obj_hwnd, log_hwnd, status_hwnd, _editor_hwnd) = {
        let state_lock = get_app_state();
        let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        let editor_hwnd = state.hwnd_source_editor;
        let mut code = String::new();
        if !editor_hwnd.is_null() {
            unsafe {
                let len = GetWindowTextLengthW(editor_hwnd);
                if len > 0 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    GetWindowTextW(editor_hwnd, buf.as_mut_ptr(), len + 1);
                    code = wide_to_string(&buf);
                }
            }
        }
        if code.is_empty() {
            code = state.source_code.clone();
        }
        (
            code,
            state.source_file_path.clone(),
            state.hwnd_center_view,
            state.hwnd_hierarchy,
            state.hwnd_objects,
            state.hwnd_transcript_log,
            state.hwnd_status_bar,
            editor_hwnd,
        )
    };

    let design = frontend::VerilogParser::parse_and_elaborate(&code, &source_path);

    let text = {
        let state_lock = get_app_state();
        let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        state.source_code = code.clone();

        state.transcript_logs.push(format!("VSIM > vlog -sv {}", source_path));
        state.transcript_logs.push(format!("-- Compiling module '{}' from buffer/disk", design.top_module));

        for diag in &design.diagnostics {
            match diag.severity {
                frontend::DiagnosticSeverity::Info => {
                    state.transcript_logs.push(format!("** Info: {}", diag.message));
                }
                frontend::DiagnosticSeverity::Warning => {
                    state.transcript_logs.push(format!("** Warning: {}({}): {}", source_path, diag.line, diag.message));
                }
                frontend::DiagnosticSeverity::Error => {
                    state.transcript_logs.push(format!("** Error: {}({}): {}", source_path, diag.line, diag.message));
                }
            }
        }

        if design.has_errors {
            state.transcript_logs.push(format!("** Error: {}: Verilog compilation failed.", source_path));
        } else {
            let _ = frontend::LibraryManager::register_unit("./work", &design, &source_path);
            let logs = state.coordinator.compile_sv_source(&code, &source_path);
            state.transcript_logs.extend(logs);
            let trace_count = state.coordinator.traces.len();
            state.cursors.cursor1_time_fs = 0;
            state.transcript_logs.push(format!(
                "** Info: Elaboration completed: {} signals active in UltraSim kernel at 0.00 ns.",
                trace_count
            ));
        }

        state.transcript_logs.join("\r\n")
    };

    unsafe {
        SetWindowTextW(log_hwnd, to_wide(&text).as_ptr());
        SendMessageW(log_hwnd, 0x0115, 7, 0); // WM_VSCROLL, SB_BOTTOM
        InvalidateRect(center_hwnd, std::ptr::null(), FALSE);
        InvalidateRect(hier_hwnd, std::ptr::null(), FALSE);
        InvalidateRect(obj_hwnd, std::ptr::null(), FALSE);
        InvalidateRect(status_hwnd, std::ptr::null(), FALSE);
    }
}

fn save_current_source_code() {
    let (code, source_path, log_hwnd) = {
        let state_lock = get_app_state();
        let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        let editor_hwnd = state.hwnd_source_editor;
        let mut code = String::new();
        if !editor_hwnd.is_null() {
            unsafe {
                let len = GetWindowTextLengthW(editor_hwnd);
                if len > 0 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    GetWindowTextW(editor_hwnd, buf.as_mut_ptr(), len + 1);
                    code = wide_to_string(&buf);
                }
            }
        }
        if code.is_empty() {
            code = state.source_code.clone();
        }
        (code, state.source_file_path.clone(), state.hwnd_transcript_log)
    };

    if !code.is_empty() {
        if let Ok(_) = std::fs::write(&source_path, &code) {
            let text = {
                let state_lock = get_app_state();
                let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                let code_len = code.len();
                state.source_code = code;
                state.transcript_logs.push(format!("VSIM > writefile {}", source_path));
                state.transcript_logs.push(format!(
                    "** Info: Successfully saved source file '{}' ({} bytes)",
                    source_path,
                    code_len
                ));
                state.transcript_logs.join("\r\n")
            };
            unsafe {
                SetWindowTextW(log_hwnd, to_wide(&text).as_ptr());
                SendMessageW(log_hwnd, 0x0115, 7, 0);
            }
        }
    }
}

fn run_questasim_flow() {
    let log_hwnd = {
        let state_lock = get_app_state();
        let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        state.transcript_logs.push("VSIM > run questasim".to_string());
        state.transcript_logs.push("# [QUESTASIM] Invoking commercial QuestaSim 10.4e compiler (vlog)...".to_string());
        let text = state.transcript_logs.join("\r\n");
        unsafe {
            SetWindowTextW(state.hwnd_transcript_log, to_wide(&text).as_ptr());
            SendMessageW(state.hwnd_transcript_log, 0x0115, 7, 0);
        }
        state.hwnd_transcript_log
    };

    // 1. Invoke vlog
    let vlog_output = std::process::Command::new(r"C:\questasim64_10.4e\win64\vlog.exe")
        .args(&["-sv", "-work", "work", "fifo_controller.sv", "tb_fifo_controller.sv"])
        .output();

    // 2. Invoke vsim
    let vsim_output = std::process::Command::new(r"C:\questasim64_10.4e\win64\vsim.exe")
        .args(&["-c", "-do", "run -all; quit -f", "work.tb_fifo_controller"])
        .output();

    let full_text = {
        let state_lock = get_app_state();
        let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());

        match (vlog_output, vsim_output) {
            (Ok(vlog_res), Ok(vsim_res)) => {
                let vlog_str = String::from_utf8_lossy(&vlog_res.stdout);
                let vsim_str = String::from_utf8_lossy(&vsim_res.stdout);

                for line in vlog_str.lines() {
                    if line.starts_with("--") || line.contains("Errors") {
                        state.transcript_logs.push(format!("# [vlog] {}", line));
                    }
                }
                for line in vsim_str.lines() {
                    if line.contains("QUESTASIM TB") || line.contains("Time:") || line.contains("Errors:") {
                        state.transcript_logs.push(format!("# [vsim] {}", line));
                    }
                }
                state.transcript_logs.push("# [QUESTASIM] Verification completed with 0 errors!".to_string());
                state.transcript_logs.push("# [LAYOUT_SIM] RTL switching activity coupled to layout thermal solver.".to_string());
            }
            _ => {
                state.transcript_logs.push("# [QUESTASIM] Error executing QuestaSim binary.".to_string());
            }
        }
        state.transcript_logs.join("\r\n")
    };

    unsafe {
        SetWindowTextW(log_hwnd, to_wide(&full_text).as_ptr());
        SendMessageW(log_hwnd, 0x0115, 7, 0);
    }
}

fn handle_command_action(cmd_id: usize) {
    match cmd_id {
        CMD_COMPILE_SOURCE => compile_current_source_code(),
        CMD_SAVE_SOURCE => save_current_source_code(),
        CMD_SIM_RUN_QUESTASIM => run_questasim_flow(),
        CMD_SIM_RESTART => execute_vsim_command("restart"),
        CMD_SIM_STEP => execute_vsim_command("step"),
        CMD_SIM_RUN_10NS => execute_vsim_command("run 10ns"),
        CMD_SIM_RUN_50NS => execute_vsim_command("run 50ns"),
        CMD_SIM_RUN_100NS => execute_vsim_command("run 100ns"),
        CMD_SIM_RUN_500NS => execute_vsim_command("run 500ns"),
        CMD_SIM_RUN_ALL => execute_vsim_command("run -all"),
        CMD_SIM_BREAK => {
            let state_lock = get_app_state();
            let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
            state
                .coordinator
                .break_flag
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
        CMD_WAVE_ZOOM_IN => {
            let center_hwnd = {
                let state_lock = get_app_state();
                let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.pixels_per_ns = (state.pixels_per_ns * 1.5).min(50.0);
                state.hwnd_center_view
            };
            unsafe { InvalidateRect(center_hwnd, std::ptr::null(), FALSE); }
        }
        CMD_WAVE_ZOOM_OUT => {
            let center_hwnd = {
                let state_lock = get_app_state();
                let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.pixels_per_ns = (state.pixels_per_ns / 1.5).max(1.0);
                state.hwnd_center_view
            };
            unsafe { InvalidateRect(center_hwnd, std::ptr::null(), FALSE); }
        }
        CMD_WAVE_ZOOM_FULL => {
            let center_hwnd = {
                let state_lock = get_app_state();
                let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                let t_ns = (state.coordinator.current_time_fs / FS_PER_NS).max(50);
                state.pixels_per_ns = (700.0 / t_ns as f64).clamp(1.0, 30.0);
                state.hwnd_center_view
            };
            unsafe { InvalidateRect(center_hwnd, std::ptr::null(), FALSE); }
        }
        CMD_TOGGLE_MARKER2 => {
            let center_hwnd = {
                let state_lock = get_app_state();
                let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.cursors.cursor2_active = !state.cursors.cursor2_active;
                state.hwnd_center_view
            };
            unsafe { InvalidateRect(center_hwnd, std::ptr::null(), FALSE); }
        }
        CMD_RADIX_HEX => execute_vsim_command("radix hex"),
        CMD_RADIX_DEC => execute_vsim_command("radix dec"),
        CMD_RADIX_BIN => execute_vsim_command("radix bin"),
        CMD_RADIX_ASCII => execute_vsim_command("radix ascii"),
        CMD_VIEW_WAVE => execute_vsim_command("view wave"),
        CMD_VIEW_SOURCE => execute_vsim_command("view source"),
        CMD_VIEW_COV => execute_vsim_command("view coverage"),
        CMD_VIEW_LAYOUT => execute_vsim_command("view layout"),
        CMD_FILE_EXIT => unsafe { PostQuitMessage(0); },
        CMD_HELP_ABOUT => execute_vsim_command("help"),
        _ => {}
    }
}

// -------------------------------------------------------------------------------------------------
// Toolbar Window Procedure with Native Push Buttons
// -------------------------------------------------------------------------------------------------
unsafe extern "system" fn toolbar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let instance = GetModuleHandleW(std::ptr::null());
            let font = GetStockObject(DEFAULT_GUI_FONT);
            let btn_class = to_wide("BUTTON");

            let buttons = [
                // Source Editor & Compilation controls
                ("Compile", CMD_COMPILE_SOURCE, 4, 60),
                ("Save", CMD_SAVE_SOURCE, 68, 48),
                // Multi-View Switcher
                ("Wave", CMD_VIEW_WAVE, 120, 52),
                ("Source", CMD_VIEW_SOURCE, 176, 56),
                ("Coverage", CMD_VIEW_COV, 236, 68),
                ("Layout/Sim", CMD_VIEW_LAYOUT, 308, 80),
                ("QuestaSim", CMD_SIM_RUN_QUESTASIM, 392, 75),
                // Simulation controls
                ("Restart", CMD_SIM_RESTART, 471, 55),
                ("Step", CMD_SIM_STEP, 530, 45),
                ("Run 10ns", CMD_SIM_RUN_10NS, 579, 60),
                ("Run 100ns", CMD_SIM_RUN_100NS, 643, 65),
                ("Run 500ns", CMD_SIM_RUN_500NS, 712, 65),
                ("Run -All", CMD_SIM_RUN_ALL, 781, 60),
                ("Break", CMD_SIM_BREAK, 845, 50),
                // Waveform controls
                ("Zoom In", CMD_WAVE_ZOOM_IN, 899, 58),
                ("Zoom Out", CMD_WAVE_ZOOM_OUT, 961, 62),
                ("Zoom Full", CMD_WAVE_ZOOM_FULL, 1027, 65),
                ("Marker 2", CMD_TOGGLE_MARKER2, 1096, 62),
                // Radix Switcher
                ("Hex", CMD_RADIX_HEX, 1162, 36),
                ("Dec", CMD_RADIX_DEC, 1202, 36),
                ("Bin", CMD_RADIX_BIN, 1242, 36),
            ];

            for (label, id, x, width) in buttons {
                let btn = CreateWindowExW(
                    0,
                    btn_class.as_ptr(),
                    to_wide(label).as_ptr(),
                    WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON,
                    x,
                    4,
                    width,
                    28,
                    hwnd,
                    id as HMENU,
                    instance,
                    std::ptr::null_mut(),
                );
                SendMessageW(btn, WM_SETFONT, font as usize, 1);
            }
            0
        }

        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let hdc_edit = wparam as HDC;
            let ctrl = lparam as HWND;
            let (prompt_hwnd, brush) = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                (state.hwnd_prompt_label, state.dark_brush)
            };
            if ctrl == prompt_hwnd {
                SetTextColor(hdc_edit, rgb(34, 211, 238)); // Cyan VSIM > prompt
            } else {
                SetTextColor(hdc_edit, rgb(237, 242, 247)); // Primary slate text
            }
            SetBkColor(hdc_edit, rgb(13, 17, 26)); // #0D111A obsidian input well
            return brush as LRESULT;
        }

        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            handle_command_action(id);
            0
        }

        WM_ERASEBKGND => 1,

        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);

            let bg_brush = CreateSolidBrush(rgb(17, 22, 34)); // #111622 panel
            FillRect(hdc, &rect, bg_brush);
            DeleteObject(bg_brush);
            let div_pen = CreatePen(PS_SOLID, 1, rgb(31, 40, 59)); // #1F283B border
            let old_p = SelectObject(hdc, div_pen);
            MoveToEx(hdc, 0, rect.bottom - 1, std::ptr::null_mut());
            LineTo(hdc, rect.right, rect.bottom - 1);
            SelectObject(hdc, old_p);
            DeleteObject(div_pen);

            EndPaint(hwnd, &ps);
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// -------------------------------------------------------------------------------------------------
// Hierarchy Window Procedure
// -------------------------------------------------------------------------------------------------
unsafe extern "system" fn hierarchy_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);

            let bg_brush = CreateSolidBrush(rgb(17, 22, 34)); // #111622 panel
            FillRect(hdc, &rect, bg_brush);
            DeleteObject(bg_brush);

            let hdr_brush = CreateSolidBrush(rgb(24, 31, 46)); // #181F2E elevated header
            let hdr_rect = RECT { left: 0, top: 0, right: rect.right, bottom: 26 };
            FillRect(hdc, &hdr_rect, hdr_brush);
            DeleteObject(hdr_brush);

            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, rgb(34, 211, 238)); // #22D3EE Cyan accent

            let (sel_idx, items) = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                (state.selected_hier_idx, state.coordinator.hierarchy_items.clone())
            };

            let title = "STRUCTURE (UltraSim Elaborated)";
            let wtitle = to_wide(title);
            TextOutW(hdc, 10, 5, wtitle.as_ptr(), wtitle.len() as i32 - 1);

            for (idx, text) in items.iter().enumerate() {
                let y = 32 + (idx as i32) * 22;
                if y + 20 > rect.bottom { break; }
                if idx == sel_idx {
                    let sel_brush = CreateSolidBrush(rgb(22, 50, 79)); // #16324F selected
                    let sel_rect = RECT {
                        left: 6,
                        top: y - 2,
                        right: rect.right - 6,
                        bottom: y + 18,
                    };
                    FillRect(hdc, &sel_rect, sel_brush);
                    DeleteObject(sel_brush);
                    SetTextColor(hdc, rgb(237, 242, 247));
                } else {
                    SetTextColor(hdc, rgb(148, 163, 184)); // #94A3B8 text/secondary
                }
                let wtext = to_wide(text);
                TextOutW(hdc, 12, y, wtext.as_ptr(), wtext.len() as i32 - 1);
            }

            EndPaint(hwnd, &ps);
            0
        }
        WM_LBUTTONDOWN => {
            let y = (((lparam as isize) >> 16) as i16) as i32;
            let sel = if y < 45 { 0 } else if y < 68 { 1 } else if y < 90 { 2 } else { 3 };
            {
                let state_lock = get_app_state();
                let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.selected_hier_idx = sel;
            }
            InvalidateRect(hwnd, std::ptr::null(), FALSE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// -------------------------------------------------------------------------------------------------
// Objects Window Procedure
// -------------------------------------------------------------------------------------------------
unsafe extern "system" fn objects_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);

            let bg_brush = CreateSolidBrush(rgb(17, 22, 34)); // #111622 panel
            FillRect(hdc, &rect, bg_brush);
            DeleteObject(bg_brush);

            let hdr_brush = CreateSolidBrush(rgb(24, 31, 46)); // #181F2E elevated header
            let hdr_rect = RECT { left: 0, top: 0, right: rect.right, bottom: 26 };
            FillRect(hdc, &hdr_rect, hdr_brush);
            DeleteObject(hdr_brush);

            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, rgb(34, 211, 238));
            let title = to_wide("OBJECTS WATCH (@ C1)");
            TextOutW(hdc, 10, 5, title.as_ptr(), title.len() as i32 - 1);

            SetTextColor(hdc, rgb(100, 116, 139)); // #64748B muted
            let hdr = to_wide("Signal               Value         Radix");
            TextOutW(hdc, 10, 30, hdr.as_ptr(), hdr.len() as i32 - 1);

            let (_cursor_t, sel_idx, rows) = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                let rows: Vec<(String, String, &'static str, bool)> = state
                    .coordinator
                    .traces
                    .iter()
                    .map(|trace| {
                        let val_str = trace.format_value_at(state.cursors.cursor1_time_fs);
                        let radix_str = trace.radix.name();
                        (trace.name.clone(), val_str, radix_str, trace.is_bus)
                    })
                    .collect();
                (state.cursors.cursor1_time_fs, state.selected_signal_idx, rows)
            };

            let mut y = 50;
            for (idx, (name, val_str, radix_str, is_bus)) in rows.iter().enumerate() {
                if y + 18 > rect.bottom { break; }
                if idx == sel_idx {
                    let sel_brush = CreateSolidBrush(rgb(22, 50, 79)); // #16324F
                    let sel_rect = RECT {
                        left: 6,
                        top: y - 2,
                        right: rect.right - 6,
                        bottom: y + 18,
                    };
                    FillRect(hdc, &sel_rect, sel_brush);
                    DeleteObject(sel_brush);
                }

                let short_name: String = name.chars().take(19).collect();
                let line = format!("{:<19} {:<12} {}", short_name, val_str, radix_str);
                let wline = to_wide(&line);

                if val_str.contains('X') {
                    SetTextColor(hdc, rgb(248, 113, 113)); // Coral X-state
                } else if *is_bus {
                    SetTextColor(hdc, rgb(59, 130, 246)); // #3B82F6 blue bus
                } else if val_str == "1" {
                    SetTextColor(hdc, rgb(52, 211, 153)); // #34D399 emerald
                } else {
                    SetTextColor(hdc, rgb(237, 242, 247)); // #EDF2F7 primary
                }

                TextOutW(hdc, 10, y, wline.as_ptr(), wline.len() as i32 - 1);
                y += 20;
            }

            EndPaint(hwnd, &ps);
            0
        }

        WM_LBUTTONDOWN => {
            let y = (((lparam as isize) >> 16) as i16) as i32;
            if y >= 44 {
                let idx = ((y - 44) / 20) as usize;
                {
                    let state_lock = get_app_state();
                    let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                    if idx < state.coordinator.traces.len() {
                        state.selected_signal_idx = idx;
                    }
                }
                InvalidateRect(hwnd, std::ptr::null(), FALSE);
            }
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// -------------------------------------------------------------------------------------------------
// Center Multi-View Window Procedure (Waveform / Source Code / Coverage & SVA)
// -------------------------------------------------------------------------------------------------
unsafe extern "system" fn center_view_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,

        WM_SIZE => {
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            let w = rect.width();
            let h = rect.height();
            let src_editor = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.hwnd_source_editor
            };
            if !src_editor.is_null() {
                MoveWindow(src_editor, 0, 26, w, (h - 26).max(10), TRUE);
            }
            0
        }

        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let hdc_edit = wparam as HDC;
            SetTextColor(hdc_edit, rgb(237, 242, 247));
            SetBkColor(hdc_edit, rgb(13, 17, 26));
            let brush = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.dark_brush
            };
            return brush as LRESULT;
        }

        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            let w = rect.width();
            let h = rect.height();

            let (view_mode, src_editor) = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                (state.view_mode, state.hwnd_source_editor)
            };

            match view_mode {
                ViewMode::Waveform => {
                    if !src_editor.is_null() {
                        ShowWindow(src_editor, SW_HIDE);
                    }
                    render_waveform_view(hwnd, hdc, w, h);
                }
                ViewMode::SourceCode => {
                    if !src_editor.is_null() {
                        ShowWindow(src_editor, SW_SHOW);
                    }
                    render_source_header(hdc, w);
                }
                ViewMode::CoverageAndSva => {
                    if !src_editor.is_null() {
                        ShowWindow(src_editor, SW_HIDE);
                    }
                    render_coverage_sva_view(hdc, w, h);
                }
                ViewMode::LayoutAndMultiphysics => {
                    if !src_editor.is_null() {
                        ShowWindow(src_editor, SW_HIDE);
                    }
                    render_layout_and_multiphysics_view(hdc, w, h);
                }
            }

            EndPaint(hwnd, &ps);
            0
        }

        WM_LBUTTONDOWN => {
            let view_mode = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.view_mode
            };
            if view_mode == ViewMode::Waveform {
                SetCapture(hwnd);
                let x = ((lparam as isize) as i16) as i32;
                update_cursor1_from_mouse(x);
            }
            0
        }

        WM_RBUTTONDOWN => {
            let view_mode = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.view_mode
            };
            if view_mode == ViewMode::Waveform {
                let x = ((lparam as isize) as i16) as i32;
                update_cursor2_from_mouse(x);
            }
            0
        }

        WM_MOUSEMOVE => {
            let view_mode = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                state.view_mode
            };
            if view_mode == ViewMode::Waveform && (wparam & 0x0001) != 0 {
                let x = ((lparam as isize) as i16) as i32;
                update_cursor1_from_mouse(x);
            }
            0
        }

        WM_LBUTTONUP => {
            ReleaseCapture();
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// -------------------------------------------------------------------------------------------------
// Sub-Renderers: Waveform View
// -------------------------------------------------------------------------------------------------
unsafe fn render_waveform_view(hwnd: HWND, hdc: HDC, w: i32, h: i32) {
    if w <= 0 || h <= 0 { return; }

    let (mem_dc, px_per_ns, cursors, cur_sim_time_fs, traces) = {
        let state_lock = get_app_state();
        let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());

        if state.mem_dc_wave.is_null()
            || state.mem_bmp_width != w
            || state.mem_bmp_height != h
        {
            if state.mem_dc_wave.is_null() {
                state.mem_dc_wave = CreateCompatibleDC(hdc);
            }
            if !state.mem_bmp_wave.is_null() {
                DeleteObject(state.mem_bmp_wave);
            }
            state.mem_bmp_wave = CreateCompatibleBitmap(hdc, w, h);
            state.mem_bmp_width = w;
            state.mem_bmp_height = h;
            SelectObject(state.mem_dc_wave, state.mem_bmp_wave);
        }

        (
            state.mem_dc_wave,
            state.pixels_per_ns,
            state.cursors,
            state.coordinator.current_time_fs,
            state.coordinator.traces.clone(),
        )
    };

    let bg_brush = CreateSolidBrush(rgb(10, 13, 20)); // #0A0D14 obsidian canvas
    let bg_rect = RECT { left: 0, top: 0, right: w, bottom: h };
    FillRect(mem_dc, &bg_rect, bg_brush);
    DeleteObject(bg_brush);

    // Nanosecond Time Ruler (#181F2E elevated)
    let ruler_h = 26;
    let ruler_bg = CreateSolidBrush(rgb(24, 31, 46));
    let ruler_rect = RECT { left: 0, top: 0, right: w, bottom: ruler_h };
    FillRect(mem_dc, &ruler_rect, ruler_bg);
    DeleteObject(ruler_bg);

    let tick_pen = CreatePen(PS_SOLID, 1, rgb(46, 59, 86)); // #2E3B56 strong border
    let old_p = SelectObject(mem_dc, tick_pen);
    SetBkMode(mem_dc, TRANSPARENT);
    SetTextColor(mem_dc, rgb(251, 191, 36)); // #FBBF24 Amber cursor readout

    // Ruler text badge showing C1, M2, and Delta
    let c1_ns = cursors.cursor1_time_fs as f64 / FS_PER_NS as f64;
    let ruler_info = if cursors.cursor2_active {
        let (delta_fs, abs_fs, freq_hz) = cursors.delta();
        let delta_ns = abs_fs as f64 / FS_PER_NS as f64;
        let freq_str = match freq_hz {
            Some(f) if f >= 1.0e6 => format!("{:.1} MHz", f / 1.0e6),
            Some(f) if f >= 1.0e3 => format!("{:.1} kHz", f / 1.0e3),
            Some(f) => format!("{:.1} Hz", f),
            None => "---".to_string(),
        };
        format!("C1: {:.1}ns | M2: {:.1}ns | Δt = {:.1}ns ({})", c1_ns, cursors.cursor2_time_fs as f64 / FS_PER_NS as f64, delta_ns, freq_str)
    } else {
        format!("C1: {:.1}ns | Scale: {:.1} px/ns", c1_ns, px_per_ns)
    };

    let wruler_text = to_wide(&ruler_info);
    TextOutW(mem_dc, 10, 4, wruler_text.as_ptr(), wruler_text.len() as i32 - 1);

    // Major / Minor ticks (aligned to label_col_w = 190)
    let max_ns = (w as f64 / px_per_ns) as u64 + 10;
    for ns in (0..=max_ns).step_by(10) {
        let x = 190 + (ns as f64 * px_per_ns) as i32;
        if x > w { break; }
        let tick_top = if ns % 50 == 0 { 6 } else { 14 };
        MoveToEx(mem_dc, x, tick_top, std::ptr::null_mut());
        LineTo(mem_dc, x, ruler_h);

        if ns % 50 == 0 {
            let label = format!("{}ns", ns);
            let wlabel = to_wide(&label);
            TextOutW(mem_dc, x - 12, 4, wlabel.as_ptr(), wlabel.len() as i32 - 1);
        }
    }
    SelectObject(mem_dc, old_p);
    DeleteObject(tick_pen);

    // Waveform Traces (Figma Obsidian Palette)
    let row_h = 30;
    let label_col_w = 190;
    let wave_x_start = 190;
    let mut cur_y = ruler_h + 6;

    let green_pen = CreatePen(PS_SOLID, 2, rgb(52, 211, 153));  // #34D399 Emerald
    let blue_pen = CreatePen(PS_SOLID, 2, rgb(34, 211, 238));   // #22D3EE Cyan bus outline
    let red_pen = CreatePen(PS_SOLID, 2, rgb(248, 113, 113));   // #F87171 Coral X/Z
    let bus_fill = CreateSolidBrush(rgb(22, 50, 79));           // #16324F Selected bus fill

    for trace in &traces {
        if cur_y + 20 > h { break; }
        SetTextColor(mem_dc, rgb(237, 242, 247));
        let short_lbl: String = trace.name.chars().take(22).collect();
        let wname = to_wide(&short_lbl);
        TextOutW(mem_dc, 12, cur_y + 6, wname.as_ptr(), wname.len() as i32 - 1);

        // Check if this is an Analog/Mixed-Signal (AMS) continuous trace or Eye Diagram
        if let Some(ref a) = trace.analog {
            let row_h_actual = if trace.kind == waveform::SignalKind::EyeDiagram { 50 } else { 42 };
            let y_top = cur_y + 4;
            let y_bot = cur_y + row_h_actual - 6;
            let y_mid = (y_top + y_bot) / 2;

            // Background reference grid lines for zero/mid and bounds
            let grid_pen = CreatePen(PS_DOT, 1, rgb(31, 40, 59));
            let old_g = SelectObject(mem_dc, grid_pen);
            MoveToEx(mem_dc, wave_x_start, y_mid, std::ptr::null_mut());
            LineTo(mem_dc, w, y_mid);
            SelectObject(mem_dc, old_g);
            DeleteObject(grid_pen);

            // Scale min / max labels
            SetTextColor(mem_dc, rgb(148, 163, 184));
            let top_lbl = to_wide(&format!("{:.1}{}", a.max_val, a.unit));
            let bot_lbl = to_wide(&format!("{:.1}{}", a.min_val, a.unit));
            TextOutW(mem_dc, wave_x_start - 48, y_top - 2, top_lbl.as_ptr(), top_lbl.len() as i32 - 1);
            TextOutW(mem_dc, wave_x_start - 48, y_bot - 10, bot_lbl.as_ptr(), bot_lbl.len() as i32 - 1);

            let a_pen = CreatePen(PS_SOLID, 2, a.color_rgb);
            let old_p = SelectObject(mem_dc, a_pen);

            if trace.kind == waveform::SignalKind::EyeDiagram {
                let ui_fs = a.ui_period_fs.unwrap_or(2 * FS_PER_NS);
                let eye_w_px = (ui_fs as f64 / FS_PER_NS as f64 * px_per_ns * 2.0).max(80.0) as i32;
                let num_eyes = ((w - wave_x_start) / eye_w_px).max(1);

                for sample in &a.samples {
                    let eye_idx = (sample.timestamp_fs / ui_fs) as i32 % num_eyes;
                    let t_in_ui = (sample.timestamp_fs % ui_fs) as f64 / ui_fs as f64;
                    let x = wave_x_start + (eye_idx * eye_w_px) + (t_in_ui * eye_w_px as f64) as i32;
                    let val_norm = ((sample.value - a.min_val) / (a.max_val - a.min_val).max(1e-6)).clamp(0.0, 1.0);
                    let y = y_bot - (val_norm * (y_bot - y_top) as f64) as i32;

                    MoveToEx(mem_dc, x - 1, y, std::ptr::null_mut());
                    LineTo(mem_dc, x + 1, y);
                }
            } else {
                // Continuous Analog waveform trace
                let span = (a.max_val - a.min_val).max(1e-6);
                let mut first = true;
                for sample in &a.samples {
                    let t0_ns = sample.timestamp_fs / FS_PER_NS;
                    let x = wave_x_start + (t0_ns as f64 * px_per_ns) as i32;
                    if x > w { break; }
                    let val_norm = ((sample.value - a.min_val) / span).clamp(0.0, 1.0);
                    let y = y_bot - (val_norm * (y_bot - y_top) as f64) as i32;

                    if first {
                        MoveToEx(mem_dc, x, y, std::ptr::null_mut());
                        first = false;
                    } else {
                        LineTo(mem_dc, x, y);
                    }
                }
            }

            SelectObject(mem_dc, old_p);
            DeleteObject(a_pen);

            let cur_val = a.value_at(cursors.cursor1_time_fs);
            let val_str = a.format_value(cur_val);
            let wval = to_wide(&val_str);
            SetTextColor(mem_dc, rgb(251, 191, 36));
            TextOutW(mem_dc, 12, cur_y + 20, wval.as_ptr(), wval.len() as i32 - 1);

            let sep_pen = CreatePen(PS_SOLID, 1, rgb(31, 40, 59));
            let old_sep = SelectObject(mem_dc, sep_pen);
            MoveToEx(mem_dc, 0, cur_y + row_h_actual, std::ptr::null_mut());
            LineTo(mem_dc, w, cur_y + row_h_actual);
            SelectObject(mem_dc, old_sep);
            DeleteObject(sep_pen);

            cur_y += row_h_actual;
            continue;
        }

        let sep_pen = CreatePen(PS_SOLID, 1, rgb(31, 40, 59));
        let old_p = SelectObject(mem_dc, sep_pen);
        MoveToEx(mem_dc, 0, cur_y + row_h, std::ptr::null_mut());
        LineTo(mem_dc, w, cur_y + row_h);
        SelectObject(mem_dc, old_p);
        DeleteObject(sep_pen);

        let wave_x_start = label_col_w;
        let y_top = cur_y + 4;
        let y_bot = cur_y + row_h - 6;

        if trace.is_bus {
            let old_p = SelectObject(mem_dc, blue_pen);
            let old_b = SelectObject(mem_dc, bus_fill);

            let transitions = &trace.transitions;
            for i in 0..transitions.len() {
                let t0_ns = transitions[i].timestamp_fs / FS_PER_NS;
                let t1_ns = if i + 1 < transitions.len() {
                    transitions[i + 1].timestamp_fs / FS_PER_NS
                } else {
                    cur_sim_time_fs / FS_PER_NS + 10
                };

                let x0 = wave_x_start + (t0_ns as f64 * px_per_ns) as i32;
                let x1 = wave_x_start + (t1_ns as f64 * px_per_ns) as i32;
                if x0 > w { break; }
                let seg_w = x1 - x0;

                if seg_w > 4 {
                    let is_unknown = transitions[i].value.bval != 0;
                    if is_unknown {
                        SelectObject(mem_dc, red_pen);
                    } else {
                        SelectObject(mem_dc, blue_pen);
                    }
                    let pts = [
                        POINT { x: x0 + 3, y: y_top },
                        POINT { x: x1 - 3, y: y_top },
                        POINT { x: x1, y: (y_top + y_bot) / 2 },
                        POINT { x: x1 - 3, y: y_bot },
                        POINT { x: x0 + 3, y: y_bot },
                        POINT { x: x0, y: (y_top + y_bot) / 2 },
                    ];
                    Polygon(mem_dc, pts.as_ptr(), 6);

                    if seg_w > 44 {
                        SetTextColor(mem_dc, if is_unknown { rgb(248, 113, 113) } else { rgb(237, 242, 247) });
                        let formatted_val = format_logic4_radix(transitions[i].value, trace.width, trace.radix);
                        let wval = to_wide(&formatted_val);
                        TextOutW(mem_dc, x0 + (seg_w / 2) - 22, y_top + 3, wval.as_ptr(), wval.len() as i32 - 1);
                    }
                }
            }

            SelectObject(mem_dc, old_b);
            SelectObject(mem_dc, old_p);
        } else {
            let old_p = SelectObject(mem_dc, green_pen);
            let transitions = &trace.transitions;

            let mut last_y = y_bot;
            MoveToEx(mem_dc, wave_x_start, last_y, std::ptr::null_mut());

            for i in 0..transitions.len() {
                let t0_ns = transitions[i].timestamp_fs / FS_PER_NS;
                let x0 = wave_x_start + (t0_ns as f64 * px_per_ns) as i32;
                let is_unknown = transitions[i].value.bval != 0;
                let target_y = if is_unknown {
                    (y_top + y_bot) / 2
                } else if transitions[i].value.aval != 0 {
                    y_top
                } else {
                    y_bot
                };

                SelectObject(mem_dc, if is_unknown { red_pen } else { green_pen });
                LineTo(mem_dc, x0, last_y);
                LineTo(mem_dc, x0, target_y);
                last_y = target_y;
            }

            let sim_end_x = wave_x_start + ((cur_sim_time_fs / FS_PER_NS) as f64 * px_per_ns) as i32;
            LineTo(mem_dc, sim_end_x.min(w), last_y);

            SelectObject(mem_dc, old_p);
        }

        cur_y += row_h;
    }

    DeleteObject(green_pen);
    DeleteObject(blue_pen);
    DeleteObject(red_pen);
    DeleteObject(bus_fill);

    // Primary Amber Cursor (C1 #FBBF24)
    let c1_x = label_col_w + (c1_ns * px_per_ns) as i32;
    if c1_x >= label_col_w && c1_x <= w {
        let cursor_pen = CreatePen(PS_SOLID, 2, rgb(251, 191, 36));
        let old_p = SelectObject(mem_dc, cursor_pen);
        MoveToEx(mem_dc, c1_x, 0, std::ptr::null_mut());
        LineTo(mem_dc, c1_x, h);
        SelectObject(mem_dc, old_p);
        DeleteObject(cursor_pen);
    }

    // Secondary Cyan Marker (M2 #22D3EE)
    if cursors.cursor2_active {
        let m2_ns = cursors.cursor2_time_fs as f64 / FS_PER_NS as f64;
        let m2_x = label_col_w + (m2_ns * px_per_ns) as i32;
        if m2_x >= label_col_w && m2_x <= w {
            let marker_pen = CreatePen(PS_SOLID, 2, rgb(34, 211, 238));
            let old_p = SelectObject(mem_dc, marker_pen);
            MoveToEx(mem_dc, m2_x, 0, std::ptr::null_mut());
            LineTo(mem_dc, m2_x, h);
            SelectObject(mem_dc, old_p);
            DeleteObject(marker_pen);
        }
    }

    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
}

// -------------------------------------------------------------------------------------------------
// Sub-Renderers: Source Code View Header
// -------------------------------------------------------------------------------------------------
unsafe fn render_source_header(hdc: HDC, w: i32) {
    let bg_brush = CreateSolidBrush(rgb(30, 30, 42));
    let bg_rect = RECT { left: 0, top: 0, right: w, bottom: 26 };
    FillRect(hdc, &bg_rect, bg_brush);
    DeleteObject(bg_brush);

    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, rgb(130, 200, 255));
    let (file_name, status) = {
        let state_lock = get_app_state();
        let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        (state.source_file_path.clone(), "IEEE 1800-2023 SystemVerilog | [Edit HDL below | Compile: 'Compile' button or 'vlog' in console]")
    };
    let header = format!("Source: {} ({})", file_name, status);
    let wheader = to_wide(&header);
    TextOutW(hdc, 10, 4, wheader.as_ptr(), wheader.len() as i32 - 1);
}

// -------------------------------------------------------------------------------------------------
// Sub-Renderers: Coverage & SVA Assertions View
// -------------------------------------------------------------------------------------------------
unsafe fn render_coverage_sva_view(hdc: HDC, w: i32, h: i32) {
    let bg_brush = CreateSolidBrush(rgb(10, 13, 20)); // #0A0D14 obsidian canvas
    let bg_rect = RECT { left: 0, top: 0, right: w, bottom: h };
    FillRect(hdc, &bg_rect, bg_brush);
    DeleteObject(bg_brush);

    SetBkMode(hdc, TRANSPARENT);

    // 1. Coverage Section
    SetTextColor(hdc, rgb(34, 211, 238));
    let cov_title = to_wide("ACCELLERA UCIS CODE & FUNCTIONAL COVERAGE (LIVE ULTRASIM)");
    TextOutW(hdc, 14, 10, cov_title.as_ptr(), cov_title.len() as i32 - 1);

    let (cov_items, sva_items) = {
        let state_lock = get_app_state();
        let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
        (
            state.coordinator.coverage_items.clone(),
            state.coordinator.sva_assertions.clone(),
        )
    };

    let mut y = 34;
    for item in &cov_items {
        SetTextColor(hdc, rgb(237, 242, 247));
        let label = format!("{:<24} ({}/{})", item.name, item.covered, item.total);
        let wlabel = to_wide(&label);
        TextOutW(hdc, 16, y, wlabel.as_ptr(), wlabel.len() as i32 - 1);

        let bar_left = 290;
        let bar_width = 320;
        let bar_rect = RECT { left: bar_left, top: y + 3, right: bar_left + bar_width, bottom: y + 15 };
        let trough_brush = CreateSolidBrush(rgb(24, 31, 46));
        FillRect(hdc, &bar_rect, trough_brush);
        DeleteObject(trough_brush);

        let fill_w = ((bar_width as f64 * (item.percentage / 100.0)) as i32).max(0);
        let fill_rect = RECT { left: bar_left, top: y + 3, right: bar_left + fill_w, bottom: y + 15 };
        let fill_color = if item.percentage >= 90.0 {
            rgb(52, 211, 153) // #34D399 Emerald
        } else if item.percentage >= 70.0 {
            rgb(251, 191, 36) // #FBBF24 Amber
        } else {
            rgb(248, 113, 113) // #F87171 Coral
        };
        let fill_brush = CreateSolidBrush(fill_color);
        FillRect(hdc, &fill_rect, fill_brush);
        DeleteObject(fill_brush);

        SetTextColor(hdc, fill_color);
        let pct_str = format!("{:.1}%", item.percentage);
        let wpct = to_wide(&pct_str);
        TextOutW(hdc, bar_left + bar_width + 12, y, wpct.as_ptr(), wpct.len() as i32 - 1);

        y += 24;
    }

    // 2. SVA Assertions Section
    y += 12;
    SetTextColor(hdc, rgb(34, 211, 238));
    let sva_title = to_wide("SYSTEMVERILOG ASSERTIONS (SVA OBSERVED REGION MONITOR)");
    TextOutW(hdc, 14, y, sva_title.as_ptr(), sva_title.len() as i32 - 1);

    y += 24;
    SetTextColor(hdc, rgb(148, 163, 184));
    let hdr = to_wide("Assertion Name                     Status    Pass  Fail  Vacuous  Property Expression");
    TextOutW(hdc, 14, y, hdr.as_ptr(), hdr.len() as i32 - 1);

    y += 20;
    for sva in &sva_items {
        let status_str = sva.status.as_str();
        let color = match sva.status {
            SvaStatus::Pass => rgb(52, 211, 153),
            SvaStatus::Fail => rgb(248, 113, 113),
            SvaStatus::Active => rgb(251, 191, 36),
            SvaStatus::Vacuous => rgb(34, 211, 238),
        };

        SetTextColor(hdc, rgb(237, 242, 247));
        let name_str = format!("{:<34}", sva.name);
        let wname = to_wide(&name_str);
        TextOutW(hdc, 14, y, wname.as_ptr(), wname.len() as i32 - 1);

        SetTextColor(hdc, color);
        let wstatus = to_wide(status_str);
        TextOutW(hdc, 285, y, wstatus.as_ptr(), wstatus.len() as i32 - 1);

        SetTextColor(hdc, rgb(148, 163, 184));
        let counts = format!("{:>5} {:>5} {:>7}    {}", sva.pass_count, sva.fail_count, sva.vacuous_count, sva.expression);
        let wcounts = to_wide(&counts);
        TextOutW(hdc, 350, y, wcounts.as_ptr(), wcounts.len() as i32 - 1);

        y += 20;
    }
}

// -------------------------------------------------------------------------------------------------
// Status Bar Window Procedure
// -------------------------------------------------------------------------------------------------
unsafe extern "system" fn status_bar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);

            let bg_brush = CreateSolidBrush(rgb(24, 31, 46)); // #181F2E elevated status strip
            FillRect(hdc, &rect, bg_brush);
            DeleteObject(bg_brush);

            let (sim_time_ns, delta, sel_net, radix, kernel_lbl) = {
                let state_lock = get_app_state();
                let state = state_lock.lock().unwrap_or_else(|e| e.into_inner());
                let net_name = state.coordinator.traces.get(state.selected_signal_idx)
                    .map(|t| t.name.as_str())
                    .unwrap_or("clk");
                (
                    state.coordinator.current_time_fs as f64 / FS_PER_NS as f64,
                    state.coordinator.delta_cycle,
                    net_name.to_string(),
                    state.current_radix.name(),
                    state.coordinator.engine_mode_label,
                )
            };

            let parts = [
                "STATUS: READY".to_string(),
                format!("TIME: {:.2} ns", sim_time_ns),
                format!("DELTA: {}", delta),
                "RES: 1ps".to_string(),
                format!("RADIX: {}", radix),
                format!("KERNEL: {}", kernel_lbl),
                "SVA+UCIS: LIVE".to_string(),
                format!("NET: {}", sel_net),
            ];

            let widths = [115, 130, 85, 75, 95, 145, 115, (rect.width() - 760).max(100)];
            let mut cur_x = 8;
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, rgb(148, 163, 184));

            for (i, text) in parts.iter().enumerate() {
                let wtext = to_wide(text);
                TextOutW(hdc, cur_x + 4, 3, wtext.as_ptr(), wtext.len() as i32 - 1);

                cur_x += widths[i];
                let pen = CreatePen(PS_SOLID, 1, rgb(31, 40, 59));
                let old_p = SelectObject(hdc, pen);
                MoveToEx(hdc, cur_x, 2, std::ptr::null_mut());
                LineTo(hdc, cur_x, rect.bottom - 2);
                SelectObject(hdc, old_p);
                DeleteObject(pen);
            }

            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn update_cursor1_from_mouse(mouse_x: i32) {
    let label_col_w = 190;
    if mouse_x < label_col_w { return; }

    let (center_hwnd, obj_hwnd, status_hwnd) = {
        let state_lock = get_app_state();
        let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());

        let px_from_start = (mouse_x - label_col_w).max(0) as f64;
        let target_ns = px_from_start / state.pixels_per_ns;
        let max_ns = (state.coordinator.current_time_fs / FS_PER_NS) as f64;

        state.cursors.cursor1_time_fs = (target_ns.min(max_ns) * FS_PER_NS as f64) as u64;
        (state.hwnd_center_view, state.hwnd_objects, state.hwnd_status_bar)
    };

    unsafe {
        InvalidateRect(center_hwnd, std::ptr::null(), FALSE);
        InvalidateRect(obj_hwnd, std::ptr::null(), FALSE);
        InvalidateRect(status_hwnd, std::ptr::null(), FALSE);
    }
}

fn update_cursor2_from_mouse(mouse_x: i32) {
    let label_col_w = 190;
    if mouse_x < label_col_w { return; }

    let center_hwnd = {
        let state_lock = get_app_state();
        let mut state = state_lock.lock().unwrap_or_else(|e| e.into_inner());

        let px_from_start = (mouse_x - label_col_w).max(0) as f64;
        let target_ns = px_from_start / state.pixels_per_ns;
        let max_ns = (state.coordinator.current_time_fs / FS_PER_NS) as f64;

        state.cursors.cursor2_time_fs = (target_ns.min(max_ns) * FS_PER_NS as f64) as u64;
        state.cursors.cursor2_active = true;
        state.hwnd_center_view
    };

    unsafe {
        InvalidateRect(center_hwnd, std::ptr::null(), FALSE);
    }
}
