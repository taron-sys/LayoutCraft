//! The app's own title bar (issue #104): one row with the app icon, save / undo / redo, the drawing's name and the minimise, maximise and
//! close buttons, instead of the system's title bar above a second row of the app. The window is created without system decorations, so
//! this module also moves the window (drag the free part of the row, double-click it to maximise), opens the window menu (right-click on
//! the row) and resizes the window from its edges.
//!
//! On Windows the window menu is the system's, and the maximise button answers the system's hit test as a maximise button, so that
//! Windows 11 shows its snap layouts when the pointer rests on it (Microsoft's public guidance for apps with their own title bar: answer
//! `WM_NCHITTEST` with `HTMAXBUTTON` there). Elsewhere the menu is the app's own: winit cannot ask a Wayland compositor for its menu.
//!
//! `LAYOUTCRAFT_SYSTEM_TITLE_BAR=1` keeps the system's title bar (for a window manager that does not get along with undecorated windows);
//! on macOS the system's title bar is always kept, as its window buttons sit at the left and are expected there.

use eframe::egui;

/// The width of a window button, and how far from the window's border a press starts a resize.
const BUTTON_WIDTH: f32 = 46.0;
const RESIZE_MARGIN: f32 = 5.0;
/// Where a control at the border would take a press, only this outer strip resizes (a scrollbar along the window's edge stays usable).
const RESIZE_MARGIN_OVER_CONTROL: f32 = 2.0;

/// Whether this run draws its own title bar (decided once, before the window is made).
pub(crate) fn own_title_bar() -> bool {
    static OWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OWN.get_or_init(|| !cfg!(target_os = "macos") && std::env::var_os("LAYOUTCRAFT_SYSTEM_TITLE_BAR").is_none_or(|value| value.is_empty() || value == "0"))
}

/// The app icon at the start of the row (`rust/resources/layoutcraft-256.png`, the same picture as the window icon).
pub(crate) fn app_icon(ui: &mut egui::Ui, height: f32) {
    let id = egui::Id::unique("titlebar-icon");
    let texture = ui.ctx().data_mut(|data| data.get_temp::<Option<egui::TextureHandle>>(id)).unwrap_or_else(|| {
        let texture = image::load_from_memory(include_bytes!("../../resources/layoutcraft-256.png")).ok().map(|image| {
            let image = image.to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            ui.ctx().load_texture("titlebar-icon", egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()), egui::TextureOptions::LINEAR)
        });
        ui.ctx().data_mut(|data| data.insert_temp(id, texture.clone()));
        texture
    });
    let side = (height - 8.0).clamp(12.0, 20.0);
    match texture {
        Some(texture) => {
            ui.add(egui::Image::new(egui::load::SizedTexture::new(texture.id(), egui::vec2(side, side))).alt_text("LayoutCraft"));
        }
        None => {
            ui.add_space(side);
        }
    }
}

