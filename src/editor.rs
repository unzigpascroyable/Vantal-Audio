use std::any::Any;
use std::borrow::Cow;
use std::ffi::c_ulong;
use std::num::NonZeroIsize;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr::NonNull;
#[cfg(not(target_os = "windows"))]
use std::sync::atomic::AtomicBool;
#[cfg(target_os = "macos")]
use std::sync::atomic::Ordering;
use std::sync::Arc;

use nih_plug::prelude::{Editor, GuiContext, ParentWindowHandle};
use raw_window_handle::{
    AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle,
    WindowHandle, XlibWindowHandle,
};
#[cfg(target_os = "macos")]
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::http::{header, Request, Response};
#[cfg(target_os = "macos")]
use wry::{Rect, WebContext, WebView, WebViewBuilder};

use crate::dsp::worker::{SharedState, UiCommand};
use crate::model::MetaResponse;

const WINDOW_WIDTH: u32 = 1180;
const WINDOW_HEIGHT: u32 = 720;
const INDEX_HTML: &str = include_str!("ui/index.html");

pub struct VantalEditor {
    shared: Arc<SharedState>,
}

impl VantalEditor {
    pub fn new(shared: Arc<SharedState>) -> Self {
        Self { shared }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn shared_webview_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vantal")
        .join("WebView2");

    #[cfg(not(target_os = "windows"))]
    let base = std::env::temp_dir().join("vantal_webview_data");

    let _ = std::fs::create_dir_all(&base);
    base
}

#[allow(dead_code)]
struct ParentHandleWrapper(ParentWindowHandle);

impl HasWindowHandle for ParentHandleWrapper {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        match self.0 {
            ParentWindowHandle::Win32Hwnd(hwnd) => {
                let nz = NonZeroIsize::new(hwnd as isize).ok_or(HandleError::Unavailable)?;
                let handle = Win32WindowHandle::new(nz);
                // SAFETY: The host keeps the parent HWND alive for the editor lifetime.
                Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
            }
            ParentWindowHandle::AppKitNsView(ns_view) => {
                let ptr = NonNull::new(ns_view).ok_or(HandleError::Unavailable)?;
                let handle = AppKitWindowHandle::new(ptr);
                // SAFETY: The host keeps the parent NSView alive for the editor lifetime.
                Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
            }
            ParentWindowHandle::X11Window(window) => {
                let handle = XlibWindowHandle::new(window as c_ulong);
                // SAFETY: The host keeps the parent X11 window alive for the editor lifetime.
                Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Xlib(handle)) })
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod win32_deferred {
    use std::borrow::Cow;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::num::NonZeroIsize;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, OnceLock};

