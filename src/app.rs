//! Ready-to-use `winit` windowing & event-loop runner for `rainbowui`
//! with an integrated borderless custom title bar (drag, double-click maximize,
//! minimize/maximize/close controls, and full 8-direction edge resizing).

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton as WinitButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WinitKey, NamedKey};
use winit::window::{CursorIcon, ResizeDirection, Window, WindowAttributes, WindowId};

use crate::backend::{BackendError, GraphicsBackend, PreferredBackend};
use crate::context::Context;
use crate::id::Id;
use crate::input::{Key, MouseButton};
use crate::math::{Color, Rect, Vec2};

/// Configuration for launching a `rainbowui` window.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    /// When `true`, creates a borderless window and renders an integrated `rainbowui` custom title bar
    /// with drag, double-click maximize, 8-edge resize, and minimize/maximize/close controls.
    pub custom_title_bar: bool,
    /// Height in physical pixels for the custom title bar (when enabled).
    pub title_bar_height: f32,
    /// Outer OS application window corner radius in physical pixels (`0.0` = sharp square corners).
    /// Supports exact custom values live on Windows (`CreateRoundRectRgn` + `SetWindowRgn`).
    pub window_corner_radius: f32,
    /// Select `Auto` (DX12 on Windows, Vulkan on Linux), explicit `DirectX12`, or explicit `Vulkan`.
    pub backend: PreferredBackend,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            title: String::from("rainbowui"),
            width: 1320,
            height: 820,
            custom_title_bar: true,
            title_bar_height: 38.0,
            window_corner_radius: 12.0,
            backend: PreferredBackend::Auto,
        }
    }
}

/// Launches a continuous immediate-mode `rainbowui` app using the platform backend:
/// - Windows: `siftx12` (DirectX 12)
/// - Linux: `siftvulkan` (Vulkan)
/// - macOS: returns `BackendError::UnsupportedPlatform` (Metal not supported yet)
pub fn run<F>(config: AppConfig, ui_fn: F) -> Result<(), BackendError>
where
    F: FnMut(&mut Context) + 'static,
{
    let event_loop = EventLoop::new().map_err(|e| BackendError::Init(e.to_string()))?;
    let mut handler = RainbowApp {
        config,
        ui_fn,
        window: None,
        backend: None,
        ctx: Context::new(),
        last_frame: Instant::now(),
        start_time: Instant::now(),
        init_error: None,
        last_title_click: -10.0,
        last_cursor: CursorIcon::Default,
        smooth_dt: 1.0 / 60.0,
        next_frame_at: Instant::now(),
        frame_interval: Duration::from_micros(16_666),
        last_applied_radius: -1.0,
        last_applied_maximized: false,
    };
    event_loop
        .run_app(&mut handler)
        .map_err(|e| BackendError::Render(e.to_string()))?;
    if let Some(err) = handler.init_error {
        return Err(err);
    }
    Ok(())
}

struct RainbowApp<F> {
    config: AppConfig,
    ui_fn: F,
    window: Option<Arc<Window>>,
    backend: Option<Box<dyn GraphicsBackend>>,
    ctx: Context,
    last_frame: Instant,
    start_time: Instant,
    init_error: Option<BackendError>,
    last_title_click: f64,
    last_cursor: CursorIcon,
    smooth_dt: f32,
    next_frame_at: Instant,
    frame_interval: Duration,
    last_applied_radius: f32,
    last_applied_maximized: bool,
}

