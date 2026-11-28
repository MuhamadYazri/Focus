use std::borrow::Cow;
use std::sync::Arc;

use gpui::{
    px, size, App, AppContext, Bounds, Entity, Global, Pixels, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions,
};
use gpui_base::Root;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use tokio::sync::RwLock;

use crate::data::{storage::DesktopStorage, sync_server::SyncServerState};
use crate::service::{audio::DesktopAudioEngine, timer::DesktopTimerEngine};
use crate::ui::model::FocusModel;
use crate::ui::workspace::WorkspaceView;

#[derive(Clone)]
pub struct GlobalFocusModel(pub Entity<FocusModel>);
impl Global for GlobalFocusModel {}

fn register_inter_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Bold.ttf")),
    ];
    let _ = cx.text_system().add_fonts(fonts);
}

pub fn launch_focus_app(
    storage: Arc<RwLock<DesktopStorage>>,
    timer_engine: Arc<DesktopTimerEngine>,
    sync_state: Arc<SyncServerState>,
    audio_engine: Arc<DesktopAudioEngine>,
    rt_handle: tokio::runtime::Handle,
) {
    gpui_platform::application().run(move |cx: &mut App| {
        register_inter_fonts(cx);
        gpui_base::init(cx);

        let model = cx.new(|cx| {
            FocusModel::new(
                storage.clone(),
                timer_engine.clone(),
                sync_state.clone(),
                audio_engine.clone(),
                rt_handle.clone(),
                cx,
            )
        });
        cx.set_global(GlobalFocusModel(model));
        open_workspace_window(cx);
    });
}