    use parking_lot::Mutex;
    use raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
    };
    use wry::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
    use wry::{Rect, WebContext, WebView, WebViewBuilder};

    use super::{
        build_response, error_response, handle_protocol_request, shared_webview_data_dir,
        WINDOW_HEIGHT, WINDOW_WIDTH,
    };
    use crate::dsp::worker::SharedState;

    pub type HWND = *mut c_void;
    type HINSTANCE = *mut c_void;
    type HMENU = *mut c_void;
    type BOOL = i32;
    type TIMERPROC = unsafe extern "system" fn(HWND, u32, usize, u32);

    #[repr(C)]
    struct RECT {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    const WS_EX_CONTROLPARENT: u32 = 0x0001_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CLIPCHILDREN: u32 = 0x0200_0000;
    const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
    const SS_BLACKRECT: u32 = 0x0000_0004;
    const SW_HIDE: i32 = 0;

    // Built-in Windows "STATIC" class (WndProc lives in user32.dll, never in Vantal.vst3)
    const STATIC_CLASS: [u16; 7] = [
        b'S' as u16,
        b'T' as u16,
        b'A' as u16,
        b'T' as u16,
        b'I' as u16,
        b'C' as u16,
        0,
    ];

    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            hwnd_parent: HWND,
            h_menu: HMENU,
            h_instance: HINSTANCE,
            lp_param: *mut c_void,
        ) -> HWND;
        fn DestroyWindow(hwnd: HWND) -> BOOL;
        fn GetClientRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
        fn GetParent(hwnd: HWND) -> HWND;
        fn IsWindow(hwnd: HWND) -> BOOL;
        fn MoveWindow(
            hwnd: HWND,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            b_repaint: BOOL,
        ) -> BOOL;
        fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
        fn SetTimer(
            hwnd: HWND,
            n_id_event: usize,
            u_elapse: u32,
            lp_timer_func: Option<TIMERPROC>,
        ) -> usize;
        fn KillTimer(hwnd: HWND, u_id_event: usize) -> BOOL;
    }

    struct StaticHwndRef(HWND);

    impl HasWindowHandle for StaticHwndRef {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let nz = NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?;
            let handle = Win32WindowHandle::new(nz);
            // SAFETY: The built-in STATIC child HWND is validated via IsWindow before attach.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
        }
    }

    struct ActiveWebView {
        webview: Option<WebView>,
        web_context: Option<WebContext>,
    }

    // SAFETY: WebView2 COM objects are always created and dropped on the host's main GUI thread.
    unsafe impl Send for ActiveWebView {}

    impl ActiveWebView {
        fn teardown(mut self) {
            if let Some(wv) = self.webview.take() {
                let _ = catch_unwind(AssertUnwindSafe(move || {
                    let _ = wv.set_visible(false);
                    drop(wv);
                }));
            }
            if let Some(ctx) = self.web_context.take() {
                let _ = catch_unwind(AssertUnwindSafe(move || {
                    drop(ctx);
                }));
            }
        }
    }

    struct PendingInit {
        alive: Arc<AtomicBool>,
        in_build: Arc<AtomicBool>,
        shared: Arc<SharedState>,
        slot: Arc<Mutex<Option<ActiveWebView>>>,
    }

    static NEXT_TIMER_ID: AtomicUsize = AtomicUsize::new(4096);
    static PENDING_INITS: OnceLock<Mutex<HashMap<usize, PendingInit>>> = OnceLock::new();

    fn pending_map() -> &'static Mutex<HashMap<usize, PendingInit>> {
        PENDING_INITS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn destroy_hwnd_safe(hwnd: HWND) {
        if !hwnd.is_null() {
            unsafe {
                if IsWindow(hwnd) != 0 {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
    }

    pub struct DeferredWin32EditorHandle {
        timer_id: usize,
        child_hwnd: isize,
        alive: Arc<AtomicBool>,
        in_build: Arc<AtomicBool>,
        slot: Arc<Mutex<Option<ActiveWebView>>>,
    }

    // SAFETY: Host DAWs always spawn and drop editor handles on the main GUI thread.
    unsafe impl Send for DeferredWin32EditorHandle {}

    impl Drop for DeferredWin32EditorHandle {
        fn drop(&mut self) {
            self.alive.store(false, Ordering::Release);
            let _ = pending_map().lock().remove(&self.timer_id);

            let hwnd = self.child_hwnd as HWND;
            if !hwnd.is_null() {
                unsafe {
                    if IsWindow(hwnd) != 0 {
                        let _ = KillTimer(hwnd, self.timer_id);
                    }
                }
            }

            if let Some(active) = self.slot.lock().take() {
                active.teardown();
            }

            // If Drop was re-entered during WebViewBuilder::build_as_child's nested message pump,
            // let init_timer_proc destroy the child HWND right after build_as_child unwinds.
            if !self.in_build.load(Ordering::Acquire) {
                destroy_hwnd_safe(hwnd);
            }
        }
    }

    /// Creates an isolated dark built-in `"STATIC"` child HWND (`SS_BLACKRECT`) and defers WebView2
    /// initialization by 10 ms via a Win32 timer so `IPlugView::attached()` returns immediately to FL Studio before
    /// `TPluginForm` finishes constructing.
    pub fn spawn_deferred(
        parent_hwnd: HWND,
        shared: Arc<SharedState>,
    ) -> Option<DeferredWin32EditorHandle> {
        unsafe {
            if parent_hwnd.is_null() || IsWindow(parent_hwnd) == 0 {
                return None;
            }

            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let (w, h) = if GetClientRect(parent_hwnd, &mut rect) != 0
                && (rect.right - rect.left) > 32
                && (rect.bottom - rect.top) > 32
            {
                (rect.right - rect.left, rect.bottom - rect.top)
            } else {
                (WINDOW_WIDTH as i32, WINDOW_HEIGHT as i32)
            };

            let child_hwnd = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                STATIC_CLASS.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | SS_BLACKRECT,
                0,
                0,
                w,
                h,
                parent_hwnd,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );

            if child_hwnd.is_null() {
                return None;
            }

            let timer_id = NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed);
            let alive = Arc::new(AtomicBool::new(true));
            let in_build = Arc::new(AtomicBool::new(false));
            let slot = Arc::new(Mutex::new(None));

            pending_map().lock().insert(
                timer_id,
                PendingInit {
                    alive: alive.clone(),
                    in_build: in_build.clone(),
                    shared,
                    slot: slot.clone(),
                },
            );

            let res = SetTimer(child_hwnd, timer_id, 10, Some(init_timer_proc));
            if res == 0 {
                let _ = pending_map().lock().remove(&timer_id);
                destroy_hwnd_safe(child_hwnd);
                return None;
            }

            Some(DeferredWin32EditorHandle {
                timer_id,
                child_hwnd: child_hwnd as isize,
                alive,
                in_build,
                slot,
            })
        }
    }

    unsafe extern "system" fn init_timer_proc(
        hwnd: HWND,
        _msg: u32,
        id_event: usize,
        _time: u32,
    ) {
        let _ = KillTimer(hwnd, id_event);

        let Some(pending) = pending_map().lock().remove(&id_event) else {
            return;
        };

        let _ = catch_unwind(AssertUnwindSafe(move || {
            if !pending.alive.load(Ordering::Acquire) || hwnd.is_null() || IsWindow(hwnd) == 0 {
                return;
            }

            let parent = GetParent(hwnd);
            if parent.is_null() || IsWindow(parent) == 0 {
                return;
            }

            // Now that FL Studio finished constructing and DPI-sizing TPluginForm, match its exact client rect
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let bounds = if GetClientRect(parent, &mut rect) != 0
                && (rect.right - rect.left) > 32
                && (rect.bottom - rect.top) > 32
            {
                let pw = rect.right - rect.left;
                let ph = rect.bottom - rect.top;
                let _ = MoveWindow(hwnd, 0, 0, pw, ph, 1);
                Rect {
                    position: PhysicalPosition::new(0_i32, 0_i32).into(),
                    size: PhysicalSize::new(pw as u32, ph as u32).into(),
                }
            } else {
                Rect {
                    position: LogicalPosition::new(0.0, 0.0).into(),
                    size: LogicalSize::new(WINDOW_WIDTH as f64, WINDOW_HEIGHT as f64).into(),
                }
            };

            let data_dir = shared_webview_data_dir();
            let mut web_context = WebContext::new(Some(data_dir));
            let shared_proto = pending.shared.clone();
            let alive_proto = pending.alive.clone();

            let builder = WebViewBuilder::with_web_context(&mut web_context)
                .with_bounds(bounds)
                .with_background_color((17, 17, 16, 255))
                .with_devtools(cfg!(debug_assertions))
                .with_custom_protocol("vantal".to_string(), move |_webview_id, request| {
                    if !alive_proto.load(Ordering::Acquire) {
                        return build_response(
                            200,
                            "application/json",
                            Cow::Borrowed(b"{}".as_slice()),
                        );
                    }
                    match catch_unwind(AssertUnwindSafe(|| {
                        handle_protocol_request(&shared_proto, request)
                    })) {
                        Ok(resp) => resp,
                        Err(_) => error_response(500, "Internal UI handler error"),
                    }
                })
                .with_url("http://vantal.localhost/");

            let host_ref = StaticHwndRef(hwnd);
            pending.in_build.store(true, Ordering::Release);
            let build_res = builder.build_as_child(&host_ref);
            pending.in_build.store(false, Ordering::Release);

            match build_res {
                Ok(webview) => {
                    let active = ActiveWebView {
                        webview: Some(webview),
                        web_context: Some(web_context),
                    };

                    // If the window was closed while build_as_child was spinning its message pump,
                    // tear down cleanly right now and destroy the deferred child HWND.
                    if !pending.alive.load(Ordering::Acquire) || IsWindow(hwnd) == 0 {
                        active.teardown();
                        destroy_hwnd_safe(hwnd);
                    } else {
                        *pending.slot.lock() = Some(active);
                    }
                }
                Err(err) => {
                    eprintln!("Vantal WebView init failed: {err}");
                    drop(web_context);
                    if !pending.alive.load(Ordering::Acquire) {
                        destroy_hwnd_safe(hwnd);
                    }
                }
            }
        }));
    }
}

