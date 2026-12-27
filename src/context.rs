//! Core immediate-mode `Context` managing frames, ID stacks, input capture,
//! animations, layout containers, popups, tooltips, and toast notifications.

use std::collections::HashMap;

use crate::anim::AnimStore;
use crate::draw::DrawList;
use crate::font::FontAtlas;
use crate::id::Id;
use crate::media::MediaAtlas;
use crate::input::{InputState, MouseButton};
use crate::layout::{LayoutDir, LayoutFrame};
use crate::math::{Color, Padding, Rect, Vec2};
use crate::style::{FrameStats, Margin, StyleStack, UiDensity, WidgetStyle};
use crate::theme::Theme;

/// Transient toast notification displayed in the top-right corner.
#[derive(Debug, Clone)]
pub struct Toast {
    pub id: Id,
    pub title: String,
    pub message: String,
    pub color: Color,
    pub lifetime: f32,
    pub elapsed: f32,
}

/// Persistent geometry & collapse state for draggable floating windows.
#[derive(Debug, Clone)]
pub struct WindowState {
    pub pos: Vec2,
    pub size: Vec2,
    pub collapsed: bool,
    pub initialized: bool,
    pub open: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            pos: Vec2::new(60.0, 60.0),
            size: Vec2::new(360.0, 420.0),
            collapsed: false,
            initialized: false,
            open: true,
        }
    }
}

/// Widget interaction outcome returned by immediate-mode widgets.
#[derive(Debug, Clone, Copy, Default)]
pub struct Response {
    pub rect: Rect,
    pub hovered: bool,
    pub held: bool,
    pub clicked: bool,
    pub double_clicked: bool,
    pub changed: bool,
    pub focused: bool,
}