pub fn open_workspace_window(cx: &mut App) {
    let model = cx.global::<GlobalFocusModel>().0.clone();
    let display_bounds = cx
        .primary_display()
        .or_else(|| cx.displays().first().cloned())
        .map(|d| d.bounds());
    let single_monitor_bounds = query_active_x11_monitor_bounds(display_bounds).or(display_bounds);
    let fallback_bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    let active_bounds = single_monitor_bounds.unwrap_or(fallback_bounds);
    let virtual_bounds = display_bounds.unwrap_or(active_bounds);
    model.update(cx, |m, _| {
        m.last_workspace_size = active_bounds.size;
    });
    let saved_bounds = model.read(cx).last_workspace_bounds;
    let initial_always_on_top = model.read(cx).cached_settings.always_on_top;
    let window_bounds = saved_bounds.unwrap_or(WindowBounds::Windowed(virtual_bounds));
    let opts = WindowOptions {
        window_bounds: Some(window_bounds),
        titlebar: None,
        window_min_size: None,
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        thermal_frame_interval: None,
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    if let Ok(handle) = cx.open_window(opts, |window, cx| {
        let view = cx.new(|cx| WorkspaceView::new(model.clone(), cx));
        cx.new(|cx| Root::new(view, window, cx))
    }) {
        let _ = handle.update(cx, |_, win, _| {
            set_x11_window_bounds(win, virtual_bounds);
            set_x11_window_always_on_top(win, initial_always_on_top);
        });
        model.update(cx, |m, _| m.workspace_window = Some(handle));
    }
}

/// Sets the clickable/pointer input region of the window (using X11 XShape `SK_INPUT` on X11,
/// and `Window::set_input_region` on Wayland). Passing `None` restores full-window input.
pub fn set_window_input_region(window: &mut Window, rect: Option<Bounds<Pixels>>) {
    #[cfg(target_os = "linux")]
    {
        if let (Ok(wh), Ok(dh)) = (
            HasWindowHandle::window_handle(window),
            HasDisplayHandle::display_handle(window),
        ) {
            if let (RawWindowHandle::Xcb(xcb_win), RawDisplayHandle::Xcb(xcb_disp)) =
                (wh.as_raw(), dh.as_raw())
            {
                if let Some(conn) = xcb_disp.connection {
                    #[repr(C)]
                    #[derive(Clone, Copy)]
                    struct XcbRectangle {
                        x: i16,
                        y: i16,
                        width: u16,
                        height: u16,
                    }
                    #[link(name = "xcb")]
                    extern "C" {
                        fn xcb_flush(c: *mut std::ffi::c_void) -> i32;
                    }
                    extern "C" {
                        fn dlopen(
                            filename: *const std::ffi::c_char,
                            flags: i32,
                        ) -> *mut std::ffi::c_void;
                        fn dlsym(
                            handle: *mut std::ffi::c_void,
                            symbol: *const std::ffi::c_char,
                        ) -> *mut std::ffi::c_void;
                    }
                    type ShapeRectsFn = unsafe extern "C" fn(
                        *mut std::ffi::c_void,
                        u8,
                        u8,
                        u8,
                        u32,
                        i16,
                        i16,
                        u32,
                        *const XcbRectangle,
                    ) -> u32;
                    type ShapeMaskFn = unsafe extern "C" fn(
                        *mut std::ffi::c_void,
                        u8,
                        u8,
                        u32,
                        i16,
                        i16,
                        u32,
                    ) -> u32;
                    static SHAPE_FNS: std::sync::OnceLock<Option<(ShapeRectsFn, ShapeMaskFn)>> =
                        std::sync::OnceLock::new();
                    let fns = *SHAPE_FNS.get_or_init(|| unsafe {
                        let lib = dlopen(c"libxcb-shape.so.0".as_ptr(), 1 /* RTLD_LAZY */);
                        if lib.is_null() {
                            return None;
                        }
                        let r_sym = dlsym(lib, c"xcb_shape_rectangles".as_ptr());
                        let m_sym = dlsym(lib, c"xcb_shape_mask".as_ptr());
                        if r_sym.is_null() || m_sym.is_null() {
                            return None;
                        }
                        Some((
                            std::mem::transmute::<*mut std::ffi::c_void, ShapeRectsFn>(r_sym),
                            std::mem::transmute::<*mut std::ffi::c_void, ShapeMaskFn>(m_sym),
                        ))
                    });
                    const XCB_SHAPE_SO_SET: u8 = 0;
                    const XCB_SHAPE_SK_BOUNDING: u8 = 0;
                    const XCB_SHAPE_SK_INPUT: u8 = 2;
                    const XCB_CLIP_ORDERING_UNSORTED: u8 = 0;
                    let win_id = xcb_win.window.get();
                    if let Some((shape_rects, shape_mask)) = fns {
                        if let Some(b) = rect {
                            let scale = window.scale_factor();
                            let rx = (f32::from(b.origin.x) * scale).round() as i32;
                            let ry = (f32::from(b.origin.y) * scale).round() as i32;
                            let rw = (f32::from(b.size.width) * scale).round().max(1.0) as i32;
                            let rh = (f32::from(b.size.height) * scale).round().max(1.0) as i32;
                            let pad = (24.0 * scale).round() as i32;
                            let xcb_rect = XcbRectangle {
                                x: rx.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                                y: ry.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                                width: rw.clamp(1, u16::MAX as i32) as u16,
                                height: rh.clamp(1, u16::MAX as i32) as u16,
                            };
                            let bounding_rect = XcbRectangle {
                                x: (rx - pad).clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                                y: (ry - pad).clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                                width: (rw + pad * 2).clamp(1, u16::MAX as i32) as u16,
                                height: (rh + pad * 2).clamp(1, u16::MAX as i32) as u16,
                            };
                            unsafe {
                                shape_rects(
                                    conn.as_ptr(),
                                    XCB_SHAPE_SO_SET,
                                    XCB_SHAPE_SK_BOUNDING,
                                    XCB_CLIP_ORDERING_UNSORTED,
                                    win_id,
                                    0,
                                    0,
                                    1,
                                    &bounding_rect,
                                );
                                shape_rects(
                                    conn.as_ptr(),
                                    XCB_SHAPE_SO_SET,
                                    XCB_SHAPE_SK_INPUT,
                                    XCB_CLIP_ORDERING_UNSORTED,
                                    win_id,
                                    0,
                                    0,
                                    1,
                                    &xcb_rect,
                                );
                                xcb_flush(conn.as_ptr());
                            }
                        } else {
                            unsafe {
                                shape_mask(
                                    conn.as_ptr(),
                                    XCB_SHAPE_SO_SET,
                                    XCB_SHAPE_SK_BOUNDING,
                                    win_id,
                                    0,
                                    0,
                                    0, // XCB_NONE resets bounding shape to full window
                                );
                                shape_mask(
                                    conn.as_ptr(),
                                    XCB_SHAPE_SO_SET,
                                    XCB_SHAPE_SK_INPUT,
                                    win_id,
                                    0,
                                    0,
                                    0, // XCB_NONE resets input shape to full window
                                );
                                xcb_flush(conn.as_ptr());
                            }
                        }
                        return;
                    }
                }
            }
        }
    }
    if let Some(b) = rect {
        window.set_input_region(Some(&[b]));
    } else {
        window.set_input_region(None);
    }
}

/// Queries the OS pointer position relative to `window` on X11 via `xcb_query_pointer`
/// and returns whether it lies inside `rect` (in window-local logical pixels).
/// Returns `None` on Wayland or non-X11 platforms.
pub fn is_cursor_inside_rect(window: &Window, rect: Bounds<Pixels>) -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        if let (Ok(wh), Ok(dh)) = (
            HasWindowHandle::window_handle(window),
            HasDisplayHandle::display_handle(window),
        ) {
            if let (RawWindowHandle::Xcb(xcb_win), RawDisplayHandle::Xcb(xcb_disp)) =
                (wh.as_raw(), dh.as_raw())
            {
                if let Some(conn) = xcb_disp.connection {
                    #[repr(C)]
                    #[derive(Clone, Copy)]
                    struct XcbQueryPointerCookie {
                        sequence: u32,
                    }
                    #[repr(C)]
                    struct XcbQueryPointerReply {
                        response_type: u8,
                        same_screen: u8,
                        sequence: u16,
                        length: u32,
                        root: u32,
                        child: u32,
                        root_x: i16,
                        root_y: i16,
                        win_x: i16,
                        win_y: i16,
                        mask: u16,
                        pad0: [u8; 2],
                    }
                    #[link(name = "xcb")]
                    extern "C" {
                        fn xcb_query_pointer(
                            c: *mut std::ffi::c_void,
                            window: u32,
                        ) -> XcbQueryPointerCookie;
                        fn xcb_query_pointer_reply(
                            c: *mut std::ffi::c_void,
                            cookie: XcbQueryPointerCookie,
                            e: *mut *mut std::ffi::c_void,
                        ) -> *mut XcbQueryPointerReply;
                    }
                    extern "C" {
                        fn free(ptr: *mut std::ffi::c_void);
                    }
                    unsafe {
                        let cookie = xcb_query_pointer(conn.as_ptr(), xcb_win.window.get());
                        let reply =
                            xcb_query_pointer_reply(conn.as_ptr(), cookie, std::ptr::null_mut());
                        if reply.is_null() {
                            return None;
                        }
                        let same_screen = (*reply).same_screen != 0;
                        let win_x = (*reply).win_x;
                        let win_y = (*reply).win_y;
                        free(reply.cast());
                        if !same_screen {
                            return Some(false);
                        }
                        let scale = window.scale_factor().max(0.5);
                        let lx = (win_x as f32) / scale;
                        let ly = (win_y as f32) / scale;
                        let left = f32::from(rect.origin.x);
                        let top = f32::from(rect.origin.y);
                        let right = left + f32::from(rect.size.width);
                        let bottom = top + f32::from(rect.size.height);
                        return Some(lx >= left && lx <= right && ly >= top && ly <= bottom);
                    }
                }
            }
        }
    }
    let _ = (window, rect);
    None
}