#[cfg(target_os = "macos")]
struct MacWebViewHandle {
    alive: Arc<AtomicBool>,
    webview: Option<WebView>,
    web_context: Option<WebContext>,
}

#[cfg(target_os = "macos")]
impl Drop for MacWebViewHandle {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        if let Some(wv) = self.webview.take() {
            let _ = catch_unwind(AssertUnwindSafe(move || {
                let _ = wv.set_visible(false);
                drop(wv);
            }));
        }
        if let Some(ctx) = self.web_context.take() {
            let _ = catch_unwind(AssertUnwindSafe(move || {
                drop(ctx);
            }));
        }
    }
}

#[cfg(target_os = "macos")]
unsafe impl Send for MacWebViewHandle {}

impl Editor for VantalEditor {
    fn spawn(
        &self,
        parent: ParentWindowHandle,
        _context: Arc<dyn GuiContext>,
    ) -> Box<dyn Any + Send> {
        self.shared.hydrate_from_params_if_needed();

        #[cfg(target_os = "windows")]
        {
            let shared = self.shared.clone();
            match catch_unwind(AssertUnwindSafe(move || -> Box<dyn Any + Send> {
                let ParentWindowHandle::Win32Hwnd(raw_hwnd) = parent else {
                    return Box::new(());
                };
                match win32_deferred::spawn_deferred(raw_hwnd, shared) {
                    Some(handle) => Box::new(handle),
                    None => Box::new(()),
                }
            })) {
                Ok(handle) => handle,
                Err(_) => Box::new(()),
            }
        }

        #[cfg(target_os = "macos")]
        {
            let shared_proto = self.shared.clone();
            match catch_unwind(AssertUnwindSafe(move || -> Box<dyn Any + Send> {
                let parent_wrapper = ParentHandleWrapper(parent);
                let data_dir = shared_webview_data_dir();
                let mut web_context = WebContext::new(Some(data_dir));

                let bounds = Rect {
                    position: LogicalPosition::new(0.0, 0.0).into(),
                    size: LogicalSize::new(WINDOW_WIDTH as f64, WINDOW_HEIGHT as f64).into(),
                };

                let alive = Arc::new(AtomicBool::new(true));
                let alive_proto = alive.clone();

                let builder = WebViewBuilder::with_web_context(&mut web_context)
                    .with_bounds(bounds)
                    .with_background_color((17, 17, 16, 255))
                    .with_devtools(cfg!(debug_assertions))
                    .with_custom_protocol("vantal".to_string(), move |_webview_id, request| {
                        if !alive_proto.load(Ordering::Acquire) {
                            return build_response(
                                200,
                                "application/json",
                                Cow::Borrowed(b"{}".as_slice()),
                            );
                        }
                        match catch_unwind(AssertUnwindSafe(|| {
                            handle_protocol_request(&shared_proto, request)
                        })) {
                            Ok(resp) => resp,
                            Err(_) => error_response(500, "Internal UI handler error"),
                        }
                    })
                    .with_url("vantal://localhost/");

                match builder.build_as_child(&parent_wrapper) {
                    Ok(webview) => Box::new(MacWebViewHandle {
                        alive,
                        webview: Some(webview),
                        web_context: Some(web_context),
                    }),
                    Err(err) => {
                        eprintln!("Vantal WebView init failed: {err}");
                        Box::new(())
                    }
                }
            })) {
                Ok(handle) => handle,
                Err(_) => Box::new(()),
            }
        }

        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let _ = ParentHandleWrapper(parent);
            let _ = handle_protocol_request;
            let _ = (INDEX_HTML, catch_unwind, AssertUnwindSafe(()), AtomicBool::new(false), PathBuf::new());
            Box::new(())
        }
    }

    fn size(&self) -> (u32, u32) {
        (WINDOW_WIDTH, WINDOW_HEIGHT)
    }

    fn set_scale_factor(&self, _factor: f32) -> bool {
        false
    }

    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {}

    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {}

    fn param_values_changed(&self) {}
}