/// The free part of the row (between the app's buttons and the window buttons): shows the drawing's name, moves the window when dragged
/// and maximises or restores it on a double-click.
pub(crate) fn drag_area(ui: &mut egui::Ui, rect: egui::Rect, title: &str) {
    let response = ui.interact(rect, egui::Id::unique("titlebar-drag"), egui::Sense::click_and_drag());
    window_menu(&response);
    if response.double_clicked() {
        let maximized = ui.ctx().input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    let galley = ui.painter().layout(
        title.to_string(),
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().text_color(),
        (rect.width() - 16.0).max(0.0),
    );
    // centred in the window, as long as it fits between the buttons; else centred in the free part
    let window_centre = ui.ctx().content_rect().center().x;
    let half = galley.size().x / 2.0;
    let x = if window_centre - half >= rect.left() + 8.0 && window_centre + half <= rect.right() - 8.0 { window_centre } else { rect.center().x };
    let pos = egui::pos2(x - half, rect.center().y - galley.size().y / 2.0);
    ui.painter().with_clip_rect(rect).galley(pos, galley, ui.visuals().text_color());
}

/// The window menu on a right-click of the row: the system's on Windows, else the app's own with the same commands.
fn window_menu(response: &egui::Response) {
    #[cfg(windows)]
    if response.secondary_clicked() {
        native::system_menu();
    }
    #[cfg(not(windows))]
    response.context_menu(|ui| {
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        if ui.button("Minimize").clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if ui.button(if maximized { "Restore" } else { "Maximize" }).clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        ui.separator();
        if ui.button("Close").clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}

/// Called once per frame before the title bar is drawn: on Windows, hooks the window's messages the first time (snap layouts, see the
/// module comment) and forgets last frame's maximise button.
pub(crate) fn attach(frame: &eframe::Frame, ctx: &egui::Context) {
    #[cfg(windows)]
    native::attach(frame, ctx);
    #[cfg(not(windows))]
    let _ = (frame, ctx);
}

/// The three window buttons at the end of the row, right to left: close, maximise / restore, minimise. Each is a named button that the
/// keyboard reaches; Close turns red under the pointer, with a white cross (more than 4.5:1).
pub(crate) fn window_buttons(ui: &mut egui::Ui, height: f32) {
    let ctx = ui.ctx().clone();
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    let size = egui::vec2(BUTTON_WIDTH, height);
    ui.spacing_mut().item_spacing.x = 0.0;
    if window_button(ui, size, Glyph::Close, "Close").clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    let (glyph, name) = if maximized { (Glyph::Restore, "Restore") } else { (Glyph::Maximize, "Maximize") };
    let maximize = window_button(ui, size, glyph, name);
    #[cfg(windows)]
    native::set_maximize_button(maximize.rect * ctx.pixels_per_point());
    if maximize.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
    if window_button(ui, size, Glyph::Minimize, "Minimize").clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn window_button(ui: &mut egui::Ui, size: egui::Vec2, glyph: Glyph, name: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let response = response.on_hover_text(name);
    let visuals = ui.visuals();
    let close = glyph == Glyph::Close;
    // on Windows the pointer over the maximise button belongs to the system (snap layouts): its hover comes from there
    #[cfg(windows)]
    let system_hover = glyph != Glyph::Close && glyph != Glyph::Minimize && native::maximize_hovered();
    #[cfg(not(windows))]
    let system_hover = false;
    system_tooltip(ui, &response, system_hover && !response.hovered(), name);
    let active = response.hovered() || response.has_focus() || system_hover;
    let (fill, ink) = match (close, active) {
        (true, true) => (egui::Color32::from_rgb(0xc4, 0x2b, 0x1c), egui::Color32::WHITE),
        (false, true) => (visuals.widgets.hovered.weak_bg_fill, visuals.strong_text_color()),
        _ => (egui::Color32::TRANSPARENT, visuals.text_color()),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    if response.has_focus() {
        painter.rect_stroke(rect.shrink(2.0), 2.0, visuals.selection.stroke, egui::StrokeKind::Inside);
    }
    let stroke = egui::Stroke::new(1.0, ink);
    let c = rect.center();
    let r = 5.0;
    match glyph {
        Glyph::Minimize => {
            painter.line_segment([egui::pos2(c.x - r, c.y), egui::pos2(c.x + r, c.y)], stroke);
        }
        Glyph::Maximize => {
            painter.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(2.0 * r, 2.0 * r)), 0.0, stroke, egui::StrokeKind::Middle);
        }
        Glyph::Restore => {
            let front = egui::Rect::from_min_size(egui::pos2(c.x - r, c.y - r + 2.0), egui::vec2(2.0 * r - 2.0, 2.0 * r - 2.0));
            painter.rect_stroke(front, 0.0, stroke, egui::StrokeKind::Middle);
            // the window behind: its top and right edges, where the front one does not cover them
            let (left, top, right, bottom) = (c.x - r + 2.0, c.y - r, c.x + r, c.y + r - 2.0);
            painter.line_segment([egui::pos2(left, front.top()), egui::pos2(left, top)], stroke);
            painter.line_segment([egui::pos2(left, top), egui::pos2(right, top)], stroke);
            painter.line_segment([egui::pos2(right, top), egui::pos2(right, bottom)], stroke);
            painter.line_segment([egui::pos2(right, bottom), egui::pos2(front.right(), bottom)], stroke);
        }
        Glyph::Close => {
            painter.line_segment([egui::pos2(c.x - r, c.y - r), egui::pos2(c.x + r, c.y + r)], stroke);
            painter.line_segment([egui::pos2(c.x - r, c.y + r), egui::pos2(c.x + r, c.y - r)], stroke);
        }
    }
    response
}

/// The tooltip of a button whose hover only the system sees (the maximise button on Windows, where the pointer is in the non-client
/// area and `on_hover_text` never fires): shown after the usual tooltip delay, counted from the frame the system hover began.
fn system_tooltip(ui: &egui::Ui, response: &egui::Response, hovered: bool, name: &str) {
    let id = response.id.with("system-hover-since");
    if !hovered {
        ui.data_mut(|data| data.remove::<f64>(id));
        return;
    }
    let now = ui.input(|input| input.time);
    let since = ui.data_mut(|data| *data.get_temp_mut_or(id, now));
    let wait = f64::from(ui.style().interaction.tooltip_delay) - (now - since);
    if wait <= 0.0 {
        response.show_tooltip_text(name);
    } else {
        ui.ctx().request_repaint_after_secs(wait as f32);
    }
}

/// Which edge or corner of the window `pos` is on, within `margin` of the border.
fn resize_direction(window: egui::Rect, pos: egui::Pos2, margin: f32) -> Option<egui::ResizeDirection> {
    use egui::ResizeDirection::*;
    let corner = 3.0 * RESIZE_MARGIN;
    let (left, right) = (pos.x - window.left() <= margin, window.right() - pos.x <= margin);
    let (top, bottom) = (pos.y - window.top() <= margin, window.bottom() - pos.y <= margin);
    let (near_left, near_right) = (pos.x - window.left() <= corner, window.right() - pos.x <= corner);
    let (near_top, near_bottom) = (pos.y - window.top() <= corner, window.bottom() - pos.y <= corner);
    Some(match () {
        _ if (top && near_left) || (left && near_top) => NorthWest,
        _ if (top && near_right) || (right && near_top) => NorthEast,
        _ if (bottom && near_left) || (left && near_bottom) => SouthWest,
        _ if (bottom && near_right) || (right && near_bottom) => SouthEast,
        _ if top => North,
        _ if bottom => South,
        _ if left => West,
        _ if right => East,
        _ => return None,
    })
}

/// Resizing from the window's edges, which the system does not offer for an undecorated window everywhere (Wayland): the resize cursor
/// near an edge, and a press there hands the resize to the system. Where a control would take the press (a scrollbar, a button at the
/// border) only the outer strip resizes. Run after the frame's widgets, so that its cursor wins; does nothing while the window is
/// maximised or full screen.
pub(crate) fn resize_edges(ctx: &egui::Context) {
    let (maximized, fullscreen) = ctx.input(|input| (input.viewport().maximized.unwrap_or(false), input.viewport().fullscreen.unwrap_or(false)));
    if maximized || fullscreen {
        return;
    }
    let window = ctx.content_rect();
    let Some(pos) = ctx.input(|input| input.pointer.hover_pos()) else {
        return;
    };
    // the title bar's own free part moves the window and is no control here; the window buttons are
    let drag = egui::Id::unique("titlebar-drag");
    let over_control = ctx.viewport(|viewport| viewport.hits.click.or(viewport.hits.drag).is_some_and(|hit| hit.id != drag));
    let margin = if over_control { RESIZE_MARGIN_OVER_CONTROL } else { RESIZE_MARGIN };
    let Some(direction) = resize_direction(window, pos, margin) else {
        return;
    };
    use egui::ResizeDirection::*;
    ctx.set_cursor_icon(match direction {
        North => egui::CursorIcon::ResizeNorth,
        South => egui::CursorIcon::ResizeSouth,
        East => egui::CursorIcon::ResizeEast,
        West => egui::CursorIcon::ResizeWest,
        NorthEast => egui::CursorIcon::ResizeNorthEast,
        NorthWest => egui::CursorIcon::ResizeNorthWest,
        SouthEast => egui::CursorIcon::ResizeSouthEast,
        SouthWest => egui::CursorIcon::ResizeSouthWest,
    });
    if ctx.input(|input| input.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resize_direction_follows_the_edge_and_the_corner() {
        let window = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let at = |x, y| resize_direction(window, egui::pos2(x, y), RESIZE_MARGIN);
        assert_eq!(at(400.0, 300.0), None);
        assert_eq!(at(400.0, 1.0), Some(egui::ResizeDirection::North));
        assert_eq!(at(799.0, 300.0), Some(egui::ResizeDirection::East));
        assert_eq!(at(2.0, 598.0), Some(egui::ResizeDirection::SouthWest));
        // near a corner along the edge counts as the corner, so it is easy to hit
        assert_eq!(at(795.0, 10.0), Some(egui::ResizeDirection::NorthEast));
        // over a control the strip is narrower: 4 px in from the edge is the control's, the border pixel still resizes
        let over_control = |x, y| resize_direction(window, egui::pos2(x, y), RESIZE_MARGIN_OVER_CONTROL);
        assert_eq!(over_control(796.0, 300.0), None);
        assert_eq!(over_control(799.0, 300.0), Some(egui::ResizeDirection::East));
    }
}

/// The Windows side (see the module comment): the window's messages are hooked with a subclass, so that the system sees the app's maximise
/// button as one; and the system's window menu.
#[cfg(windows)]
mod native {
    use super::egui;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnableMenuItem, GetCursorPos, GetSystemMenu, IsZoomed, PostMessageW, ShowWindow, TrackPopupMenu, HTMAXBUTTON, MF_BYCOMMAND,
        MF_ENABLED, MF_GRAYED, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE, SW_MAXIMIZE, SW_RESTORE, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, WM_MOUSEMOVE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
        WM_SYSCOMMAND,
    };

    /// The window (0 until hooked), its egui context (to repaint on hover changes), and the maximise button in client pixels.
    static WINDOW: AtomicIsize = AtomicIsize::new(0);
    static CONTEXT: OnceLock<egui::Context> = OnceLock::new();
    static BUTTON: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
    static HOVERED: AtomicBool = AtomicBool::new(false);
    static PRESSED: AtomicBool = AtomicBool::new(false);
    const SUBCLASS_ID: usize = 0x4c43_5442; // any number of our own

    pub(super) fn attach(frame: &eframe::Frame, ctx: &egui::Context) {
        set_maximize_button(egui::Rect::NOTHING);
        if WINDOW.load(Ordering::Relaxed) != 0 {
            return;
        }
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let hwnd = handle.hwnd.get() as HWND;
        let _ = CONTEXT.set(ctx.clone());
        // SAFETY: `hwnd` is the app's live window, and `subclass` keeps to the subclass procedure's contract
        if unsafe { SetWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID, 0) } != 0 {
            WINDOW.store(hwnd as isize, Ordering::Relaxed);
        }
    }

    /// Where this frame drew the maximise button, in client pixels (`Rect::NOTHING` when it was not drawn).
    pub(super) fn set_maximize_button(rect: egui::Rect) {
        let rect = if rect.is_positive() { [rect.left(), rect.top(), rect.right(), rect.bottom()].map(|v| v.round() as i32) } else { [0; 4] };
        for (slot, value) in BUTTON.iter().zip(rect) {
            slot.store(value, Ordering::Relaxed);
        }
    }

    pub(super) fn maximize_hovered() -> bool {
        HOVERED.load(Ordering::Relaxed)
    }

    fn over_button(hwnd: HWND, lparam: LPARAM) -> bool {
        let [left, top, right, bottom] = BUTTON.each_ref().map(|slot| slot.load(Ordering::Relaxed));
        if right <= left {
            return false;
        }
        let mut point = POINT { x: (lparam & 0xffff) as i16 as i32, y: ((lparam >> 16) & 0xffff) as i16 as i32 };
        // SAFETY: a valid window and a valid point
        unsafe { ScreenToClient(hwnd, &mut point) };
        point.x >= left && point.x < right && point.y >= top && point.y < bottom
    }

    fn set_hovered(hovered: bool) {
        if HOVERED.swap(hovered, Ordering::Relaxed) != hovered {
            if let Some(ctx) = CONTEXT.get() {
                ctx.request_repaint();
            }
        }
    }

    unsafe extern "system" fn subclass(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
        let on_button = wparam == HTMAXBUTTON as WPARAM;
        match message {
            WM_NCHITTEST if over_button(hwnd, lparam) => return HTMAXBUTTON as LRESULT,
            WM_NCMOUSEMOVE if on_button => {
                set_hovered(true);
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0 };
                // SAFETY: a valid, filled-in structure
                unsafe { TrackMouseEvent(&mut track) };
                return 0;
            }
            WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_MOUSEMOVE => set_hovered(false),
            // the press and release are the app's: the system would draw a button of its own
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_button => {
                PRESSED.store(true, Ordering::Relaxed);
                return 0;
            }
            WM_NCLBUTTONUP if on_button => {
                if PRESSED.swap(false, Ordering::Relaxed) {
                    // SAFETY: a valid window
                    unsafe { ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE }) };
                }
                return 0;
            }
            WM_NCLBUTTONUP => PRESSED.store(false, Ordering::Relaxed),
            _ => {}
        }
        // SAFETY: passes the message on unchanged
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    /// The system's window menu at the pointer, with the commands that fit the window's state, and the chosen one carried out.
    pub(super) fn system_menu() {
        let hwnd = WINDOW.load(Ordering::Relaxed) as HWND;
        if hwnd.is_null() {
            return;
        }
        // SAFETY: a valid window; the menu is the window's own system menu
        unsafe {
            let menu = GetSystemMenu(hwnd, 0);
            if menu.is_null() {
                return;
            }
            let maximized = IsZoomed(hwnd) != 0;
            for (command, enabled) in [(SC_RESTORE, maximized), (SC_MOVE, !maximized), (SC_SIZE, !maximized), (SC_MAXIMIZE, !maximized), (SC_MINIMIZE, true), (SC_CLOSE, true)] {
                EnableMenuItem(menu, command, MF_BYCOMMAND | if enabled { MF_ENABLED } else { MF_GRAYED });
            }
            let mut at = POINT { x: 0, y: 0 };
            GetCursorPos(&mut at);
            let command = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, std::ptr::null());
            if command != 0 {
                PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, 0);
            }
        }
    }
}