/// Snapshot of active X11 monitors, global pointer position, and current window bounds in logical pixels.
#[derive(Clone, Debug)]
pub struct X11MonitorSnapshot {
    pub monitors: Vec<Bounds<Pixels>>,
    pub pointer_global: Option<(f32, f32)>,
    pub button1_pressed: bool,
    pub window_bounds: Bounds<Pixels>,
}

/// Returns `true` if two `Bounds<Pixels>` differ by more than 2 logical pixels on any axis.
pub fn bounds_differ(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    (f32::from(a.origin.x) - f32::from(b.origin.x)).abs() > 2.0
        || (f32::from(a.origin.y) - f32::from(b.origin.y)).abs() > 2.0
        || (f32::from(a.size.width) - f32::from(b.size.width)).abs() > 2.0
        || (f32::from(a.size.height) - f32::from(b.size.height)).abs() > 2.0
}

/// Finds the monitor bounds containing logical point `(x, y)`.
pub fn monitor_containing_point(
    monitors: &[Bounds<Pixels>],
    x: f32,
    y: f32,
) -> Option<Bounds<Pixels>> {
    monitors.iter().copied().find(|m| {
        let left = f32::from(m.origin.x);
        let top = f32::from(m.origin.y);
        let right = left + f32::from(m.size.width);
        let bottom = top + f32::from(m.size.height);
        x >= left && x < right && y >= top && y < bottom
    })
}