fn handle_protocol_request(
    shared: &Arc<SharedState>,
    request: Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let path = request.uri().path();

    match path {
        "/" | "/index.html" => build_response(
            200,
            "text/html; charset=utf-8",
            Cow::Borrowed(INDEX_HTML.as_bytes()),
        ),
        "/api/meta" => {
            let meta = MetaResponse::build();
            json_response(200, &meta)
        }
        "/api/state" => {
            let state = shared.build_state_response();
            json_response(200, &state)
        }
        "/api/peaks" => {
            let peaks = shared.build_peaks_response();
            json_response(200, &peaks)
        }
        "/api/beat_peaks" => {
            let peaks = shared.build_beat_peaks_response();
            json_response(200, &peaks)
        }
        "/api/load_wav" => {
            let filename = extract_filename(&request);
            match shared.load_wav_bytes(request.body(), filename) {
                Ok(state) => json_response(200, &state),
                Err(msg) => error_response(400, &msg),
            }
        }
        "/api/load_beat" => {
            let filename = extract_filename(&request);
            match shared.load_beat_bytes(request.body(), filename) {
                Ok(state) => json_response(200, &state),
                Err(msg) => error_response(400, &msg),
            }
        }
        "/api/cmd" => match serde_json::from_slice::<UiCommand>(request.body()) {
            Ok(cmd) => match shared.handle_command(cmd) {
                Ok(state) => json_response(200, &state),
                Err(msg) => error_response(400, &msg),
            },
            Err(err) => error_response(400, &format!("Invalid command payload: {err}")),
        },
        _ => error_response(404, "Not found"),
    }
}