/// Top-level immediate-mode UI engine context.
pub struct Context {
    pub theme: Theme,
    pub anim: AnimStore,
    pub input: InputState,
    pub font: FontAtlas,
    pub media: MediaAtlas,
    pub draw: DrawList,
    pub viewport: Rect,
    pub hot_id: Id,
    pub active_id: Id,
    pub focus_id: Id,
    pub id_stack: Vec<Id>,
    pub layout_stack: Vec<LayoutFrame>,
    pub windows: HashMap<Id, WindowState>,
    pub window_order: Vec<Id>,
    pub open_popup: Option<Id>,
    /// True while a modal dialog is open; blocks all input outside the modal body.
    pub modal_blocking: bool,
    /// Temporarily true while evaluating widgets inside an active modal dialog body.
    pub inside_modal: bool,
    pub toasts: Vec<Toast>,
    pub tooltip_text: Option<(String, Vec2)>,
    pub clipboard_text: String,
    pub drag_origin: Vec2,
    pub drag_start_value: Vec2,
    pub frame_count: u64,
    pub fps_smoothed: f32,
    pub pointer_captured_by_window: bool,
    /// Height in pixels reserved at the top of the viewport for the custom OS window title bar.
    /// Zero when native OS decorations are used.
    pub title_bar_height: f32,
    /// Optional status readout shown on the right side of the custom title bar.
    pub title_bar_status: String,
    /// Optional live override for the outer OS application window corner radius in pixels.
    /// When `Some(r)`, `rainbowui::run` updates the native window corners dynamically (0 = square).
    pub app_window_radius: Option<f32>,
    /// Files dragged and dropped onto the application window this frame (images, videos, etc.).
    pub dropped_files: Vec<std::path::PathBuf>,
    /// Scoped per-widget style/margin/padding/color override stack.
    pub style_stack: StyleStack,
    /// Real-time performance & culling telemetry updated every frame.
    pub stats: FrameStats,
    frame_start_instant: Option<std::time::Instant>,
    next_toast_seq: usize,
    overlay_queue: Vec<Id>,
    window_rect_cache: HashMap<Id, Rect>,
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Self {
            theme: Theme::default(),
            anim: AnimStore::new(),
            input: InputState::default(),
            font: FontAtlas::new_system(),
            media: MediaAtlas::new(),
            draw: DrawList::new(),
            viewport: Rect::new(0.0, 0.0, 1280.0, 800.0),
            hot_id: Id::NONE,
            active_id: Id::NONE,
            focus_id: Id::NONE,
            id_stack: vec![Id::new("rainbowui_root")],
            layout_stack: Vec::new(),
            windows: HashMap::new(),
            window_order: Vec::new(),
            open_popup: None,
            modal_blocking: false,
            inside_modal: false,
            toasts: Vec::new(),
            tooltip_text: None,
            clipboard_text: String::new(),
            drag_origin: Vec2::ZERO,
            drag_start_value: Vec2::ZERO,
            frame_count: 0,
            fps_smoothed: 60.0,
            pointer_captured_by_window: false,
            title_bar_height: 0.0,
            title_bar_status: String::new(),
            app_window_radius: None,
            dropped_files: Vec::new(),
            style_stack: StyleStack::new(),
            stats: FrameStats::default(),
            frame_start_instant: None,
            next_toast_seq: 1,
            overlay_queue: Vec::new(),
            window_rect_cache: HashMap::new(),
        }
    }

    /// Starts a new immediate-mode UI frame.
    pub fn begin_frame(&mut self, width: f32, height: f32, dt: f32) {
        self.frame_start_instant = Some(std::time::Instant::now());
        let safe_dt = dt.clamp(1.0 / 240.0, 0.05);
        self.viewport = Rect::new(0.0, 0.0, width.max(1.0), height.max(1.0));
        self.anim.begin_frame(safe_dt);
        self.input.prepare_frame();
        self.draw.clear(self.viewport);
        self.style_stack.clear();
        self.layout_stack.clear();
        self.layout_stack
            .push(LayoutFrame::new(self.viewport, LayoutDir::Vertical, self.theme.item_spacing, 0.0));
        self.hot_id = Id::NONE;
        self.tooltip_text = None;
        self.inside_modal = false;
        self.overlay_queue.clear();
        self.pointer_captured_by_window = false;
        self.id_stack.clear();
        self.id_stack.push(Id::new("rainbowui_root"));

        // Update smoothed FPS
        let inst_fps = 1.0 / safe_dt;
        self.fps_smoothed += (inst_fps - self.fps_smoothed) * 0.08;

        // Advance active toasts
        for t in &mut self.toasts {
            t.elapsed += safe_dt;
        }
        self.toasts.retain(|t| t.elapsed < t.lifetime + 0.35);

        self.frame_count += 1;
    }

    /// Finalizes the immediate-mode UI frame (renders toasts & tooltips on the overlay layer,
    /// clears transient input events).
    pub fn end_frame(&mut self) {
        // Render floating tooltips and toast notifications on overlay glass layer 1
        self.draw.set_layer(1);
        self.render_toasts();
        self.render_tooltip();
        self.draw.set_layer(0);

        if self.input.is_released(MouseButton::Left) {
            self.active_id = Id::NONE;
        }
        self.dropped_files.clear();
        self.input.end_frame();

        let frame_ms = self
            .frame_start_instant
            .map(|t| t.elapsed().as_secs_f32() * 1000.0)
            .unwrap_or(0.0);
        let avg = if self.stats.avg_frame_ms <= 0.0001 {
            frame_ms
        } else {
            self.stats.avg_frame_ms * 0.92 + frame_ms * 0.08
        };
        let peak = if self.frame_count % 120 == 0 {
            frame_ms
        } else {
            self.stats.peak_frame_ms.max(frame_ms)
        };
        self.stats = FrameStats {
            draw_calls: self.draw.commands.len() as u32,
            quads_emitted: self.draw.quads_emitted,
            quads_culled: self.draw.quads_culled,
            vertices: self.draw.vertices.len() as u32,
            indices: self.draw.indices.len() as u32,
            frame_ms,
            avg_frame_ms: avg,
            peak_frame_ms: peak,
            fps: self.fps_smoothed,
            estimated_vtx_kb: (self.draw.vertices.len() * std::mem::size_of::<crate::draw::UiVertex>()) as f32 / 1024.0,
            active_animations: if self.anim.any_active { 1 } else { 0 },
            glass_enabled: self.theme.glass_enabled,
        };
    }

    /// Runs `body` inside a scoped [`WidgetStyle`] override (popped automatically on exit).
    pub fn with_style<R>(&mut self, style: WidgetStyle, body: impl FnOnce(&mut Self) -> R) -> R {
        self.style_stack.push(style);
        let r = body(self);
        self.style_stack.pop();
        r
    }

    /// Runs `body` with outer CSS-style [`Margin`] applied to the active layout region.
    pub fn with_margin<R>(&mut self, margin: impl Into<Margin>, body: impl FnOnce(&mut Self) -> R) -> R {
        let m = margin.into();
        let style_spacing = self.style_stack.current().item_spacing;
        let parent = self.layout_mut();
        let start_y = parent.cursor.y + m.top;
        let bounds = Rect::new(
            parent.cursor.x + m.left,
            start_y,
            (parent.available_width() - m.horizontal()).max(20.0),
            (parent.available_height() - m.vertical()).max(0.0),
        );
        let spacing = style_spacing.unwrap_or(parent.spacing);
        self.layout_stack
            .push(LayoutFrame::new(bounds, LayoutDir::Vertical, spacing, 0.0));
        let res = body(self);
        let finished = self.layout_stack.pop().expect("pushed above");
        let used_h = finished.content_height();
        let parent = self.layout_mut();
        parent.cursor.y = start_y + used_h + m.bottom;
        parent.max_extent.y = parent.max_extent.y.max(parent.cursor.y);
        parent.max_extent.x = parent.max_extent.x.max(finished.max_extent.x + m.right);
        res
    }

    /// Runs `body` with inner [`Padding`] applied as a nested layout container.
    pub fn with_padding<R>(&mut self, pad: Padding, body: impl FnOnce(&mut Self) -> R) -> R {
        self.with_margin(Margin::from(pad), body)
    }

    /// Runs `body` with a custom item spacing override.
    pub fn with_spacing<R>(&mut self, spacing: f32, body: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.theme.item_spacing;
        self.theme.item_spacing = spacing.max(0.0);
        let prev_frame = self.layout().spacing;
        self.layout_mut().spacing = spacing.max(0.0);
        let res = body(self);
        self.theme.item_spacing = old;
        self.layout_mut().spacing = prev_frame;
        res
    }

    /// Runs `body` with a temporary [`UiDensity`] preset override.
    pub fn with_density<R>(&mut self, density: UiDensity, body: impl FnOnce(&mut Self) -> R) -> R {
        let s = self.style_stack.current().clone();
        self.with_style(
            s.density(density).spacing(density.item_spacing()),
            |ctx| ctx.with_spacing(density.item_spacing(), body),
        )
    }

    /// Runs `body` with Liquid Glass temporarily enabled or disabled.
    pub fn with_glass<R>(&mut self, enabled: bool, body: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.theme.glass_enabled;
        self.theme.glass_enabled = enabled;
        let res = body(self);
        self.theme.glass_enabled = old;
        res
    }

    /// Runs `body` with a temporary accent color override.
    pub fn with_accent<R>(&mut self, accent: Color, body: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.theme.accent;
        let old_txt = self.theme.accent_text;
        self.theme.accent = accent;
        self.theme.accent_text = accent.readable_text_on();
        let res = body(self);
        self.theme.accent = old;
        self.theme.accent_text = old_txt;
        res
    }

    /// Indents subsequent widgets by `amount` pixels horizontally.
    pub fn indent<R>(&mut self, amount: f32, body: impl FnOnce(&mut Self) -> R) -> R {
        self.with_margin(Margin::left(amount), body)
    }

    /// Effective item spacing respecting active [`StyleStack`] overrides.
    #[inline]
    pub fn effective_spacing(&self) -> f32 {
        self.style_stack.current().item_spacing.unwrap_or(self.theme.item_spacing)
    }

    /// Effective control rounding respecting active [`StyleStack`] overrides.
    #[inline]
    pub fn effective_rounding(&self) -> f32 {
        self.style_stack.current().rounding.unwrap_or(self.theme.rounding_control)
    }

    /// Effective text color respecting active [`StyleStack`] overrides.
    #[inline]
    pub fn effective_text_color(&self) -> Color {
        self.style_stack.current().text_color.unwrap_or(self.theme.text_primary)
    }

    /// Effective accent color respecting active [`StyleStack`] overrides.
    #[inline]
    pub fn effective_accent(&self) -> Color {
        self.style_stack.current().accent.unwrap_or(self.theme.accent)
    }

    /// Effective font size respecting active [`StyleStack`] overrides.
    #[inline]
    pub fn effective_font_size(&self) -> f32 {
        self.style_stack.current().font_size.unwrap_or(self.theme.font_size)
    }

    /// Adds both horizontal and vertical margin spacer.
    pub fn margin_space(&mut self, horizontal: f32, vertical: f32) {
        let l = self.layout_mut();
        match l.dir {
            LayoutDir::Vertical => l.cursor.y += vertical,
            LayoutDir::Horizontal => l.cursor.x += horizontal,
        }
    }

    /// Pushes a unique ID scope (for loops or repeated widget labels).
    pub fn push_id(&mut self, label: &str) {
        let parent = self.id_stack.last().copied().unwrap_or(Id::new("root"));
        self.id_stack.push(parent.with(label));
    }

    pub fn push_id_index(&mut self, index: usize) {
        let parent = self.id_stack.last().copied().unwrap_or(Id::new("root"));
        self.id_stack.push(parent.with_index(index));
    }

    pub fn pop_id(&mut self) {
        if self.id_stack.len() > 1 {
            self.id_stack.pop();
        }
    }

    #[inline]
    pub fn make_id(&self, label: &str) -> Id {
        let parent = self.id_stack.last().copied().unwrap_or(Id::new("root"));
        parent.with(label)
    }

    /// Pushes a toast notification with smooth slide-in & auto-dismiss animation.
    pub fn push_toast(&mut self, title: impl Into<String>, message: impl Into<String>, color: Color) {
        let id = Id::new("toast").with_index(self.next_toast_seq);
        self.next_toast_seq += 1;
        self.toasts.push(Toast {
            id,
            title: title.into(),
            message: message.into(),
            color,
            lifetime: 3.4,
            elapsed: 0.0,
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    /// Sets tooltip text to appear near the cursor at the end of this frame.
    pub fn set_tooltip(&mut self, text: impl Into<String>) {
        self.tooltip_text = Some((text.into(), self.input.mouse_pos));
    }

    /// Begins a horizontal row layout block inside the current container.
    pub fn begin_row(&mut self, spacing: f32) {
        let parent = self.layout_mut();
        let bounds = Rect::new(
            parent.cursor.x,
            parent.cursor.y,
            parent.available_width(),
            parent.available_height(),
        );
        self.layout_stack
            .push(LayoutFrame::new(bounds, LayoutDir::Horizontal, spacing, 0.0));
    }

    /// Ends the current horizontal row layout block and advances the parent vertically.
    pub fn end_row(&mut self) {
        if self.layout_stack.len() > 1 {
            let finished = self.layout_stack.pop().expect("len checked");
            let used_h = finished.line_height.max(finished.content_height());
            let parent = self.layout_mut();
            parent.cursor.y += used_h + parent.spacing;
            parent.max_extent.y = parent.max_extent.y.max(parent.cursor.y);
            parent.max_extent.x = parent.max_extent.x.max(finished.max_extent.x);
        }
    }

    #[inline]
    pub fn layout(&self) -> &LayoutFrame {
        self.layout_stack.last().expect("root layout always present")
    }

    #[inline]
    pub fn layout_mut(&mut self) -> &mut LayoutFrame {
        self.layout_stack.last_mut().expect("root layout always present")
    }

    /// Allocates space for a widget in the active layout container.
    #[inline]
    pub fn allocate(&mut self, size: Vec2) -> Rect {
        self.layout_mut().allocate(size)
    }

    /// Adds vertical spacing in the current layout.
    pub fn space(&mut self, amount: f32) {
        let l = self.layout_mut();
        match l.dir {
            LayoutDir::Vertical => l.cursor.y += amount,
            LayoutDir::Horizontal => l.cursor.x += amount,
        }
    }

    /// Generic hot/active/click hit-test helper respecting clip rects and popup blocking.
    pub fn interact(&mut self, id: Id, rect: Rect, block_by_popup: bool) -> Response {
        let clip = self.draw.current_clip();
        let in_rect = clip.contains(self.input.mouse_pos) && rect.contains(self.input.mouse_pos);
        let modal_blocks = self.modal_blocking && !self.inside_modal;
        let popup_blocks = modal_blocks || (block_by_popup && self.open_popup.is_some());

        let mut resp = Response {
            rect,
            focused: self.focus_id == id,
            ..Default::default()
        };

        if in_rect && !popup_blocks {
            self.hot_id = id;
            resp.hovered = true;
            if self.input.is_pressed(MouseButton::Left) {
                self.active_id = id;
                self.focus_id = id;
                resp.focused = true;
            }
            if self.input.double_clicked {
                resp.double_clicked = true;
            }
        } else if self.input.is_pressed(MouseButton::Left) && self.focus_id == id && !popup_blocks
        {
            self.focus_id = Id::NONE;
            resp.focused = false;
        }

        if self.active_id == id && !modal_blocks {
            resp.held = self.input.is_down(MouseButton::Left);
            if self.input.is_released(MouseButton::Left) && in_rect {
                resp.clicked = true;
            }
        }

        resp
    }

    pub fn register_window_rect(&mut self, id: Id, rect: Rect) {
        self.window_rect_cache.insert(id, rect);
        if !self.window_order.contains(&id) {
            self.window_order.push(id);
        }
    }

    pub fn is_mouse_over_any_window(&self) -> bool {
        self.window_rect_cache
            .values()
            .any(|r| r.contains(self.input.mouse_pos))
    }

    fn render_toasts(&mut self) {
        if self.toasts.is_empty() {
            return;
        }
        let toast_w = 290.0;
        let toast_h = 62.0;
        let gap = 10.0;
        let mut target_y = 20.0;

        for toast in self.toasts.clone().iter().rev() {
            let enter = (toast.elapsed / 0.28).clamp(0.0, 1.0);
            let exit = ((toast.lifetime + 0.30 - toast.elapsed) / 0.30).clamp(0.0, 1.0);
            let alpha = crate::anim::Easing::EaseOutCubic.sample(enter)
                * crate::anim::Easing::EaseInOutQuad.sample(exit);
            let slide = (1.0 - crate::anim::Easing::EaseOutBack.sample(enter)) * 42.0
                + (1.0 - exit) * 28.0;

            let anim_y = self
                .anim
                .spring(toast.id.with("__ty"), target_y, crate::anim::SpringConfig::FLUID);
            let rect = Rect::new(
                self.viewport.w - toast_w - 20.0 + slide,
                anim_y,
                toast_w,
                toast_h,
            );

            let mut mat = self.theme.popup_glass;
            mat.tint = mat.tint.lerp(toast.color.with_alpha(0.18), 0.14);
            let solid = self.theme.popup_solid;
            let border = self.theme.border_solid;
            let glass_on = self.theme.glass_enabled;
            self.draw
                .add_surface(rect, 12.0, glass_on, &mat, solid, border, alpha);

            // Accent left glow pill
            let accent_bar = Rect::new(rect.x + 8.0, rect.y + 12.0, 4.0, rect.h - 24.0);
            self.draw
                .add_rect_filled(accent_bar, 2.0, toast.color.mul_alpha(alpha));

            // Title & message
            self.draw.add_text(
                &mut self.font,
                Vec2::new(rect.x + 22.0, rect.y + 10.0),
                13.5,
                self.theme.text_primary.mul_alpha(alpha),
                &toast.title,
            );
            self.draw.add_text(
                &mut self.font,
                Vec2::new(rect.x + 22.0, rect.y + 30.0),
                12.0,
                self.theme.text_secondary.mul_alpha(alpha),
                &toast.message,
            );

            // Countdown shimmer progress bar
            let frac = (1.0 - toast.elapsed / toast.lifetime).clamp(0.0, 1.0);
            let bar_bg = Rect::new(rect.x + 14.0, rect.bottom() - 6.0, rect.w - 28.0, 2.5);
            self.draw
                .add_rect_filled(bar_bg, 1.5, Color::rgba(1.0, 1.0, 1.0, 0.14 * alpha));
            let bar_fill = Rect::new(bar_bg.x, bar_bg.y, bar_bg.w * frac, bar_bg.h);
            self.draw
                .add_rect_filled(bar_fill, 1.5, toast.color.mul_alpha(0.9 * alpha));

            target_y += toast_h + gap;
        }
    }

    fn render_tooltip(&mut self) {
        let Some((text, pos)) = self.tooltip_text.clone() else {
            self.anim.set_float(Id::new("__tooltip_alpha"), 0.0);
            return;
        };
        let (tw, th) = self.font.measure_text(&text, 12.5);
        let pad_x = 12.0;
        let pad_y = 7.0;
        let mut rect = Rect::new(pos.x + 14.0, pos.y + 16.0, tw + pad_x * 2.0, th + pad_y * 2.0);
        if rect.right() > self.viewport.w - 8.0 {
            rect.x = self.viewport.w - rect.w - 8.0;
        }
        if rect.bottom() > self.viewport.h - 8.0 {
            rect.y = pos.y - rect.h - 10.0;
        }
        let fade = self
            .anim
            .animate_float(Id::new("__tooltip_alpha"), 1.0, 16.0);
        self.draw.add_surface(
            rect,
            8.0,
            self.theme.glass_enabled,
            &self.theme.popup_glass,
            self.theme.popup_solid,
            self.theme.border_solid,
            fade,
        );
        self.draw.add_text(
            &mut self.font,
            Vec2::new(rect.x + pad_x, rect.y + pad_y - 1.0),
            12.5,
            self.theme.text_primary.mul_alpha(fade),
            &text,
        );
    }
}