/// Finds the monitor containing the center of `window_bounds`, falling back to the nearest monitor.
pub fn monitor_for_window_center(
    monitors: &[Bounds<Pixels>],
    window_bounds: Bounds<Pixels>,
) -> Option<Bounds<Pixels>> {
    let cx = f32::from(window_bounds.origin.x) + f32::from(window_bounds.size.width) * 0.5;
    let cy = f32::from(window_bounds.origin.y) + f32::from(window_bounds.size.height) * 0.5;
    monitor_containing_point(monitors, cx, cy).or_else(|| {
        monitors.iter().copied().min_by(|a, b| {
            let da = dist_sq_to_bounds(*a, cx, cy);
            let db = dist_sq_to_bounds(*b, cx, cy);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
    })
}

/// Returns the union bounding box of all active monitors, or `fallback` if `monitors` is empty.
pub fn virtual_desktop_bounds(
    monitors: &[Bounds<Pixels>],
    fallback: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let Some(first) = monitors.first().copied() else {
        return fallback;
    };
    let mut min_x = f32::from(first.origin.x);
    let mut min_y = f32::from(first.origin.y);
    let mut max_x = min_x + f32::from(first.size.width);
    let mut max_y = min_y + f32::from(first.size.height);
    for m in monitors.iter().skip(1) {
        let x = f32::from(m.origin.x);
        let y = f32::from(m.origin.y);
        let r = x + f32::from(m.size.width);
        let b = y + f32::from(m.size.height);
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(r);
        max_y = max_y.max(b);
    }
    Bounds::new(
        gpui::point(px(min_x), px(min_y)),
        size(px((max_x - min_x).max(1.0)), px((max_y - min_y).max(1.0))),
    )
}

fn dist_sq_to_bounds(b: Bounds<Pixels>, x: f32, y: f32) -> f32 {
    let left = f32::from(b.origin.x);
    let top = f32::from(b.origin.y);
    let right = left + f32::from(b.size.width);
    let bottom = top + f32::from(b.size.height);
    let dx = if x < left {
        left - x
    } else if x > right {
        x - right
    } else {
        0.0
    };
    let dy = if y < top {
        top - y
    } else if y > bottom {
        y - bottom
    } else {
        0.0
    };
    dx * dx + dy * dy
}

#[cfg(target_os = "linux")]
mod x11_randr {
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct XcbCookie {
        pub sequence: u32,
    }

    #[repr(C)]
    pub struct XcbScreen {
        pub root: u32,
        pub default_colormap: u32,
        pub white_pixel: u32,
        pub black_pixel: u32,
        pub current_input_masks: u32,
        pub width_in_pixels: u16,
        pub height_in_pixels: u16,
    }

    #[repr(C)]
    pub struct XcbScreenIterator {
        pub data: *mut XcbScreen,
        pub rem: i32,
        pub index: i32,
    }

    #[repr(C)]
    pub struct XcbQueryPointerReply {
        pub response_type: u8,
        pub same_screen: u8,
        pub sequence: u16,
        pub length: u32,
        pub root: u32,
        pub child: u32,
        pub root_x: i16,
        pub root_y: i16,
        pub win_x: i16,
        pub win_y: i16,
        pub mask: u16,
        pub pad0: [u8; 2],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct XcbRandrMonitorInfo {
        pub name: u32,
        pub primary: u8,
        pub automatic: u8,
        pub n_output: u16,
        pub x: i16,
        pub y: i16,
        pub width: u16,
        pub height: u16,
        pub width_in_mm: u32,
        pub height_in_mm: u32,
    }

    #[repr(C)]
    pub struct XcbRandrMonitorInfoIterator {
        pub data: *mut XcbRandrMonitorInfo,
        pub rem: i32,
        pub index: i32,
    }

    #[link(name = "xcb")]
    extern "C" {
        pub fn xcb_get_setup(c: *mut std::ffi::c_void) -> *const std::ffi::c_void;
        pub fn xcb_setup_roots_iterator(r: *const std::ffi::c_void) -> XcbScreenIterator;
        pub fn xcb_query_pointer(c: *mut std::ffi::c_void, window: u32) -> XcbCookie;
        pub fn xcb_query_pointer_reply(
            c: *mut std::ffi::c_void,
            cookie: XcbCookie,
            e: *mut *mut std::ffi::c_void,
        ) -> *mut XcbQueryPointerReply;
        pub fn xcb_flush(c: *mut std::ffi::c_void) -> i32;
    }

    extern "C" {
        pub fn free(ptr: *mut std::ffi::c_void);
    }

    pub unsafe fn screen_root_and_width(
        conn: *mut std::ffi::c_void,
        screen_idx: i32,
    ) -> Option<(u32, u16)> {
        let setup = xcb_get_setup(conn);
        let mut roots = xcb_setup_roots_iterator(setup);
        if roots.rem <= 0 || roots.data.is_null() {
            return None;
        }
        for _ in 0..screen_idx.max(0) {
            if roots.rem <= 1 {
                break;
            }
            roots.data = roots.data.add(1);
            roots.rem -= 1;
        }
        Some(((*roots.data).root, (*roots.data).width_in_pixels))
    }

    pub type GetMonitorsFn = unsafe extern "C" fn(*mut std::ffi::c_void, u32, u8) -> XcbCookie;
    pub type GetMonitorsReplyFn = unsafe extern "C" fn(
        *mut std::ffi::c_void,
        XcbCookie,
        *mut *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    pub type GetMonitorsIterFn =
        unsafe extern "C" fn(*const std::ffi::c_void) -> XcbRandrMonitorInfoIterator;
    pub type MonitorNextFn = unsafe extern "C" fn(*mut XcbRandrMonitorInfoIterator);

    pub fn load_fns() -> Option<(
        GetMonitorsFn,
        GetMonitorsReplyFn,
        GetMonitorsIterFn,
        MonitorNextFn,
    )> {
        extern "C" {
            fn dlopen(filename: *const std::ffi::c_char, flags: i32) -> *mut std::ffi::c_void;
            fn dlsym(
                handle: *mut std::ffi::c_void,
                symbol: *const std::ffi::c_char,
            ) -> *mut std::ffi::c_void;
        }
        static RANDR_FNS: std::sync::OnceLock<
            Option<(
                GetMonitorsFn,
                GetMonitorsReplyFn,
                GetMonitorsIterFn,
                MonitorNextFn,
            )>,
        > = std::sync::OnceLock::new();
        *RANDR_FNS.get_or_init(|| unsafe {
            let lib = dlopen(c"libxcb-randr.so.0".as_ptr(), 1 /* RTLD_LAZY */);
            if lib.is_null() {
                return None;
            }
            let f1 = dlsym(lib, c"xcb_randr_get_monitors".as_ptr());
            let f2 = dlsym(lib, c"xcb_randr_get_monitors_reply".as_ptr());
            let f3 = dlsym(lib, c"xcb_randr_get_monitors_monitors_iterator".as_ptr());
            let f4 = dlsym(lib, c"xcb_randr_monitor_info_next".as_ptr());
            if f1.is_null() || f2.is_null() || f3.is_null() || f4.is_null() {
                return None;
            }
            Some((
                std::mem::transmute::<*mut std::ffi::c_void, GetMonitorsFn>(f1),
                std::mem::transmute::<*mut std::ffi::c_void, GetMonitorsReplyFn>(f2),
                std::mem::transmute::<*mut std::ffi::c_void, GetMonitorsIterFn>(f3),
                std::mem::transmute::<*mut std::ffi::c_void, MonitorNextFn>(f4),
            ))
        })
    }
}

/// Queries the active single X11 monitor's bounds via XRandR (`libxcb-randr.so.0`),
/// picking the monitor containing the current pointer `(root_x, root_y)` or falling back
/// to the primary/first active monitor. Returns `None` on Wayland or non-X11 platforms.
fn query_active_x11_monitor_bounds(
    display_bounds_hint: Option<Bounds<Pixels>>,
) -> Option<Bounds<Pixels>> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_none() {
            return None;
        }
        #[link(name = "xcb")]
        extern "C" {
            fn xcb_connect(
                displayname: *const std::ffi::c_char,
                screenp: *mut i32,
            ) -> *mut std::ffi::c_void;
            fn xcb_disconnect(c: *mut std::ffi::c_void);
            fn xcb_connection_has_error(c: *mut std::ffi::c_void) -> i32;
        }
        let (get_monitors, get_monitors_reply, get_monitors_iter, monitor_next) =
            x11_randr::load_fns()?;

        unsafe {
            let mut screen_num = 0i32;
            let conn = xcb_connect(std::ptr::null(), &mut screen_num);
            if conn.is_null() || xcb_connection_has_error(conn) != 0 {
                if !conn.is_null() {
                    xcb_disconnect(conn);
                }
                return None;
            }
            let Some((root, screen_w_px)) = x11_randr::screen_root_and_width(conn, screen_num)
            else {
                xcb_disconnect(conn);
                return None;
            };
            let screen_w_px = screen_w_px as f32;
            let scale = display_bounds_hint
                .and_then(|b| {
                    let logical_w = f32::from(b.size.width);
                    (logical_w > 0.0).then_some((screen_w_px / logical_w).max(0.5))
                })
                .unwrap_or(1.0);

            let ptr_cookie = x11_randr::xcb_query_pointer(conn, root);
            let mon_cookie = get_monitors(conn, root, 1);

            let ptr_reply =
                x11_randr::xcb_query_pointer_reply(conn, ptr_cookie, std::ptr::null_mut());
            let pointer_pos = if !ptr_reply.is_null() {
                let pos = ((*ptr_reply).root_x, (*ptr_reply).root_y);
                x11_randr::free(ptr_reply.cast());
                Some(pos)
            } else {
                None
            };

            let mon_reply = get_monitors_reply(conn, mon_cookie, std::ptr::null_mut());
            let mut chosen: Option<x11_randr::XcbRandrMonitorInfo> = None;
            let mut primary_fallback: Option<x11_randr::XcbRandrMonitorInfo> = None;
            let mut first_fallback: Option<x11_randr::XcbRandrMonitorInfo> = None;

            if !mon_reply.is_null() {
                let mut iter = get_monitors_iter(mon_reply);
                while iter.rem > 0 && !iter.data.is_null() {
                    let info = *iter.data;
                    if info.width > 0 && info.height > 0 {
                        if first_fallback.is_none() {
                            first_fallback = Some(info);
                        }
                        if info.primary != 0 && primary_fallback.is_none() {
                            primary_fallback = Some(info);
                        }
                        if let Some((rx, ry)) = pointer_pos {
                            let right = info.x as i32 + info.width as i32;
                            let bottom = info.y as i32 + info.height as i32;
                            if (rx as i32) >= info.x as i32
                                && (rx as i32) < right
                                && (ry as i32) >= info.y as i32
                                && (ry as i32) < bottom
                            {
                                chosen = Some(info);
                                break;
                            }
                        }
                    }
                    monitor_next(&mut iter);
                }
                x11_randr::free(mon_reply.cast());
            }
            xcb_disconnect(conn);

            let selected = chosen.or(primary_fallback).or(first_fallback)?;
            Some(Bounds::new(
                gpui::point(
                    px((selected.x as f32) / scale),
                    px((selected.y as f32) / scale),
                ),
                size(
                    px((selected.width as f32) / scale),
                    px((selected.height as f32) / scale),
                ),
            ))
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = display_bounds_hint;
        None
    }
}

/// Queries all active XRandR monitors, the global root pointer position, and the window's
/// root-relative bounds (all in logical pixels) using the window's existing XCB connection.
pub fn query_x11_monitor_snapshot(window: &Window) -> Option<X11MonitorSnapshot> {
    #[cfg(target_os = "linux")]
    {
        if let (Ok(wh), Ok(dh)) = (
            HasWindowHandle::window_handle(window),
            HasDisplayHandle::display_handle(window),
        ) {
            if let (RawWindowHandle::Xcb(xcb_win), RawDisplayHandle::Xcb(xcb_disp)) =
                (wh.as_raw(), dh.as_raw())
            {
                if let Some(conn) = xcb_disp.connection {
                    #[repr(C)]
                    struct XcbGetGeometryReply {
                        response_type: u8,
                        depth: u8,
                        sequence: u16,
                        length: u32,
                        root: u32,
                        x: i16,
                        y: i16,
                        width: u16,
                        height: u16,
                        border_width: u16,
                        pad0: [u8; 2],
                    }
                    #[repr(C)]
                    struct XcbTranslateCoordsReply {
                        response_type: u8,
                        same_screen: u8,
                        sequence: u16,
                        length: u32,
                        child: u32,
                        dst_x: i16,
                        dst_y: i16,
                    }
                    #[link(name = "xcb")]
                    extern "C" {
                        fn xcb_get_geometry(
                            c: *mut std::ffi::c_void,
                            drawable: u32,
                        ) -> x11_randr::XcbCookie;
                        fn xcb_get_geometry_reply(
                            c: *mut std::ffi::c_void,
                            cookie: x11_randr::XcbCookie,
                            e: *mut *mut std::ffi::c_void,
                        ) -> *mut XcbGetGeometryReply;
                        fn xcb_translate_coordinates(
                            c: *mut std::ffi::c_void,
                            src_window: u32,
                            dst_window: u32,
                            src_x: i16,
                            src_y: i16,
                        ) -> x11_randr::XcbCookie;
                        fn xcb_translate_coordinates_reply(
                            c: *mut std::ffi::c_void,
                            cookie: x11_randr::XcbCookie,
                            e: *mut *mut std::ffi::c_void,
                        ) -> *mut XcbTranslateCoordsReply;
                    }
                    let (get_monitors, get_monitors_reply, get_monitors_iter, monitor_next) =
                        x11_randr::load_fns()?;

                    unsafe {
                        let (root, _) =
                            x11_randr::screen_root_and_width(conn.as_ptr(), xcb_disp.screen)?;
                        let win_id = xcb_win.window.get();
                        let scale = window.scale_factor().max(0.5);

                        let ptr_cookie = x11_randr::xcb_query_pointer(conn.as_ptr(), root);
                        let mon_cookie = get_monitors(conn.as_ptr(), root, 1);
                        let geom_cookie = xcb_get_geometry(conn.as_ptr(), win_id);
                        let trans_cookie =
                            xcb_translate_coordinates(conn.as_ptr(), win_id, root, 0, 0);

                        let ptr_reply = x11_randr::xcb_query_pointer_reply(
                            conn.as_ptr(),
                            ptr_cookie,
                            std::ptr::null_mut(),
                        );
                        let (pointer_global, button1_pressed) = if !ptr_reply.is_null() {
                            let pos = (
                                ((*ptr_reply).root_x as f32) / scale,
                                ((*ptr_reply).root_y as f32) / scale,
                            );
                            let btn1 = ((*ptr_reply).mask & 0x100) != 0;
                            x11_randr::free(ptr_reply.cast());
                            (Some(pos), btn1)
                        } else {
                            (None, false)
                        };

                        let geom_reply = xcb_get_geometry_reply(
                            conn.as_ptr(),
                            geom_cookie,
                            std::ptr::null_mut(),
                        );
                        let trans_reply = xcb_translate_coordinates_reply(
                            conn.as_ptr(),
                            trans_cookie,
                            std::ptr::null_mut(),
                        );
                        let window_bounds = if !geom_reply.is_null() && !trans_reply.is_null() {
                            let b = Bounds::new(
                                gpui::point(
                                    px(((*trans_reply).dst_x as f32) / scale),
                                    px(((*trans_reply).dst_y as f32) / scale),
                                ),
                                size(
                                    px(((*geom_reply).width as f32) / scale),
                                    px(((*geom_reply).height as f32) / scale),
                                ),
                            );
                            x11_randr::free(geom_reply.cast());
                            x11_randr::free(trans_reply.cast());
                            b
                        } else {
                            if !geom_reply.is_null() {
                                x11_randr::free(geom_reply.cast());
                            }
                            if !trans_reply.is_null() {
                                x11_randr::free(trans_reply.cast());
                            }
                            window.bounds()
                        };

                        let mut monitors = Vec::new();
                        let mon_reply =
                            get_monitors_reply(conn.as_ptr(), mon_cookie, std::ptr::null_mut());
                        if !mon_reply.is_null() {
                            let mut iter = get_monitors_iter(mon_reply);
                            while iter.rem > 0 && !iter.data.is_null() {
                                let info = *iter.data;
                                if info.width > 0 && info.height > 0 {
                                    monitors.push(Bounds::new(
                                        gpui::point(
                                            px((info.x as f32) / scale),
                                            px((info.y as f32) / scale),
                                        ),
                                        size(
                                            px((info.width as f32) / scale),
                                            px((info.height as f32) / scale),
                                        ),
                                    ));
                                }
                                monitor_next(&mut iter);
                            }
                            x11_randr::free(mon_reply.cast());
                        }
                        if monitors.is_empty() {
                            return None;
                        }
                        return Some(X11MonitorSnapshot {
                            monitors,
                            pointer_global,
                            button1_pressed,
                            window_bounds,
                        });
                    }
                }
            }
        }
    }
    let _ = window;
    None
}

/// Moves and resizes the X11 window to `bounds` (in logical pixels) via `xcb_configure_window`.
pub fn set_x11_window_bounds(window: &Window, bounds: Bounds<Pixels>) {
    #[cfg(target_os = "linux")]
    {
        if let (Ok(wh), Ok(dh)) = (
            HasWindowHandle::window_handle(window),
            HasDisplayHandle::display_handle(window),
        ) {
            if let (RawWindowHandle::Xcb(xcb_win), RawDisplayHandle::Xcb(xcb_disp)) =
                (wh.as_raw(), dh.as_raw())
            {
                if let Some(conn) = xcb_disp.connection {
                    #[link(name = "xcb")]
                    extern "C" {
                        fn xcb_configure_window(
                            c: *mut std::ffi::c_void,
                            window: u32,
                            value_mask: u16,
                            value_list: *const std::ffi::c_void,
                        ) -> u32;
                        fn xcb_flush(c: *mut std::ffi::c_void) -> i32;
                    }
                    let scale = window.scale_factor().max(0.5);
                    let x = (f32::from(bounds.origin.x) * scale).round() as i32;
                    let y = (f32::from(bounds.origin.y) * scale).round() as i32;
                    let w = (f32::from(bounds.size.width) * scale).round().max(1.0) as u32;
                    let h = (f32::from(bounds.size.height) * scale).round().max(1.0) as u32;
                    let values: [u32; 4] = [x as u32, y as u32, w, h];
                    unsafe {
                        // XCB_CONFIG_WINDOW_X | Y | WIDTH | HEIGHT = 1 | 2 | 4 | 8 = 15
                        xcb_configure_window(
                            conn.as_ptr(),
                            xcb_win.window.get(),
                            15,
                            values.as_ptr().cast(),
                        );
                        xcb_flush(conn.as_ptr());
                    }
                    return;
                }
            }
        }
    }
    let _ = (window, bounds);
}

/// Adds or removes `_NET_WM_STATE_MAXIMIZED_HORZ` and `_NET_WM_STATE_MAXIMIZED_VERT` on X11.
/// Removing maximization in Mini mode ensures `xcb_configure_window` can move across monitors.
pub fn set_x11_window_maximized(window: &Window, maximized: bool) {
    #[cfg(target_os = "linux")]
    {
        if let (Ok(wh), Ok(dh)) = (
            HasWindowHandle::window_handle(window),
            HasDisplayHandle::display_handle(window),
        ) {
            if let (RawWindowHandle::Xcb(xcb_win), RawDisplayHandle::Xcb(xcb_disp)) =
                (wh.as_raw(), dh.as_raw())
            {
                if let Some(conn) = xcb_disp.connection {
                    #[repr(C)]
                    struct XcbInternAtomReply {
                        response_type: u8,
                        pad0: u8,
                        sequence: u16,
                        length: u32,
                        atom: u32,
                    }
                    #[repr(C)]
                    struct XcbClientMessageEvent {
                        response_type: u8,
                        format: u8,
                        sequence: u16,
                        window: u32,
                        type_: u32,
                        data: [u32; 5],
                    }
                    #[link(name = "xcb")]
                    extern "C" {
                        fn xcb_intern_atom(
                            c: *mut std::ffi::c_void,
                            only_if_exists: u8,
                            name_len: u16,
                            name: *const u8,
                        ) -> x11_randr::XcbCookie;
                        fn xcb_intern_atom_reply(
                            c: *mut std::ffi::c_void,
                            cookie: x11_randr::XcbCookie,
                            e: *mut *mut std::ffi::c_void,
                        ) -> *mut XcbInternAtomReply;
                        fn xcb_send_event(
                            c: *mut std::ffi::c_void,
                            propagate: u8,
                            destination: u32,
                            event_mask: u32,
                            event: *const std::ffi::c_void,
                        ) -> u32;
                    }
                    unsafe fn intern_atom(conn: *mut std::ffi::c_void, name: &[u8]) -> Option<u32> {
                        let cookie = xcb_intern_atom(conn, 0, name.len() as u16, name.as_ptr());
                        let reply = xcb_intern_atom_reply(conn, cookie, std::ptr::null_mut());
                        if reply.is_null() {
                            return None;
                        }
                        let atom = (*reply).atom;
                        x11_randr::free(reply.cast());
                        (atom != 0).then_some(atom)
                    }
                    unsafe {
                        let Some((root, _)) =
                            x11_randr::screen_root_and_width(conn.as_ptr(), xcb_disp.screen)
                        else {
                            return;
                        };
                        let Some(wm_state) = intern_atom(conn.as_ptr(), b"_NET_WM_STATE") else {
                            return;
                        };
                        let Some(max_h) =
                            intern_atom(conn.as_ptr(), b"_NET_WM_STATE_MAXIMIZED_HORZ")
                        else {
                            return;
                        };
                        let Some(max_v) =
                            intern_atom(conn.as_ptr(), b"_NET_WM_STATE_MAXIMIZED_VERT")
                        else {
                            return;
                        };
                        let mut ev = [0u8; 32];
                        let msg = XcbClientMessageEvent {
                            response_type: 33, // XCB_CLIENT_MESSAGE
                            format: 32,
                            sequence: 0,
                            window: xcb_win.window.get(),
                            type_: wm_state,
                            data: [u32::from(maximized), max_h, max_v, 1, 0],
                        };
                        std::ptr::copy_nonoverlapping(
                            (&msg as *const XcbClientMessageEvent).cast::<u8>(),
                            ev.as_mut_ptr(),
                            std::mem::size_of::<XcbClientMessageEvent>(),
                        );
                        // XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY (1<<19) | SUBSTRUCTURE_REDIRECT (1<<20)
                        xcb_send_event(
                            conn.as_ptr(),
                            0,
                            root,
                            (1 << 19) | (1 << 20),
                            ev.as_ptr().cast(),
                        );
                        x11_randr::xcb_flush(conn.as_ptr());
                    }
                    return;
                }
            }
        }
    }
    let _ = (window, maximized);
}

/// Moves and resizes the X11 window to `bounds`, un-maximizing first so the WM does not ignore
/// cross-monitor `xcb_configure_window` requests, and optionally re-maximizing after.
pub fn move_x11_window_to_monitor(window: &Window, bounds: Bounds<Pixels>, maximize: bool) {
    set_x11_window_maximized(window, false);
    set_x11_window_bounds(window, bounds);
    if maximize {
        set_x11_window_maximized(window, true);
    }
}

/// Adds or removes `_NET_WM_STATE_ABOVE` (and `_NET_WM_STATE_STAYS_ON_TOP` for KDE/KWin) on X11
/// at runtime via an EWMH `_NET_WM_STATE` `ClientMessage` to the root window.
pub fn set_x11_window_always_on_top(window: &Window, always_on_top: bool) {
    #[cfg(target_os = "linux")]
    {
        if let (Ok(wh), Ok(dh)) = (
            HasWindowHandle::window_handle(window),
            HasDisplayHandle::display_handle(window),
        ) {
            if let (RawWindowHandle::Xcb(xcb_win), RawDisplayHandle::Xcb(xcb_disp)) =
                (wh.as_raw(), dh.as_raw())
            {
                if let Some(conn) = xcb_disp.connection {
                    #[repr(C)]
                    struct XcbInternAtomReply {
                        response_type: u8,
                        pad0: u8,
                        sequence: u16,
                        length: u32,
                        atom: u32,
                    }
                    #[repr(C)]
                    struct XcbClientMessageEvent {
                        response_type: u8,
                        format: u8,
                        sequence: u16,
                        window: u32,
                        type_: u32,
                        data: [u32; 5],
                    }
                    #[link(name = "xcb")]
                    extern "C" {
                        fn xcb_intern_atom(
                            c: *mut std::ffi::c_void,
                            only_if_exists: u8,
                            name_len: u16,
                            name: *const u8,
                        ) -> x11_randr::XcbCookie;
                        fn xcb_intern_atom_reply(
                            c: *mut std::ffi::c_void,
                            cookie: x11_randr::XcbCookie,
                            e: *mut *mut std::ffi::c_void,
                        ) -> *mut XcbInternAtomReply;
                        fn xcb_send_event(
                            c: *mut std::ffi::c_void,
                            propagate: u8,
                            destination: u32,
                            event_mask: u32,
                            event: *const std::ffi::c_void,
                        ) -> u32;
                    }
                    unsafe fn intern_atom(conn: *mut std::ffi::c_void, name: &[u8]) -> Option<u32> {
                        let cookie = xcb_intern_atom(conn, 0, name.len() as u16, name.as_ptr());
                        let reply = xcb_intern_atom_reply(conn, cookie, std::ptr::null_mut());
                        if reply.is_null() {
                            return None;
                        }
                        let atom = (*reply).atom;
                        x11_randr::free(reply.cast());
                        (atom != 0).then_some(atom)
                    }
                    unsafe {
                        let Some((root, _)) =
                            x11_randr::screen_root_and_width(conn.as_ptr(), xcb_disp.screen)
                        else {
                            return;
                        };
                        let Some(wm_state) = intern_atom(conn.as_ptr(), b"_NET_WM_STATE") else {
                            return;
                        };
                        let Some(above_atom) = intern_atom(conn.as_ptr(), b"_NET_WM_STATE_ABOVE")
                        else {
                            return;
                        };
                        let stays_on_top_atom =
                            intern_atom(conn.as_ptr(), b"_NET_WM_STATE_STAYS_ON_TOP").unwrap_or(0);
                        let mut ev = [0u8; 32];
                        let msg = XcbClientMessageEvent {
                            response_type: 33, // XCB_CLIENT_MESSAGE
                            format: 32,
                            sequence: 0,
                            window: xcb_win.window.get(),
                            type_: wm_state,
                            data: [
                                u32::from(always_on_top),
                                above_atom,
                                stays_on_top_atom,
                                1,
                                0,
                            ],
                        };
                        std::ptr::copy_nonoverlapping(
                            (&msg as *const XcbClientMessageEvent).cast::<u8>(),
                            ev.as_mut_ptr(),
                            std::mem::size_of::<XcbClientMessageEvent>(),
                        );
                        // XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY (1<<19) | SUBSTRUCTURE_REDIRECT (1<<20)
                        xcb_send_event(
                            conn.as_ptr(),
                            0,
                            root,
                            (1 << 19) | (1 << 20),
                            ev.as_ptr().cast(),
                        );
                        x11_randr::xcb_flush(conn.as_ptr());
                    }
                    return;
                }
            }
        }
    }
    let _ = (window, always_on_top);
}