fn extract_filename(request: &Request<Vec<u8>>) -> String {
    if let Some(val) = request.headers().get("x-filename") {
        if let Ok(s) = val.to_str() {
            let decoded = percent_decode(s);
            if !decoded.trim().is_empty() {
                return decoded;
            }
        }
    }
    if let Some(query) = request.uri().query() {
        for pair in query.split('&') {
            if let Some(raw) = pair.strip_prefix("name=") {
                let decoded = percent_decode(raw);
                if !decoded.trim().is_empty() {
                    return decoded;
                }
            }
        }
    }
    "imported.wav".to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = hex_val(bytes[i + 1]);
            let h2 = hex_val(bytes[i + 2]);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push((a << 4) | b);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn build_response(
    status: u16,
    content_type: &str,
    body: Cow<'static, [u8]>,
) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(body)
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(b"Response build error".as_slice())))
}

fn json_response<T: serde::Serialize>(status: u16, value: &T) -> Response<Cow<'static, [u8]>> {
    match serde_json::to_vec(value) {
        Ok(bytes) => build_response(status, "application/json", Cow::Owned(bytes)),
        Err(err) => error_response(500, &format!("JSON serialization error: {err}")),
    }
}

fn error_response(status: u16, msg: &str) -> Response<Cow<'static, [u8]>> {
    let payload = serde_json::json!({ "error": msg });
    let bytes = serde_json::to_vec(&payload)
        .unwrap_or_else(|_| br#"{"error":"unknown"}"#.to_vec());
    build_response(status, "application/json", Cow::Owned(bytes))
}