impl<F: FnMut(&mut Context)> RainbowApp<F> {
    fn create_backend(
        preferred: PreferredBackend,
        window: &Arc<Window>,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn GraphicsBackend>, BackendError> {
        #[cfg(target_os = "windows")]
        {
            match preferred {
                PreferredBackend::Vulkan => {
                    let b = crate::backend::vulkan::VulkanBackend::new_for_window(
                        window.as_ref(),
                        width,
                        height,
                    )?;
                    Ok(Box::new(b))
                }
                PreferredBackend::Auto | PreferredBackend::DirectX12 => {
                    let b = crate::backend::dx12::Dx12Backend::new(window.as_ref(), width, height)?;
                    Ok(Box::new(b))
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            let _ = (preferred, window);
            let b = crate::backend::vulkan::VulkanBackend::new(width, height)?;
            Ok(Box::new(b))
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (preferred, window, width, height);
            let b = crate::backend::metal::MetalBackend::new()?;
            Ok(Box::new(b))
        }
    }

    fn edge_resize_dir(&self, pos: Vec2, w: f32, h: f32) -> Option<ResizeDirection> {
        if !self.config.custom_title_bar {
            return None;
        }
        if self.window.as_ref().is_some_and(|win| win.is_maximized()) {
            return None;
        }
        let b = 6.0;
        let left = pos.x < b;
        let right = pos.x > w - b;
        let top = pos.y < b;
        let bottom = pos.y > h - b;
        match (left, right, top, bottom) {
            (true, _, true, _) => Some(ResizeDirection::NorthWest),
            (_, true, true, _) => Some(ResizeDirection::NorthEast),
            (true, _, _, true) => Some(ResizeDirection::SouthWest),
            (_, true, _, true) => Some(ResizeDirection::SouthEast),
            (true, _, _, _) => Some(ResizeDirection::West),
            (_, true, _, _) => Some(ResizeDirection::East),
            (_, _, true, _) => Some(ResizeDirection::North),
            (_, _, _, true) => Some(ResizeDirection::South),
            _ => None,
        }
    }

    fn draw_custom_title_bar(
        &mut self,
        window: &Window,
        event_loop: &ActiveEventLoop,
        width: f32,
    ) {
        if !self.config.custom_title_bar {
            return;
        }
        let h = self.config.title_bar_height;
        let btn_w = 46.0;
        let bar_rect = Rect::new(0.0, 0.0, width, h);
        let close_rect = Rect::new(width - btn_w, 0.0, btn_w, h);
        let max_rect = Rect::new(width - btn_w * 2.0, 0.0, btn_w, h);
        let min_rect = Rect::new(width - btn_w * 3.0, 0.0, btn_w, h);

        let prev_layer = self.ctx.draw.current_layer();
        self.ctx.draw.set_layer(1);

        // Bar surface (matte solid when glass OFF, neutral liquid glass when glass ON)
        let mat = self.ctx.theme.surface_glass;
        let solid = self.ctx.theme.surface_solid;
        let border = self.ctx.theme.border_solid;
        let glass_on = self.ctx.theme.glass_enabled;
        self.ctx
            .draw
            .add_surface(bar_rect, 0.0, glass_on, &mat, solid, Color::TRANSPARENT, 1.0);
        self.ctx.draw.add_line(
            Vec2::new(0.0, h - 0.5),
            Vec2::new(width, h - 0.5),
            1.0,
            border,
        );

        // App title on the left
        self.ctx.draw.add_text(
            &mut self.ctx.font,
            Vec2::new(16.0, (h - 15.0) * 0.5 - 1.0),
            14.0,
            self.ctx.theme.text_primary,
            &self.config.title,
        );

        // Optional status readout right before window buttons
        if !self.ctx.title_bar_status.is_empty() {
            let status = self.ctx.title_bar_status.clone();
            let (sw, _) = self.ctx.font.measure_text(&status, 12.0);
            self.ctx.draw.add_text(
                &mut self.ctx.font,
                Vec2::new(min_rect.x - sw - 18.0, (h - 13.0) * 0.5 - 1.0),
                12.0,
                self.ctx.theme.text_muted,
                &status,
            );
        }

        // Hit-test window control buttons
        let min_hov = min_rect.contains(self.ctx.input.mouse_pos);
        let max_hov = max_rect.contains(self.ctx.input.mouse_pos);
        let close_hov = close_rect.contains(self.ctx.input.mouse_pos);

        let min_a = self.ctx.anim.animate_bool(Id::new("__tb_min"), min_hov, 18.0);
        let max_a = self.ctx.anim.animate_bool(Id::new("__tb_max"), max_hov, 18.0);
        let close_a = self.ctx.anim.animate_bool(Id::new("__tb_close"), close_hov, 18.0);

        if min_a > 0.01 {
            self.ctx
                .draw
                .add_rect_filled(min_rect, 0.0, self.ctx.theme.control_bg_hover.mul_alpha(min_a));
        }
        if max_a > 0.01 {
            self.ctx
                .draw
                .add_rect_filled(max_rect, 0.0, self.ctx.theme.control_bg_hover.mul_alpha(max_a));
        }
        if close_a > 0.01 {
            self.ctx
                .draw
                .add_rect_filled(close_rect, 0.0, Color::rgba(0.84, 0.24, 0.24, 0.92 * close_a));
        }

        let icon_col = self.ctx.theme.text_secondary;
        let close_icon_col = icon_col.lerp(Color::WHITE, close_a);

        // Minimize glyph (—)
        let mc = min_rect.center();
        self.ctx.draw.add_line(
            Vec2::new(mc.x - 5.5, mc.y),
            Vec2::new(mc.x + 5.5, mc.y),
            1.35,
            icon_col,
        );

        // Maximize / Restore glyph (□)
        let xc = max_rect.center();
        let is_max = window.is_maximized();
        if is_max {
            self.ctx.draw.add_rect(
                Rect::new(xc.x - 3.5, xc.y - 5.5, 8.5, 8.5),
                1.0,
                Color::TRANSPARENT,
                1.2,
                icon_col,
            );
            self.ctx.draw.add_rect(
                Rect::new(xc.x - 5.5, xc.y - 3.5, 8.5, 8.5),
                1.0,
                if glass_on { Color::TRANSPARENT } else { solid },
                1.2,
                icon_col,
            );
        } else {
            self.ctx.draw.add_rect(
                Rect::new(xc.x - 5.0, xc.y - 5.0, 10.0, 10.0),
                1.0,
                Color::TRANSPARENT,
                1.25,
                icon_col,
            );
        }

        // Close glyph (×)
        let cc = close_rect.center();
        self.ctx.draw.add_line(
            Vec2::new(cc.x - 4.8, cc.y - 4.8),
            Vec2::new(cc.x + 4.8, cc.y + 4.8),
            1.35,
            close_icon_col,
        );
        self.ctx.draw.add_line(
            Vec2::new(cc.x + 4.8, cc.y - 4.8),
            Vec2::new(cc.x - 4.8, cc.y + 4.8),
            1.35,
            close_icon_col,
        );

        // Handle clicks (close / maximize / minimize)
        if self.ctx.input.is_released(MouseButton::Left) {
            if close_hov {
                event_loop.exit();
            } else if max_hov {
                window.set_maximized(!is_max);
            } else if min_hov {
                window.set_minimized(true);
            }
        }

        self.ctx.draw.set_layer(prev_layer);
    }
}

impl<F: FnMut(&mut Context)> ApplicationHandler for RainbowApp<F> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title(&self.config.title)
            .with_decorations(!self.config.custom_title_bar)
            .with_inner_size(LogicalSize::new(self.config.width, self.config.height));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.init_error = Some(BackendError::Init(e.to_string()));
                event_loop.exit();
                return;
            }
        };
        let size = window.inner_size();
        match Self::create_backend(self.config.backend, &window, size.width, size.height) {
            Ok(backend) => {
                println!(
                    "[rainbowui] Backend ready: {} — Adapter: {} (software: {})",
                    backend.info().kind.name(),
                    backend.info().adapter_name,
                    backend.info().is_software
                );
                let hz = window
                    .current_monitor()
                    .and_then(|m| m.refresh_rate_millihertz())
                    .map(|mhz| (mhz as f64 / 1000.0).clamp(60.0, 144.0))
                    .unwrap_or(60.0);
                self.frame_interval = Duration::from_secs_f64(1.0 / hz);
                self.next_frame_at = Instant::now();
                let init_r = self.config.window_corner_radius.max(0.0);
                let is_max = window.is_maximized();
                apply_window_corner_radius(&window, size.width, size.height, if is_max { 0.0 } else { init_r });
                self.last_applied_radius = init_r;
                self.last_applied_maximized = is_max;
                self.backend = Some(backend);
                self.window = Some(window);
                self.last_frame = Instant::now();
                self.start_time = Instant::now();
            }
            Err(err) => {
                self.init_error = Some(err);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.as_ref().cloned() else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::DroppedFile(path) => {
                self.ctx.dropped_files.push(path);
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    if let Some(backend) = self.backend.as_mut() {
                        if let Err(err) = backend.resize(new_size.width, new_size.height) {
                            eprintln!("[rainbowui] resize error: {err}");
                        }
                    }
                    let target_r = self
                        .ctx
                        .app_window_radius
                        .unwrap_or(self.config.window_corner_radius)
                        .max(0.0);
                    let is_max = window.is_maximized();
                    apply_window_corner_radius(
                        &window,
                        new_size.width,
                        new_size.height,
                        if is_max { 0.0 } else { target_r },
                    );
                    self.last_applied_radius = target_r;
                    self.last_applied_maximized = is_max;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = Vec2::new(position.x as f32, position.y as f32);
                self.ctx.input.on_mouse_move(p);
                let sz = window.inner_size();
                let icon = match self.edge_resize_dir(p, sz.width as f32, sz.height as f32) {
                    Some(ResizeDirection::North | ResizeDirection::South) => CursorIcon::NsResize,
                    Some(ResizeDirection::East | ResizeDirection::West) => CursorIcon::EwResize,
                    Some(ResizeDirection::NorthWest | ResizeDirection::SouthEast) => {
                        CursorIcon::NwseResize
                    }
                    Some(ResizeDirection::NorthEast | ResizeDirection::SouthWest) => {
                        CursorIcon::NeswResize
                    }
                    None => CursorIcon::Default,
                };
                if icon != self.last_cursor {
                    self.last_cursor = icon;
                    window.set_cursor(icon);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let btn = match button {
                    WinitButton::Left => MouseButton::Left,
                    WinitButton::Right => MouseButton::Right,
                    WinitButton::Middle => MouseButton::Middle,
                    _ => return,
                };
                let t = self.start_time.elapsed().as_secs_f64();

                // Borderless window 8-edge resize & native OS title-bar drag
                if btn == MouseButton::Left && state == ElementState::Pressed {
                    let sz = window.inner_size();
                    let w = sz.width as f32;
                    let h = sz.height as f32;
                    let pos = self.ctx.input.mouse_pos;
                    if let Some(dir) = self.edge_resize_dir(pos, w, h) {
                        let _ = window.drag_resize_window(dir);
                        return;
                    }
                    if self.config.custom_title_bar
                        && pos.y >= 0.0
                        && pos.y < self.config.title_bar_height
                        && pos.x < w - 46.0 * 3.0
                    {
                        if t - self.last_title_click < 0.30 {
                            window.set_maximized(!window.is_maximized());
                            self.last_title_click = -10.0;
                            return;
                        }
                        self.last_title_click = t;
                        let _ = window.drag_window();
                        return;
                    }
                }

                self.ctx
                    .input
                    .on_mouse_button(btn, state == ElementState::Pressed, t);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(x, y),
                    MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32 / 24.0, p.y as f32 / 24.0),
                };
                self.ctx.input.on_scroll(d);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match &event.logical_key {
                        WinitKey::Named(NamedKey::Backspace) => self.ctx.input.on_key_pressed(Key::Backspace),
                        WinitKey::Named(NamedKey::Delete) => self.ctx.input.on_key_pressed(Key::Delete),
                        WinitKey::Named(NamedKey::Enter) => self.ctx.input.on_key_pressed(Key::Enter),
                        WinitKey::Named(NamedKey::Tab) => self.ctx.input.on_key_pressed(Key::Tab),
                        WinitKey::Named(NamedKey::Escape) => self.ctx.input.on_key_pressed(Key::Escape),
                        WinitKey::Named(NamedKey::ArrowLeft) => self.ctx.input.on_key_pressed(Key::Left),
                        WinitKey::Named(NamedKey::ArrowRight) => self.ctx.input.on_key_pressed(Key::Right),
                        WinitKey::Named(NamedKey::ArrowUp) => self.ctx.input.on_key_pressed(Key::Up),
                        WinitKey::Named(NamedKey::ArrowDown) => self.ctx.input.on_key_pressed(Key::Down),
                        WinitKey::Named(NamedKey::Space) => self.ctx.input.on_key_pressed(Key::Space),
                        _ => {}
                    }
                    if let Some(txt) = &event.text {
                        if !txt.chars().all(|c| c.is_control()) {
                            self.ctx.input.on_text(txt.as_str());
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let raw_dt = now.duration_since(self.last_frame).as_secs_f32().clamp(1.0 / 240.0, 0.05);
                self.last_frame = now;
                // Smooth frame delta removes micro-jitter from OS scheduler wobble without extra CPU
                self.smooth_dt = self.smooth_dt * 0.65 + raw_dt * 0.35;
                let dt = self.smooth_dt;

                let phys = window.inner_size();
                if phys.width > 0 && phys.height > 0 {
                    let w = phys.width as f32;
                    let h = phys.height as f32;
                    self.ctx.title_bar_height = if self.config.custom_title_bar {
                        self.config.title_bar_height
                    } else {
                        0.0
                    };
                    self.ctx.begin_frame(w, h, dt);
                    (self.ui_fn)(&mut self.ctx);
                    self.draw_custom_title_bar(&window, event_loop, w);
                    self.ctx.end_frame();

                    // Dynamically update native OS app window corner radius only when changed
                    let target_r = self
                        .ctx
                        .app_window_radius
                        .unwrap_or(self.config.window_corner_radius)
                        .clamp(0.0, 64.0);
                    let is_max = window.is_maximized();
                    if (target_r - self.last_applied_radius).abs() > 0.4
                        || is_max != self.last_applied_maximized
                    {
                        apply_window_corner_radius(
                            &window,
                            phys.width,
                            phys.height,
                            if is_max { 0.0 } else { target_r },
                        );
                        self.last_applied_radius = target_r;
                        self.last_applied_maximized = is_max;
                    }

                    if let Some(backend) = self.backend.as_mut() {
                        if let Err(err) = backend.render(&mut self.ctx) {
                            eprintln!("[rainbowui] render error: {err}");
                        }
                    }
                    let now = Instant::now();
                    self.next_frame_at = now + self.frame_interval;
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(w) = &self.window else {
            return;
        };
        let sz = w.inner_size();
        if sz.width == 0 || sz.height == 0 || w.is_minimized() == Some(true) {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let now = Instant::now();
        if now >= self.next_frame_at {
            w.request_redraw();
            self.next_frame_at = now + self.frame_interval;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame_at));
    }
}

/// Applies exact custom corner rounding to the native OS application window.
/// Uses Win32 `CreateRoundRectRgn` + `SetWindowRgn` on Windows (works on both Win10 & Win11
/// with any custom pixel radius, automatically square when `radius_px <= 0.5` or maximized).
#[cfg(target_os = "windows")]
fn apply_window_corner_radius(window: &Window, width: u32, height: u32, radius_px: f32) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
    // SAFETY: `hwnd` is a valid live window owned by winit for the duration of this call.
    unsafe {
        if radius_px <= 0.5 || width == 0 || height == 0 {
            let _ = SetWindowRgn(hwnd, None, true);
        } else {
            let d = (radius_px * 2.0)
                .round()
                .clamp(1.0, width.min(height) as f32) as i32;
            let hrgn = CreateRoundRectRgn(0, 0, width as i32 + 1, height as i32 + 1, d, d);
            if !hrgn.is_invalid() {
                // Note: On success `SetWindowRgn` takes ownership of `hrgn` — do NOT delete it.
                let _ = SetWindowRgn(hwnd, Some(hrgn), true);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_window_corner_radius(_window: &Window, _width: u32, _height: u32, _radius_px: f32) {}
