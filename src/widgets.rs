//! Complete library of ImGui-style immediate-mode widgets with rich spring animations
//! and genuine Liquid Glass optical surfaces.

use std::f32::consts::{PI, TAU};

use crate::anim::{Easing, SpringConfig};
use crate::context::{Context, Response, WindowState};
use crate::input::{Key, MouseButton};
use crate::layout::{LayoutDir, LayoutFrame};
use crate::math::{Color, Padding, Rect, Vec2};

/// Visual style variants for [`button_styled`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Glass,
    Secondary,
    Ghost,
    Danger,
    Success,
}

// =============================================================================
// WINDOWS & CONTAINERS
// =============================================================================

/// Draggable, collapsible Liquid Glass floating window.
pub fn window(
    ctx: &mut Context,
    title: &str,
    default_pos: Vec2,
    default_size: Vec2,
    body: impl FnOnce(&mut Context),
) {
    let id = ctx.make_id(title);
    let mut state = ctx.windows.get(&id).cloned().unwrap_or(WindowState {
        pos: default_pos,
        size: default_size,
        collapsed: false,
        initialized: true,
        open: true,
    });
    if !state.initialized {
        state.pos = default_pos;
        state.size = default_size;
        state.initialized = true;
    }
    if !state.open {
        return;
    }

    let title_h = 42.0;
    let expand_target = if state.collapsed { 0.0 } else { 1.0 };
    let expand = ctx
        .anim
        .spring(id.with("__expand"), expand_target, SpringConfig::FLUID);

    let full_h = state.size.y.max(120.0);
    let visible_h = title_h + (full_h - title_h) * expand.clamp(0.0, 1.05);

    // Smooth entry pop animation on first creation
    let intro = ctx
        .anim
        .spring_from(id.with("__intro"), 0.0, 1.0, SpringConfig::GENTLE);
    let intro_alpha = intro.clamp(0.0, 1.0);
    let intro_offset = (1.0 - intro_alpha) * 18.0;

    let mut win_rect = Rect::new(
        state.pos.x,
        state.pos.y + intro_offset,
        state.size.x,
        visible_h.max(title_h),
    );

    // Title bar dragging
    let title_rect = Rect::new(win_rect.x, win_rect.y, win_rect.w - 40.0, title_h);
    let drag_id = id.with("__drag");
    let _drag_resp = ctx.interact(drag_id, title_rect, true);
    if ctx.active_id == drag_id && ctx.input.is_down(MouseButton::Left) {
        if ctx.input.is_pressed(MouseButton::Left) {
            ctx.drag_origin = ctx.input.mouse_pos;
            ctx.drag_start_value = state.pos;
        }
        let target = ctx.drag_start_value + (ctx.input.mouse_pos - ctx.drag_origin);
        let min_y = (ctx.title_bar_height + 6.0).max(8.0);
        state.pos = target.clamp(
            Vec2::new(8.0, min_y),
            Vec2::new(
                (ctx.viewport.w - 100.0).max(8.0),
                (ctx.viewport.h - title_h - 8.0).max(min_y),
            ),
        );
        win_rect.x = state.pos.x;
        win_rect.y = state.pos.y;
    }

    // Instant 1:1 cursor tracking while dragging (zero rubber-band lag or choppiness!);
    // smooth analytical spring only when not actively held by the pointer.
    let is_dragging = ctx.active_id == drag_id && ctx.input.is_down(MouseButton::Left);
    let visual_pos = if is_dragging {
        ctx.anim.reset_spring(id.with("__vpos").with("__x"));
        ctx.anim.reset_spring(id.with("__vpos").with("__y"));
        state.pos
    } else {
        ctx.anim
            .spring_vec2(id.with("__vpos"), state.pos, SpringConfig::SNAPPY)
    };
    win_rect.x = visual_pos.x.round();
    win_rect.y = (visual_pos.y + intro_offset).round();

    // Collapse chevron hit button
    let collapse_rect = Rect::new(win_rect.right() - 36.0, win_rect.y + 7.0, 28.0, 28.0);
    let collapse_resp = ctx.interact(id.with("__collapse"), collapse_rect, true);
    if collapse_resp.clicked {
        state.collapsed = !state.collapsed;
    }

    // Track pointer capture & register rect
    if win_rect.contains(ctx.input.mouse_pos) {
        ctx.pointer_captured_by_window = true;
    }
    ctx.register_window_rect(id, win_rect);

    // Optional resize corner grip (bottom-right)
    if !state.collapsed {
        let grip_rect = Rect::new(win_rect.right() - 20.0, win_rect.bottom() - 20.0, 20.0, 20.0);
        let resize_id = id.with("__resize");
        let _ = ctx.interact(resize_id, grip_rect, true);
        if ctx.active_id == resize_id && ctx.input.is_down(MouseButton::Left) {
            if ctx.input.is_pressed(MouseButton::Left) {
                ctx.drag_origin = ctx.input.mouse_pos;
                ctx.drag_start_value = state.size;
            }
            let d = ctx.input.mouse_pos - ctx.drag_origin;
            state.size.x = (ctx.drag_start_value.x + d.x).max(240.0);
            state.size.y = (ctx.drag_start_value.y + d.y).max(160.0);
            win_rect.w = state.size.x;
        }
    }

    ctx.windows.insert(id, state.clone());

    // Render window surface (Liquid Glass when enabled, clean opaque matte panel when disabled)
    let rounding = ctx.theme.rounding_window;
    ctx.draw.add_surface(
        win_rect,
        rounding,
        ctx.theme.glass_enabled,
        &ctx.theme.surface_glass,
        ctx.theme.surface_solid,
        ctx.theme.border_solid,
        intro_alpha,
    );

    // Subtle header divider line
    if expand > 0.08 {
        let div_y = win_rect.y + title_h;
        ctx.draw.add_line(
            Vec2::new(win_rect.x + 12.0, div_y),
            Vec2::new(win_rect.right() - 12.0, div_y),
            1.0,
            ctx.theme.border_solid.mul_alpha(intro_alpha * expand.clamp(0.0, 1.0)),
        );
    }

    // Minimal monochrome window grip dot
    let dot_y = win_rect.y + title_h * 0.5;
    ctx.draw.add_circle_filled(
        Vec2::new(win_rect.x + 18.0, dot_y),
        3.5,
        ctx.theme.text_muted.mul_alpha(0.65 * intro_alpha),
    );

    // Title text (optically centered in title bar)
    ctx.draw.add_text_vcenter(
        &mut ctx.font,
        win_rect.x + 30.0,
        dot_y,
        ctx.theme.title_size,
        ctx.theme.text_primary.mul_alpha(intro_alpha),
        title,
    );

    // Animated collapse chevron
    let chev_hover = ctx.anim.animate_bool(id.with("__chev_h"), collapse_resp.hovered, 14.0);
    if chev_hover > 0.01 {
        ctx.draw.add_circle_filled(
            collapse_rect.center(),
            12.0,
            Color::rgba(1.0, 1.0, 1.0, 0.12 * chev_hover),
        );
    }
    let cc = collapse_rect.center();
    let angle = (1.0 - expand.clamp(0.0, 1.0)) * (-PI * 0.5);
    let rot = |dx: f32, dy: f32| {
        Vec2::new(
            cc.x + dx * angle.cos() - dy * angle.sin(),
            cc.y + dx * angle.sin() + dy * angle.cos(),
        )
    };
    let chev_col = ctx.theme.text_secondary.mul_alpha(intro_alpha);
    ctx.draw.add_line(rot(-4.5, -2.0), rot(0.0, 2.5), 1.8, chev_col);
    ctx.draw.add_line(rot(0.0, 2.5), rot(4.5, -2.0), 1.8, chev_col);

    // Render body with smooth scroll clipping
    if expand > 0.04 {
        let pad = ctx.theme.window_padding;
        let inner = Rect::new(
            win_rect.x + pad.left,
            win_rect.y + title_h + 10.0,
            (win_rect.w - pad.horizontal() - 6.0).max(20.0),
            (win_rect.h - title_h - pad.bottom.max(20.0)).max(0.0),
        );
        // Allow 2px horizontal clip bleed so glyphs with negative xmin (`U`, `P`, `R`, `W`)
        // never clip their leftmost anti-aliased pixel column against the window edge.
        ctx.draw.push_clip(Rect::new(
            inner.x - 2.0,
            inner.y,
            inner.w + 4.0,
            inner.h,
        ));
        ctx.push_id(title);

        let scroll_id = id.with("__scroll_y");
        let scroll_target_id = id.with("__scroll_target");
        let scroll_cur = ctx.anim.get_float(scroll_id, 0.0);

        ctx.layout_stack.push(LayoutFrame::new(
            inner,
            LayoutDir::Vertical,
            ctx.theme.item_spacing,
            scroll_cur,
        ));

        body(ctx);

        let finished = ctx.layout_stack.pop().expect("pushed above");
        let content_h = finished.content_height();
        let max_scroll = (content_h - inner.h + 16.0).max(0.0);

        let mut scroll_target = ctx.anim.get_float(scroll_target_id, 0.0);
        if inner.contains(ctx.input.mouse_pos) && ctx.open_popup.is_none() && !ctx.modal_blocking {
            if ctx.input.scroll_delta.y.abs() > 0.01 {
                scroll_target -= ctx.input.scroll_delta.y * 38.0;
            }
        }

        // Interactive draggable scrollbar track (strictly inset above resize grip)
        let track_top = win_rect.y + title_h + 10.0;
        let track_h = (win_rect.h - title_h - 34.0).max(24.0);
        let track_x = win_rect.right() - 10.0;
        let sb_id = id.with("__sb_drag");
        let mut dragging_sb = false;
        if max_scroll > 2.0 {
            let track_hit = Rect::new(track_x - 5.0, track_top, 14.0, track_h);
            let sb_resp = ctx.interact(sb_id, track_hit, true);
            if sb_resp.held {
                dragging_sb = true;
                let ratio = (inner.h / content_h).clamp(0.14, 1.0);
                let thumb_h = (track_h * ratio).max(26.0);
                let usable = (track_h - thumb_h).max(1.0);
                let frac = ((ctx.input.mouse_pos.y - track_top - thumb_h * 0.5) / usable).clamp(0.0, 1.0);
                scroll_target = frac * max_scroll;
            }
        }

        scroll_target = scroll_target.clamp(0.0, max_scroll);
        ctx.anim.set_float(scroll_target_id, scroll_target);
        let smooth_scroll = if dragging_sb {
            ctx.anim.set_float(scroll_id, scroll_target);
            scroll_target
        } else {
            ctx.anim
                .spring(scroll_id, scroll_target, SpringConfig::FLUID)
        };
        ctx.anim.set_float(scroll_id, smooth_scroll.clamp(0.0, max_scroll));

        ctx.pop_id();
        ctx.draw.pop_clip();

        // Auto-fading sleek theme-aware scrollbar with subtle track
        if max_scroll > 2.0 {
            let show_bar = dragging_sb
                || win_rect.contains(ctx.input.mouse_pos)
                || (scroll_target - smooth_scroll).abs() > 1.0;
            let bar_alpha = ctx
                .anim
                .animate_bool(id.with("__sb_a"), show_bar, 10.0)
                .max(0.28)
                * intro_alpha;
            let ratio = (inner.h / content_h).clamp(0.14, 1.0);
            let thumb_h = (track_h * ratio).max(26.0);
            let frac = (smooth_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb_y = track_top + frac * (track_h - thumb_h);
            let track_rect = Rect::new(track_x, track_top, 4.0, track_h);
            let thumb_rect = Rect::new(track_x, thumb_y, 4.0, thumb_h);
            ctx.draw
                .add_rect_filled(track_rect, 2.0, ctx.theme.border_solid.mul_alpha(0.45 * bar_alpha));
            ctx.draw.add_rect_filled(
                thumb_rect,
                2.0,
                ctx.theme
                    .text_muted
                    .lerp(ctx.theme.text_primary, if dragging_sb { 0.7 } else { 0.2 })
                    .mul_alpha(0.85 * bar_alpha),
            );
        }

        // Subtle resize grip arc
        let g = Vec2::new(win_rect.right() - 8.0, win_rect.bottom() - 8.0);
        let gc = ctx.theme.text_muted.mul_alpha(0.45 * intro_alpha);
        ctx.draw
            .add_line(Vec2::new(g.x - 5.0, g.y), Vec2::new(g.x, g.y - 5.0), 1.3, gc);
        ctx.draw
            .add_line(Vec2::new(g.x - 1.5, g.y + 1.0), Vec2::new(g.x + 1.0, g.y - 1.5), 1.3, gc);
    }
}

/// Nested frosted glass card container.
pub fn card(ctx: &mut Context, id_label: &str, body: impl FnOnce(&mut Context)) {
    let id = ctx.make_id(id_label);
    let pad = Padding::all(12.0);
    let est_h = ctx.anim.get_float(id.with("__card_h"), 80.0);
    let avail_w = ctx.layout().available_width();
    let card_rect = Rect::new(ctx.layout().cursor.x, ctx.layout().cursor.y, avail_w, est_h);

    ctx.draw.add_surface(
        card_rect,
        ctx.theme.rounding_card,
        ctx.theme.glass_enabled,
        &ctx.theme.panel_glass,
        ctx.theme.panel_solid,
        ctx.theme.border_solid,
        1.0,
    );

    let inner = card_rect.shrink_padding(pad);
    ctx.push_id(id_label);
    ctx.layout_stack.push(LayoutFrame::new(
        inner,
        LayoutDir::Vertical,
        ctx.theme.item_spacing * 0.85,
        0.0,
    ));
    body(ctx);
    let finished = ctx.layout_stack.pop().expect("pushed above");
    ctx.pop_id();

    let actual_h = (finished.content_height() + pad.vertical()).max(32.0);
    ctx.anim.set_float(id.with("__card_h"), actual_h);
    let parent = ctx.layout_mut();
    parent.cursor.y += actual_h + parent.spacing;
    parent.max_extent.y = parent.max_extent.y.max(parent.cursor.y);
}

/// Smooth animated collapsing section header.
pub fn collapsing_header(
    ctx: &mut Context,
    label: &str,
    default_open: bool,
    body: impl FnOnce(&mut Context),
) {
    let id = ctx.make_id(label);
    let open_key = id.with("__open");
    let mut is_open = ctx.anim.get_float(open_key, if default_open { 1.0 } else { 0.0 }) > 0.5;

    let rect = ctx.allocate(Vec2::new(0.0, 32.0));
    let resp = ctx.interact(id, rect, true);
    if resp.clicked {
        is_open = !is_open;
        ctx.anim.set_float(open_key, if is_open { 1.0 } else { 0.0 });
    }

    let hover = ctx.anim.animate_bool(id.with("__hov"), resp.hovered, 15.0);
    let expand = ctx
        .anim
        .spring(id.with("__exp"), if is_open { 1.0 } else { 0.0 }, SpringConfig::FLUID);

    let bg = ctx
        .theme
        .control_bg
        .lerp(ctx.theme.control_bg_hover, hover * 0.9);
    ctx.draw.add_rect(
        rect,
        ctx.theme.rounding_control,
        bg,
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.12 + hover * 0.14),
    );

    // Rotating chevron
    let cc = Vec2::new(rect.x + 15.0, rect.center().y);
    let angle = (1.0 - expand.clamp(0.0, 1.0)) * (-PI * 0.5);
    let rot = |dx: f32, dy: f32| {
        Vec2::new(
            cc.x + dx * angle.cos() - dy * angle.sin(),
            cc.y + dx * angle.sin() + dy * angle.cos(),
        )
    };
    ctx.draw
        .add_line(rot(-4.0, -2.0), rot(0.0, 2.0), 1.8, ctx.theme.text_secondary);
    ctx.draw
        .add_line(rot(0.0, 2.0), rot(4.0, -2.0), 1.8, ctx.theme.text_secondary);

    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x + 28.0, rect.y + 7.5),
        ctx.theme.font_size,
        ctx.theme.text_primary,
        label,
    );

    if expand > 0.04 {
        let target_h = ctx.anim.get_float(id.with("__body_h"), 40.0);
        let vis_h = target_h * expand.clamp(0.0, 1.04);
        let body_rect = Rect::new(
            ctx.layout().cursor.x + 10.0,
            ctx.layout().cursor.y,
            (ctx.layout().available_width() - 10.0).max(20.0),
            vis_h,
        );
        ctx.draw.push_clip(body_rect);
        ctx.push_id(label);
        ctx.layout_stack.push(LayoutFrame::new(
            body_rect,
            LayoutDir::Vertical,
            ctx.theme.item_spacing * 0.85,
            0.0,
        ));
        body(ctx);
        let finished = ctx.layout_stack.pop().expect("pushed above");
        ctx.pop_id();
        ctx.draw.pop_clip();

        ctx.anim.set_float(id.with("__body_h"), finished.content_height());
        let parent = ctx.layout_mut();
        parent.cursor.y += vis_h + parent.spacing * 0.5;
        parent.max_extent.y = parent.max_extent.y.max(parent.cursor.y);
    }
}

/// Smooth scrollable child region with auto-fading glass scrollbar.
pub fn scroll_area(ctx: &mut Context, id_label: &str, height: f32, body: impl FnOnce(&mut Context)) {
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, height));
    ctx.draw.add_rect(
        rect,
        ctx.theme.rounding_card * 0.75,
        Color::rgba(0.0, 0.0, 0.0, 0.14),
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.08),
    );
    let inner = rect.shrink(8.0);
    let scroll_id = id.with("__sy");
    let scroll_t_id = id.with("__syt");
    let cur = ctx.anim.get_float(scroll_id, 0.0);

    ctx.draw.push_clip(inner);
    ctx.push_id(id_label);
    ctx.layout_stack.push(LayoutFrame::new(
        inner,
        LayoutDir::Vertical,
        ctx.theme.item_spacing * 0.75,
        cur,
    ));
    body(ctx);
    let finished = ctx.layout_stack.pop().expect("pushed above");
    ctx.pop_id();
    ctx.draw.pop_clip();

    let content_h = finished.content_height();
    let max_scroll = (content_h - inner.h + 4.0).max(0.0);
    let mut target = ctx.anim.get_float(scroll_t_id, 0.0);
    if rect.contains(ctx.input.mouse_pos) && ctx.open_popup.is_none() {
        target -= ctx.input.scroll_delta.y * 34.0;
    }
    target = target.clamp(0.0, max_scroll);
    ctx.anim.set_float(scroll_t_id, target);
    let smooth = ctx.anim.spring(scroll_id, target, SpringConfig::FLUID);
    ctx.anim.set_float(scroll_id, smooth.clamp(0.0, max_scroll));

    if max_scroll > 2.0 {
        let ratio = (inner.h / content_h).clamp(0.14, 1.0);
        let thumb_h = (inner.h * ratio).max(20.0);
        let frac = (smooth / max_scroll).clamp(0.0, 1.0);
        let ty = inner.y + frac * (inner.h - thumb_h);
        ctx.draw.add_rect_filled(
            Rect::new(rect.right() - 6.0, ty, 3.0, thumb_h),
            1.5,
            Color::rgba(1.0, 1.0, 1.0, 0.42),
        );
    }
}

// =============================================================================
// TYPOGRAPHY & DECORATION
// =============================================================================

pub fn heading(ctx: &mut Context, text: &str) {
    let size = ctx.theme.heading_size;
    let (_, th) = ctx.font.measure_text(text, size);
    let rect = ctx.allocate(Vec2::new(0.0, th.max(size * 1.2)));
    ctx.draw
        .add_text(&mut ctx.font, rect.min(), size, ctx.theme.text_primary, text);
}

pub fn label(ctx: &mut Context, text: &str) {
    let col = ctx.theme.text_primary;
    label_colored(ctx, text, col);
}

pub fn label_secondary(ctx: &mut Context, text: &str) {
    let col = ctx.theme.text_secondary;
    label_colored(ctx, text, col);
}

pub fn label_colored(ctx: &mut Context, text: &str, color: Color) {
    let size = ctx.theme.font_size;
    let (tw, th) = ctx.font.measure_text(text, size);
    let w = if ctx.layout().dir == LayoutDir::Horizontal {
        tw + 4.0
    } else {
        0.0
    };
    let rect = ctx.allocate(Vec2::new(w, th.max(size * 1.2)));
    ctx.draw.add_text(&mut ctx.font, rect.min(), size, color, text);
}

/// Word-wrapped paragraph text so long sentences never clip at container edges.
pub fn label_wrapped(ctx: &mut Context, text: &str, color: Color) {
    let size = ctx.theme.font_size;
    let max_w = ctx.layout().available_width().max(60.0);
    let line_h = ctx.font.line_height(size).max(size * 1.28);
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let candidate = if cur.is_empty() {
                word.to_owned()
            } else {
                format!("{cur} {word}")
            };
            if ctx.font.measure_text(&candidate, size).0 <= max_w || cur.is_empty() {
                cur = candidate;
            } else {
                lines.push(cur);
                cur = word.to_owned();
            }
        }
        lines.push(cur);
    }
    for line in lines {
        let rect = ctx.allocate(Vec2::new(0.0, line_h));
        ctx.draw.add_text(&mut ctx.font, rect.min(), size, color, &line);
    }
}

pub fn caption(ctx: &mut Context, text: &str) {
    let size = ctx.theme.caption_size;
    let (_, th) = ctx.font.measure_text(text, size);
    let rect = ctx.allocate(Vec2::new(0.0, th.max(size * 1.15)));
    ctx.draw
        .add_text(&mut ctx.font, rect.min(), size, ctx.theme.text_muted, text);
}

pub fn badge(ctx: &mut Context, text: &str, color: Color) {
    let size = ctx.theme.caption_size;
    let (tw, _) = ctx.font.measure_text(text, size);
    let rect = ctx.allocate(Vec2::new(tw + 18.0, 22.0));
    ctx.draw.add_rect(
        rect,
        11.0,
        color.with_alpha(0.20),
        1.0,
        color.with_alpha(0.55),
    );
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x + 9.0, rect.y + 4.0),
        size,
        color.brighten(0.25),
        text,
    );
}

pub fn separator(ctx: &mut Context) {
    let rect = ctx.allocate(Vec2::new(0.0, 8.0));
    let y = rect.center().y;
    ctx.draw.add_line(
        Vec2::new(rect.x, y),
        Vec2::new(rect.right(), y),
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.12),
    );
}

// =============================================================================
// BUTTONS
// =============================================================================

/// Standard glassy primary/secondary button with spring press scale & ripple!
pub fn button(ctx: &mut Context, label: &str) -> bool {
    button_styled(ctx, label, ButtonVariant::Glass, 0.0).clicked
}

pub fn button_primary(ctx: &mut Context, label: &str) -> bool {
    button_styled(ctx, label, ButtonVariant::Primary, 0.0).clicked
}

pub fn button_styled(
    ctx: &mut Context,
    text: &str,
    variant: ButtonVariant,
    width: f32,
) -> Response {
    let id = ctx.make_id(text);
    let size = ctx.theme.font_size;
    let (tw, _) = ctx.font.measure_text(text, size);
    let w = if width > 0.0 {
        width
    } else if ctx.layout().dir == LayoutDir::Horizontal {
        tw + 30.0
    } else {
        0.0
    };
    let rect = ctx.allocate(Vec2::new(w, 36.0));
    let resp = ctx.interact(id, rect, true);

    if resp.hovered && ctx.input.is_pressed(MouseButton::Left) {
        let r_max = rect.w.max(rect.h) * 0.95;
        ctx.anim
            .spawn_ripple(id, ctx.input.mouse_pos, r_max, Color::rgba(1.0, 1.0, 1.0, 0.28));
    }

    let hover = ctx.anim.animate_bool(id.with("__h"), resp.hovered, 16.0);
    let press_target = if resp.held { 0.96 } else if resp.hovered { 1.02 } else { 1.0 };
    let scale = ctx
        .anim
        .spring(id.with("__sc"), press_target, SpringConfig::BUTTON);

    let cx = rect.center();
    let visual = Rect::new(
        cx.x - rect.w * 0.5 * scale,
        cx.y - rect.h * 0.5 * scale,
        rect.w * scale,
        rect.h * scale,
    );
    let rounding = ctx.theme.rounding_control;

    match variant {
        ButtonVariant::Primary => {
            let fill = ctx
                .theme
                .accent
                .brighten(if resp.held { -0.06 } else { hover * 0.05 });
            ctx.draw.add_rect(
                visual,
                rounding,
                fill,
                1.0,
                ctx.theme.border_solid,
            );
        }
        ButtonVariant::Glass => {
            if ctx.theme.glass_enabled {
                let mut mat = ctx.theme.control_glass;
                mat.specular += hover * 0.16;
                mat.tint = mat
                    .tint
                    .lerp(Color::rgba(1.0, 1.0, 1.0, 0.18), hover * 0.35);
                mat.border_color = mat
                    .border_color
                    .lerp(Color::rgba(1.0, 1.0, 1.0, 0.32), hover);
                ctx.draw.add_liquid_glass(visual, rounding, &mat, 1.0);
            } else {
                let fill = ctx
                    .theme
                    .control_bg
                    .lerp(ctx.theme.control_bg_hover, hover)
                    .lerp(ctx.theme.control_bg_active, if resp.held { 1.0 } else { 0.0 });
                ctx.draw.add_rect(
                    visual,
                    rounding,
                    fill,
                    1.0,
                    ctx.theme.border_solid,
                );
            }
        }
        ButtonVariant::Secondary => {
            let fill = ctx
                .theme
                .control_bg
                .lerp(ctx.theme.control_bg_hover, hover)
                .lerp(ctx.theme.control_bg_active, if resp.held { 1.0 } else { 0.0 });
            ctx.draw.add_rect(
                visual,
                rounding,
                fill,
                1.0,
                ctx.theme.border_solid,
            );
        }
        ButtonVariant::Ghost => {
            if hover > 0.01 {
                ctx.draw.add_rect_filled(
                    visual,
                    rounding,
                    ctx.theme.control_bg_hover.mul_alpha(hover),
                );
            }
        }
        ButtonVariant::Danger => {
            ctx.draw.add_rect(
                visual,
                rounding,
                ctx.theme.danger.with_alpha(0.18 + hover * 0.14),
                1.0,
                ctx.theme.danger.with_alpha(0.55 + hover * 0.25),
            );
        }
        ButtonVariant::Success => {
            ctx.draw.add_rect(
                visual,
                rounding,
                ctx.theme.success.with_alpha(0.18 + hover * 0.14),
                1.0,
                ctx.theme.success.with_alpha(0.55 + hover * 0.25),
            );
        }
    }

    // Active expanding ripples clipped inside button
    let ripples: Vec<_> = ctx.anim.ripples_for(id).copied().collect();
    if !ripples.is_empty() {
        ctx.draw.push_clip(visual);
        for r in ripples {
            let ease = Easing::EaseOutCubic.sample(r.progress);
            let rad = r.radius_max * ease;
            let a = (1.0 - r.progress).powi(2) * r.color.a;
            ctx.draw
                .add_ripple(r.origin, rad, r.color.with_alpha(a));
        }
        ctx.draw.pop_clip();
    }

    let text_col = if variant == ButtonVariant::Primary {
        ctx.theme.accent_text
    } else {
        ctx.theme.text_primary
    };
    let _ = tw;
    ctx.draw.add_text_centered(
        &mut ctx.font,
        visual,
        size,
        text_col,
        text,
    );
    resp
}

// =============================================================================
// TOGGLE SWITCH, CHECKBOX, RADIO BUTTON
// =============================================================================

/// Apple-style animated Liquid Glass toggle switch with spring bounce & pill stretch!
pub fn toggle_switch(ctx: &mut Context, label: &str, value: &mut bool) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 28.0));
    let resp = ctx.interact(id, rect, true);
    let mut changed = false;
    if resp.clicked {
        *value = !*value;
        changed = true;
    }

    let t = ctx
        .anim
        .spring(id.with("__t"), if *value { 1.0 } else { 0.0 }, SpringConfig::BOUNCY);
    let hover = ctx.anim.animate_bool(id.with("__h"), resp.hovered, 15.0);
    let press = ctx.anim.animate_bool(id.with("__p"), resp.held, 22.0);

    // Label on the left (optically centered on row)
    ctx.draw.add_text_vcenter(
        &mut ctx.font,
        rect.x,
        rect.center().y,
        ctx.theme.font_size,
        ctx.theme.text_primary,
        label,
    );

    // Switch track on the right
    let sw_w = 48.0;
    let sw_h = 26.0;
    let track = Rect::new(rect.right() - sw_w, rect.center().y - sw_h * 0.5, sw_w, sw_h);
    let t_col = t.clamp(0.0, 1.0);
    let bg = ctx
        .theme
        .control_bg
        .lerp(ctx.theme.control_bg_hover, hover * 0.7)
        .lerp(ctx.theme.accent, t_col);

    ctx.draw.add_rect(
        track,
        sw_h * 0.5,
        bg,
        1.0,
        ctx.theme.border_solid,
    );

    // Stretchy pill knob when held
    let pad = 3.0;
    let knob_h = sw_h - pad * 2.0;
    let knob_w = knob_h + press * 5.0;
    let travel = (sw_w - pad * 2.0 - knob_w).max(0.0);
    let knob_x = track.x + pad + travel * t;
    let knob = Rect::new(knob_x, track.y + pad, knob_w, knob_h);
    let knob_col = ctx.theme.text_primary.lerp(ctx.theme.accent_text, t_col);

    ctx.draw
        .add_shadow(knob, knob_h * 0.5, 1.5, 4.0, Color::rgba(0.0, 0.0, 0.0, 0.25));
    ctx.draw.add_rect_filled(knob, knob_h * 0.5, knob_col);

    changed
}

/// Animated checkbox with progressive checkmark draw and spring pop!
pub fn checkbox(ctx: &mut Context, label: &str, value: &mut bool) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 26.0));
    let resp = ctx.interact(id, rect, true);
    let mut changed = false;
    if resp.clicked {
        *value = !*value;
        changed = true;
    }

    let check = ctx
        .anim
        .spring(id.with("__c"), if *value { 1.0 } else { 0.0 }, SpringConfig::BOUNCY);
    let hover = ctx.anim.animate_bool(id.with("__h"), resp.hovered, 15.0);
    let c_clamp = check.clamp(0.0, 1.0);

    let box_sz = 20.0 * (1.0 + hover * 0.06);
    let b_rect = Rect::new(rect.x, rect.center().y - box_sz * 0.5, box_sz, box_sz);
    let bg = ctx
        .theme
        .control_bg
        .lerp(ctx.theme.control_bg_hover, hover)
        .lerp(ctx.theme.accent, c_clamp);
    ctx.draw.add_rect(
        b_rect,
        6.5,
        bg,
        1.1,
        Color::rgba(1.0, 1.0, 1.0, 0.24 + hover * 0.22 + c_clamp * 0.24),
    );

    if c_clamp > 0.02 {
        let icon_rect = b_rect.shrink(box_sz * 0.14);
        if let Some(handle) = ctx.media.load_svg(crate::icons::CHECK, 32) {
            // Smooth left-to-right reveal of a razor-sharp round-capped vector checkmark
            let reveal = Rect::new(
                icon_rect.x - 1.0,
                icon_rect.y - 1.0,
                (icon_rect.w + 2.0) * c_clamp,
                icon_rect.h + 2.0,
            );
            ctx.draw.push_clip(reveal);
            ctx.draw.add_image(
                handle,
                icon_rect,
                0.0,
                ctx.theme.accent_text.mul_alpha(c_clamp.min(1.0)),
                0.0,
                Color::TRANSPARENT,
            );
            ctx.draw.pop_clip();
        } else {
            let p0 = Vec2::new(b_rect.x + box_sz * 0.24, b_rect.y + box_sz * 0.52);
            let p1 = Vec2::new(b_rect.x + box_sz * 0.43, b_rect.y + box_sz * 0.72);
            let p2 = Vec2::new(b_rect.x + box_sz * 0.77, b_rect.y + box_sz * 0.30);
            let s1 = (c_clamp * 2.0).clamp(0.0, 1.0);
            let s2 = ((c_clamp - 0.5) * 2.0).clamp(0.0, 1.0);
            let col = ctx.theme.accent_text;
            let e1 = p0.lerp(p1, s1);
            ctx.draw.add_circle_filled(p0, 1.1, col);
            ctx.draw.add_line(p0, e1, 2.2, col);
            ctx.draw.add_circle_filled(e1, 1.1, col);
            if s2 > 0.01 {
                let e2 = p1.lerp(p2, s2);
                ctx.draw.add_line(p1, e2, 2.2, col);
                ctx.draw.add_circle_filled(e2, 1.1, col);
            }
        }
    }

    ctx.draw.add_text_vcenter(
        &mut ctx.font,
        rect.x + 30.0,
        b_rect.center().y,
        ctx.theme.font_size,
        ctx.theme.text_primary,
        label,
    );
    changed
}

/// Animated radio button with concentric ring glow.
pub fn radio_button(ctx: &mut Context, label: &str, selected: bool) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 26.0));
    let resp = ctx.interact(id, rect, true);

    let sel = ctx
        .anim
        .spring(id.with("__s"), if selected { 1.0 } else { 0.0 }, SpringConfig::BOUNCY);
    let hover = ctx.anim.animate_bool(id.with("__h"), resp.hovered, 15.0);
    let sc = sel.clamp(0.0, 1.0);

    let center = Vec2::new(rect.x + 10.0, rect.center().y);
    let outer_col = Color::rgba(1.0, 1.0, 1.0, 0.30 + hover * 0.25).lerp(ctx.theme.accent, sc);
    ctx.draw.add_ring(center, 9.0, 1.8, 0.0, TAU, outer_col);
    if sel > 0.02 {
        ctx.draw
            .add_circle_filled(center, 5.2 * sel.clamp(0.0, 1.25), ctx.theme.accent);
    }

    ctx.draw.add_text_vcenter(
        &mut ctx.font,
        rect.x + 28.0,
        center.y,
        ctx.theme.font_size,
        ctx.theme.text_primary,
        label,
    );
    resp.clicked
}

// =============================================================================
// SLIDERS & DRAG VALUES
// =============================================================================

/// Smooth floating-point slider with glowing track, lifted liquid knob, and value readout.
pub fn slider_f32(
    ctx: &mut Context,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    suffix: &str,
) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 44.0));
    let track_h = 6.0;
    // Inset track horizontally so the full circular thumb NEVER clips at 0% or 100%!
    let knob_pad = 11.0;
    let track_rect = Rect::new(
        rect.x + knob_pad,
        rect.y + 26.0,
        (rect.w - knob_pad * 2.0).max(24.0),
        track_h,
    );
    let hit_rect = Rect::new(rect.x, rect.y + 16.0, rect.w, 26.0);
    let resp = ctx.interact(id, hit_rect, true);

    let mut changed = false;
    let span = (max - min).max(1e-6);
    if ctx.active_id == id && ctx.input.is_down(MouseButton::Left) {
        let t = ((ctx.input.mouse_pos.x - track_rect.x) / track_rect.w.max(1.0)).clamp(0.0, 1.0);
        let next = min + t * span;
        if (next - *value).abs() > 1e-5 {
            *value = next;
            changed = true;
        }
    }

    let frac = ((*value - min) / span).clamp(0.0, 1.0);
    let anim_frac = ctx
        .anim
        .spring(id.with("__f"), frac, SpringConfig::SNAPPY);
    let hover = ctx.anim.animate_bool(id.with("__h"), resp.hovered || resp.held, 16.0);
    let knob_r = ctx
        .anim
        .spring(id.with("__kr"), if resp.held { 10.5 } else if resp.hovered { 9.5 } else { 8.0 }, SpringConfig::BUTTON);

    // Label + right-aligned formatted value
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x, rect.y + 2.0),
        ctx.theme.font_size,
        ctx.theme.text_secondary,
        label,
    );
    let val_str = format!("{:.2}{suffix}", *value);
    let (vw, _) = ctx.font.measure_text(&val_str, ctx.theme.caption_size);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.right() - vw, rect.y + 3.5),
        ctx.theme.caption_size,
        ctx.theme.accent.lerp(ctx.theme.text_primary, 1.0 - hover * 0.6),
        &val_str,
    );

    // Track background
    ctx.draw.add_rect(
        track_rect,
        track_h * 0.5,
        ctx.theme.control_bg,
        0.75,
        Color::rgba(1.0, 1.0, 1.0, 0.14),
    );

    // Active solid track fill (no gradient)
    let fill_w = (track_rect.w * anim_frac.clamp(0.0, 1.0)).max(0.0);
    if fill_w > 2.0 {
        let fill_rect = Rect::new(track_rect.x, track_rect.y, fill_w, track_h);
        ctx.draw
            .add_rect_filled(fill_rect, track_h * 0.5, ctx.theme.accent);
    }

    // Crisp matte thumb
    let knob_c = Vec2::new(
        track_rect.x + track_rect.w * anim_frac.clamp(0.0, 1.0),
        track_rect.center().y,
    );
    ctx.draw.add_circle_filled(
        Vec2::new(knob_c.x, knob_c.y + 1.5),
        knob_r + 0.5,
        Color::rgba(0.0, 0.0, 0.0, 0.28),
    );
    ctx.draw.add_circle_filled(knob_c, knob_r, ctx.theme.accent);
    ctx.draw.add_ring(
        knob_c,
        knob_r,
        1.0,
        0.0,
        TAU,
        ctx.theme.border_solid,
    );

    changed
}

/// Integer slider wrapper.
pub fn slider_i32(ctx: &mut Context, label: &str, value: &mut i32, min: i32, max: i32) -> bool {
    let mut f = *value as f32;
    let changed = slider_f32(ctx, label, &mut f, min as f32, max as f32, "");
    let next = f.round() as i32;
    if next != *value {
        *value = next;
        true
    } else {
        changed
    }
}

/// Dual-thumb range slider.
pub fn range_slider(
    ctx: &mut Context,
    label: &str,
    lo: &mut f32,
    hi: &mut f32,
    min: f32,
    max: f32,
) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 44.0));
    let knob_pad = 9.0;
    let track = Rect::new(
        rect.x + knob_pad,
        rect.y + 26.0,
        (rect.w - knob_pad * 2.0).max(24.0),
        6.0,
    );
    let span = (max - min).max(1e-6);

    let lo_id = id.with("__lo");
    let hi_id = id.with("__hi");
    let lo_x = track.x + ((*lo - min) / span).clamp(0.0, 1.0) * track.w;
    let hi_x = track.x + ((*hi - min) / span).clamp(0.0, 1.0) * track.w;
    let _ = ctx.interact(lo_id, Rect::new(lo_x - 12.0, track.y - 10.0, 24.0, 26.0), true);
    let _ = ctx.interact(hi_id, Rect::new(hi_x - 12.0, track.y - 10.0, 24.0, 26.0), true);

    let mut changed = false;
    if ctx.active_id == lo_id && ctx.input.is_down(MouseButton::Left) {
        let t = ((ctx.input.mouse_pos.x - track.x) / track.w.max(1.0)).clamp(0.0, 1.0);
        *lo = (min + t * span).min(*hi - span * 0.04);
        changed = true;
    } else if ctx.active_id == hi_id && ctx.input.is_down(MouseButton::Left) {
        let t = ((ctx.input.mouse_pos.x - track.x) / track.w.max(1.0)).clamp(0.0, 1.0);
        *hi = (min + t * span).max(*lo + span * 0.04);
        changed = true;
    }

    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x, rect.y + 2.0),
        ctx.theme.font_size,
        ctx.theme.text_secondary,
        label,
    );
    let s = format!("{:.0} – {:.0}", *lo, *hi);
    let (sw, _) = ctx.font.measure_text(&s, ctx.theme.caption_size);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.right() - sw, rect.y + 3.5),
        ctx.theme.caption_size,
        ctx.theme.text_primary,
        &s,
    );

    ctx.draw
        .add_rect_filled(track, 3.0, ctx.theme.control_bg);
    let af = ((*lo - min) / span).clamp(0.0, 1.0);
    let bf = ((*hi - min) / span).clamp(0.0, 1.0);
    let seg = Rect::new(track.x + af * track.w, track.y, (bf - af) * track.w, 6.0);
    ctx.draw
        .add_rect_filled(seg, 3.0, ctx.theme.accent);
    ctx.draw
        .add_circle_filled(Vec2::new(seg.x, track.center().y), 7.0, ctx.theme.accent);
    ctx.draw
        .add_circle_filled(Vec2::new(seg.right(), track.center().y), 7.0, ctx.theme.accent);
    changed
}

/// ImGui-style horizontal drag scrubber.
pub fn drag_value(ctx: &mut Context, label: &str, value: &mut f32, speed: f32) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 32.0));
    let val_rect = Rect::new(rect.right() - 108.0, rect.y, 108.0, rect.h);
    let resp = ctx.interact(id, val_rect, true);
    let mut changed = false;
    if ctx.active_id == id && ctx.input.is_down(MouseButton::Left) {
        if ctx.input.mouse_delta.x.abs() > 0.01 {
            *value += ctx.input.mouse_delta.x * speed;
            changed = true;
        }
    }
    let h = ctx.anim.animate_bool(id.with("__h"), resp.hovered || resp.held, 16.0);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x, rect.center().y - ctx.theme.font_size * 0.6),
        ctx.theme.font_size,
        ctx.theme.text_secondary,
        label,
    );
    ctx.draw.add_rect(
        val_rect,
        9.0,
        ctx.theme.control_bg.lerp(ctx.theme.control_bg_hover, h),
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.16 + h * 0.28),
    );
    let txt = format!("{:.2}", *value);
    let (tw, _) = ctx.font.measure_text(&txt, ctx.theme.font_size);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(val_rect.center().x - tw * 0.5, val_rect.y + 7.0),
        ctx.theme.font_size,
        ctx.theme.text_primary,
        &txt,
    );
    changed
}

// =============================================================================
// PROGRESS BAR, SPINNER, RING GAUGE
// =============================================================================

/// Smooth animated progress bar with travelling light shimmer.
pub fn progress_bar(ctx: &mut Context, label: &str, fraction: f32) {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 34.0));
    let smooth = ctx
        .anim
        .spring(id.with("__p"), fraction.clamp(0.0, 1.0), SpringConfig::FLUID)
        .clamp(0.0, 1.0);

    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x, rect.y),
        ctx.theme.caption_size,
        ctx.theme.text_secondary,
        label,
    );
    let pct = format!("{}%", (smooth * 100.0).round() as i32);
    let (pw, _) = ctx.font.measure_text(&pct, ctx.theme.caption_size);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.right() - pw, rect.y),
        ctx.theme.caption_size,
        ctx.theme.text_primary,
        &pct,
    );

    let bar = Rect::new(rect.x, rect.y + 18.0, rect.w, 8.0);
    ctx.draw
        .add_rect_filled(bar, 4.0, ctx.theme.control_bg);
    if smooth > 0.005 {
        let fill = Rect::new(bar.x, bar.y, bar.w * smooth, bar.h);
        ctx.draw
            .add_rect_filled(fill, 4.0, ctx.theme.accent);
    }
}

/// Sleek animated dual-arc loading spinner.
pub fn spinner(ctx: &mut Context, radius: f32) {
    let rect = ctx.allocate(Vec2::new(radius * 2.4, radius * 2.4));
    let c = rect.center();
    let t = ctx.anim.time as f32;
    ctx.draw
        .add_ring(c, radius, 2.5, 0.0, TAU, ctx.theme.control_bg_hover);
    ctx.draw.add_ring(
        c,
        radius,
        2.6,
        t * 4.2,
        PI * 0.9,
        ctx.theme.accent,
    );
}

/// Animated circular ring gauge with center value readout.
pub fn ring_gauge(ctx: &mut Context, label: &str, value: f32, radius: f32) {
    let id = ctx.make_id(label);
    let smooth = ctx
        .anim
        .spring(id.with("__g"), value.clamp(0.0, 1.0), SpringConfig::FLUID)
        .clamp(0.0, 1.0);
    let rect = ctx.allocate(Vec2::new(radius * 2.5, radius * 2.5 + 18.0));
    let c = Vec2::new(rect.center().x, rect.y + radius + 4.0);
    ctx.draw
        .add_ring(c, radius, 5.5, 0.0, TAU, ctx.theme.control_bg_hover);
    ctx.draw.add_ring(
        c,
        radius,
        5.5,
        -PI * 0.5,
        smooth * TAU,
        ctx.theme.accent,
    );
    let txt = format!("{}%", (smooth * 100.0).round() as i32);
    let (tw, _) = ctx.font.measure_text(&txt, 14.0);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(c.x - tw * 0.5, c.y - 9.0),
        14.0,
        ctx.theme.text_primary,
        &txt,
    );
    let (lw, _) = ctx.font.measure_text(label, ctx.theme.caption_size);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(c.x - lw * 0.5, rect.bottom() - 16.0),
        ctx.theme.caption_size,
        ctx.theme.text_secondary,
        label,
    );
}

// =============================================================================
// TEXT INPUT
// =============================================================================

/// Single-line interactive text input with focus glow ring & blinking caret.
pub fn text_input(ctx: &mut Context, label: &str, text: &mut String, placeholder: &str) -> bool {
    text_input_inner(ctx, label, text, placeholder, false)
}

pub fn password_input(
    ctx: &mut Context,
    label: &str,
    text: &mut String,
    placeholder: &str,
) -> bool {
    text_input_inner(ctx, label, text, placeholder, true)
}

fn text_input_inner(
    ctx: &mut Context,
    label: &str,
    text: &mut String,
    placeholder: &str,
    masked: bool,
) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 56.0));
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x, rect.y),
        ctx.theme.caption_size,
        ctx.theme.text_secondary,
        label,
    );
    let field = Rect::new(rect.x, rect.y + 18.0, rect.w, 36.0);
    let resp = ctx.interact(id, field, true);
    let mut changed = false;

    if resp.focused {
        if !ctx.input.text_input.is_empty() {
            for ch in ctx.input.text_input.chars() {
                if !ch.is_control() {
                    text.push(ch);
                    changed = true;
                }
            }
        }
        if ctx.input.key_pressed(Key::Backspace) && !text.is_empty() {
            text.pop();
            changed = true;
        }
        if ctx.input.key_pressed(Key::Space) {
            text.push(' ');
            changed = true;
        }
    }

    let focus = ctx.anim.animate_bool(id.with("__foc"), resp.focused, 16.0);
    let hover = ctx.anim.animate_bool(id.with("__hov"), resp.hovered, 15.0);

    let border = ctx.theme.border_solid.lerp(ctx.theme.accent, focus * 0.85).lerp(
        ctx.theme.text_muted,
        hover * 0.25 * (1.0 - focus),
    );
    ctx.draw.add_rect(
        field,
        ctx.theme.rounding_control,
        ctx.theme.control_bg,
        1.1,
        border,
    );

    ctx.draw.push_clip(field.shrink(3.0));
    let shown: String = if masked {
        "•".repeat(text.chars().count())
    } else {
        text.clone()
    };
    let (draw_str, draw_col) = if shown.is_empty() {
        (placeholder, ctx.theme.text_muted)
    } else {
        (shown.as_str(), ctx.theme.text_primary)
    };
    let tw = ctx.draw.add_text_vcenter(
        &mut ctx.font,
        field.x + 12.0,
        field.center().y,
        ctx.theme.font_size,
        draw_col,
        draw_str,
    );
    if resp.focused {
        let blink = ctx.anim.pulse(1.6, 0.0);
        if blink > 0.35 {
            let cx = field.x + 12.0 + if shown.is_empty() { 0.0 } else { tw + 1.5 };
            ctx.draw.add_line(
                Vec2::new(cx, field.y + 8.0),
                Vec2::new(cx, field.bottom() - 8.0),
                1.8,
                ctx.theme.accent,
            );
        }
    }
    ctx.draw.pop_clip();
    changed
}

// =============================================================================
// TAB BAR / SEGMENTED CONTROL (Sliding Liquid Glass Pill!)
// =============================================================================

/// Sliding Liquid Glass segmented tab bar with bouncy indicator pill.
pub fn segmented_control(ctx: &mut Context, id_label: &str, items: &[&str], selected: &mut usize) -> bool {
    if items.is_empty() {
        return false;
    }
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, 38.0));
    let mut changed = false;

    ctx.draw.add_rect(
        rect,
        ctx.theme.rounding_control + 2.0,
        ctx.theme.control_bg,
        1.0,
        ctx.theme.border_solid,
    );

    let pad = 3.0;
    let seg_w = (rect.w - pad * 2.0) / items.len() as f32;
    let sel_clamped = (*selected).min(items.len() - 1);

    // Sliding bouncy indicator pill
    let anim_idx = ctx
        .anim
        .spring(id.with("__idx"), sel_clamped as f32, SpringConfig::BOUNCY);
    let pill = Rect::new(
        rect.x + pad + anim_idx * seg_w,
        rect.y + pad,
        seg_w,
        rect.h - pad * 2.0,
    );
    ctx.draw.add_surface(
        pill,
        ctx.theme.rounding_control,
        ctx.theme.glass_enabled,
        &ctx.theme.control_glass,
        ctx.theme.control_bg_active,
        ctx.theme.border_solid,
        1.0,
    );

    for (i, label) in items.iter().enumerate() {
        let seg_rect = Rect::new(rect.x + pad + i as f32 * seg_w, rect.y + pad, seg_w, rect.h - pad * 2.0);
        let resp = ctx.interact(id.with_index(i), seg_rect, true);
        if resp.clicked && *selected != i {
            *selected = i;
            changed = true;
        }
        let active = if i == sel_clamped { 1.0 } else { 0.0 };
        let t = ctx.anim.animate_float(id.with("__sel").with_index(i), active, 14.0);
        let col = ctx.theme.text_muted.lerp(ctx.theme.text_primary, t);
        ctx.draw.add_text_centered(
            &mut ctx.font,
            seg_rect,
            ctx.theme.font_size,
            col,
            label,
        );
    }
    changed
}

// =============================================================================
// COMBO BOX / DROPDOWN (Overlay Liquid Glass Popup!)
// =============================================================================

pub fn combo_box(ctx: &mut Context, label: &str, items: &[&str], selected: &mut usize) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 56.0));
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x, rect.y),
        ctx.theme.caption_size,
        ctx.theme.text_secondary,
        label,
    );
    let btn = Rect::new(rect.x, rect.y + 18.0, rect.w, 36.0);
    let resp = ctx.interact(id, btn, false);
    let is_open = ctx.open_popup == Some(id);
    if resp.clicked {
        ctx.open_popup = if is_open { None } else { Some(id) };
    }

    let open_anim = ctx
        .anim
        .spring(id.with("__open"), if ctx.open_popup == Some(id) { 1.0 } else { 0.0 }, SpringConfig::BOUNCY);
    let hover = ctx.anim.animate_bool(id.with("__h"), resp.hovered, 15.0);

    ctx.draw.add_rect(
        btn,
        ctx.theme.rounding_control,
        ctx.theme.control_bg.lerp(ctx.theme.control_bg_hover, hover),
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.16 + hover * 0.2),
    );
    let cur_label = items.get(*selected).copied().unwrap_or("Select...");
    ctx.draw.add_text_vcenter(
        &mut ctx.font,
        btn.x + 12.0,
        btn.center().y,
        ctx.theme.font_size,
        ctx.theme.text_primary,
        cur_label,
    );

    // Chevron
    let cc = Vec2::new(btn.right() - 18.0, btn.center().y);
    let ang = open_anim.clamp(0.0, 1.0) * PI;
    let rot = |dx: f32, dy: f32| {
        Vec2::new(cc.x + dx * ang.cos() - dy * ang.sin(), cc.y + dx * ang.sin() + dy * ang.cos())
    };
    ctx.draw
        .add_line(rot(-4.0, -2.0), rot(0.0, 2.0), 1.8, ctx.theme.text_secondary);
    ctx.draw
        .add_line(rot(0.0, 2.0), rot(4.0, -2.0), 1.8, ctx.theme.text_secondary);

    let mut changed = false;
    if open_anim > 0.04 {
        let prev_layer = ctx.draw.current_layer();
        ctx.draw.set_layer(1);
        let item_h = 32.0;
        let full_pop_h = items.len() as f32 * item_h + 10.0;
        let open_above = btn.bottom() + 6.0 + full_pop_h > ctx.viewport.bottom() - 8.0
            && btn.y - 6.0 - full_pop_h >= 8.0;
        let cur_h = full_pop_h * open_anim.clamp(0.0, 1.05);
        let pop_y = if open_above {
            btn.y - 6.0 - cur_h + (1.0 - open_anim.clamp(0.0, 1.0)) * 8.0
        } else {
            btn.bottom() + 6.0 - (1.0 - open_anim.clamp(0.0, 1.0)) * 8.0
        };
        let pop_rect = Rect::new(btn.x, pop_y, btn.w, cur_h);
        // Escape the enclosing window's scroll clip so the dropdown renders cleanly on top!
        ctx.draw.push_clip_unclipped(ctx.viewport);
        ctx.draw.add_surface(
            pop_rect,
            ctx.theme.rounding_control + 2.0,
            ctx.theme.glass_enabled,
            &ctx.theme.popup_glass,
            ctx.theme.popup_solid,
            ctx.theme.border_solid,
            open_anim.clamp(0.0, 1.0),
        );
        ctx.draw.push_clip_unclipped(pop_rect);

        for (i, item) in items.iter().enumerate() {
            let ir = Rect::new(pop_rect.x + 5.0, pop_rect.y + 5.0 + i as f32 * item_h, pop_rect.w - 10.0, item_h);
            let i_resp = ctx.interact(id.with_index(i), ir, false);
            let ih = ctx.anim.animate_bool(id.with("__ih").with_index(i), i_resp.hovered, 18.0);
            if *selected == i {
                ctx.draw
                    .add_rect_filled(ir, 8.0, ctx.theme.accent.with_alpha(0.28));
            } else if ih > 0.01 {
                ctx.draw
                    .add_rect_filled(ir, 8.0, Color::rgba(1.0, 1.0, 1.0, 0.12 * ih));
            }
            ctx.draw.add_text_vcenter(
                &mut ctx.font,
                ir.x + 10.0,
                ir.center().y,
                ctx.theme.font_size,
                ctx.theme.text_primary,
                item,
            );
            if i_resp.clicked {
                *selected = i;
                ctx.open_popup = None;
                changed = true;
            }
        }
        ctx.draw.pop_clip();
        ctx.draw.pop_clip();
        ctx.draw.set_layer(prev_layer);

        if ctx.input.is_pressed(MouseButton::Left)
            && !btn.contains(ctx.input.mouse_pos)
            && !pop_rect.contains(ctx.input.mouse_pos)
        {
            ctx.open_popup = None;
        }
    }
    changed
}

// =============================================================================
// COLOR PICKER (HSV SV Square + Hue Rainbow Bar + Live Swatch)
// =============================================================================

pub fn color_picker(ctx: &mut Context, label: &str, color: &mut Color) -> bool {
    let id = ctx.make_id(label);
    let (mut h, mut s, mut v, a) = color.to_hsva();
    let mut changed = false;

    let rect = ctx.allocate(Vec2::new(0.0, 146.0));
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x, rect.y),
        ctx.theme.caption_size,
        ctx.theme.text_secondary,
        label,
    );
    let hex = color.to_hex_string();
    let (hw, _) = ctx.font.measure_text(&hex, ctx.theme.caption_size);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.right() - hw - 32.0, rect.y),
        ctx.theme.caption_size,
        ctx.theme.text_primary,
        &hex,
    );
    ctx.draw.add_rect(
        Rect::new(rect.right() - 24.0, rect.y - 1.0, 24.0, 15.0),
        5.0,
        *color,
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.4),
    );

    let sv = Rect::new(rect.x, rect.y + 20.0, rect.w, 96.0);
    let sv_resp = ctx.interact(id.with("__sv"), sv, true);
    if sv_resp.held {
        s = ((ctx.input.mouse_pos.x - sv.x) / sv.w.max(1.0)).clamp(0.0, 1.0);
        v = 1.0 - ((ctx.input.mouse_pos.y - sv.y) / sv.h.max(1.0)).clamp(0.0, 1.0);
        changed = true;
    }
    ctx.draw.add_sv_square(sv, 10.0, h);
    let cursor = Vec2::new(sv.x + s * sv.w, sv.y + (1.0 - v) * sv.h);
    ctx.draw.add_ring(cursor, 6.5, 2.0, 0.0, TAU, Color::WHITE);
    ctx.draw.add_ring(cursor, 8.0, 1.0, 0.0, TAU, Color::rgba(0.0, 0.0, 0.0, 0.5));

    let hue_bar = Rect::new(rect.x, sv.bottom() + 10.0, rect.w, 16.0);
    let hue_resp = ctx.interact(id.with("__hue"), hue_bar, true);
    if hue_resp.held {
        h = ((ctx.input.mouse_pos.x - hue_bar.x) / hue_bar.w.max(1.0)).clamp(0.0, 1.0);
        changed = true;
    }
    ctx.draw.add_hue_bar(hue_bar, 8.0);
    let hx = hue_bar.x + h * hue_bar.w;
    ctx.draw
        .add_circle_filled(Vec2::new(hx, hue_bar.center().y), 8.5, Color::WHITE);
    ctx.draw.add_circle_filled(
        Vec2::new(hx, hue_bar.center().y),
        5.5,
        Color::from_hsva(h, 1.0, 1.0, 1.0),
    );

    if changed {
        *color = Color::from_hsva(h, s, v, a);
    }
    changed
}

// =============================================================================
// CHARTS & DATA VISUALIZATION
// =============================================================================

/// Smooth glowing sparkline area chart.
pub fn sparkline(ctx: &mut Context, label: &str, values: &[f32], height: f32, color: Color) {
    let rect = ctx.allocate(Vec2::new(0.0, height));
    ctx.draw.add_rect(
        rect,
        12.0,
        Color::rgba(0.0, 0.0, 0.0, 0.18),
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.10),
    );
    if values.len() < 2 {
        return;
    }
    let min_v = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max_v = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max_v - min_v).max(1e-4);

    let pad = 10.0;
    let inner = rect.shrink(pad);
    let pts: Vec<Vec2> = values
        .iter()
        .enumerate()
        .map(|(i, &val)| {
            let t = i as f32 / (values.len() - 1) as f32;
            let norm = (val - min_v) / span;
            Vec2::new(inner.x + t * inner.w, inner.bottom() - norm * (inner.h - 14.0))
        })
        .collect();

    ctx.draw.add_area_chart(
        &pts,
        inner.bottom(),
        color.with_alpha(0.32),
        color.with_alpha(0.01),
    );
    ctx.draw.add_polyline(&pts, 2.2, color);

    // Pulsing live dot on last point
    if let Some(&last) = pts.last() {
        let p = ctx.anim.pulse(1.4, 0.0);
        ctx.draw
            .add_circle_filled(last, 4.0 + p * 5.0, color.with_alpha(0.28 * (1.0 - p)));
        ctx.draw.add_circle_filled(last, 3.6, Color::WHITE);
    }

    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x + 10.0, rect.y + 6.0),
        ctx.theme.caption_size,
        ctx.theme.text_secondary,
        label,
    );
}

/// Animated vertical bar chart.
pub fn bar_chart(ctx: &mut Context, label: &str, values: &[f32], height: f32) {
    let rect = ctx.allocate(Vec2::new(0.0, height));
    ctx.draw.add_rect(
        rect,
        12.0,
        Color::rgba(0.0, 0.0, 0.0, 0.18),
        1.0,
        Color::rgba(1.0, 1.0, 1.0, 0.10),
    );
    if values.is_empty() {
        return;
    }
    let max_v = values.iter().copied().fold(0.001_f32, f32::max);
    let inner = rect.shrink(12.0);
    let chart_top = inner.y + 16.0;
    let chart_h = (inner.bottom() - chart_top).max(10.0);
    let gap = 6.0;
    let bw = ((inner.w - gap * (values.len() - 1) as f32) / values.len() as f32).max(4.0);

    for (i, &val) in values.iter().enumerate() {
        let frac = (val / max_v).clamp(0.0, 1.0);
        let bh = chart_h * frac;
        let br = Rect::new(inner.x + i as f32 * (bw + gap), inner.bottom() - bh, bw, bh);
        ctx.draw
            .add_rect_filled(br, 3.0, ctx.theme.accent.with_alpha(0.82));
    }

    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x + 10.0, rect.y + 6.0),
        ctx.theme.caption_size,
        ctx.theme.text_secondary,
        label,
    );
}

// =============================================================================
// MODAL DIALOG (Overlay Layer 1 with Live Background Refraction!)
// =============================================================================

pub fn modal(
    ctx: &mut Context,
    title: &str,
    open: &mut bool,
    size: Vec2,
    body: impl FnOnce(&mut Context),
) {
    let id = ctx.make_id(title);
    // Persist modal blocker for the next frame so background windows cannot receive clicks/scrolls!
    if *open {
        ctx.modal_blocking = true;
        ctx.open_popup = Some(id);
    } else if ctx.open_popup == Some(id) {
        ctx.modal_blocking = false;
        ctx.open_popup = None;
    }

    let anim = ctx
        .anim
        .spring(id.with("__modal"), if *open { 1.0 } else { 0.0 }, SpringConfig::BOUNCY);
    if anim < 0.02 && !*open {
        return;
    }
    let alpha = anim.clamp(0.0, 1.0);
    let scale = 0.88 + 0.12 * anim;

    let prev_layer = ctx.draw.current_layer();
    ctx.draw.set_layer(1);

    // Dim backdrop (consumes outside clicks & Escape closes modal)
    ctx.draw
        .add_rect_filled(ctx.viewport, 0.0, Color::rgba(0.0, 0.02, 0.06, 0.52 * alpha));

    let w = size.x * scale;
    let h = size.y * scale;
    let rect = Rect::new(ctx.viewport.center().x - w * 0.5, ctx.viewport.center().y - h * 0.5, w, h);

    // Escape or backdrop click closes the dialog cleanly
    if *open {
        if ctx.input.key_pressed(Key::Escape)
            || (ctx.input.is_pressed(MouseButton::Left) && !rect.contains(ctx.input.mouse_pos))
        {
            *open = false;
            ctx.modal_blocking = false;
            ctx.open_popup = None;
        }
    }

    ctx.draw.add_surface(
        rect,
        ctx.theme.rounding_window + 2.0,
        ctx.theme.glass_enabled,
        &ctx.theme.popup_glass,
        ctx.theme.popup_solid,
        ctx.theme.border_solid,
        alpha,
    );
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x + 22.0, rect.y + 18.0),
        ctx.theme.heading_size,
        ctx.theme.text_primary.mul_alpha(alpha),
        title,
    );

    // Allow interaction strictly INSIDE the modal while keeping background blocked!
    let prev_inside = ctx.inside_modal;
    let prev_popup = ctx.open_popup.take();
    ctx.inside_modal = true;

    let close_rect = Rect::new(rect.right() - 40.0, rect.y + 14.0, 28.0, 28.0);
    let c_resp = ctx.interact(id.with("__close"), close_rect, false);
    if c_resp.clicked {
        *open = false;
    }
    let cc = close_rect.center();
    ctx.draw
        .add_circle_filled(cc, 12.0, Color::rgba(1.0, 1.0, 1.0, if c_resp.hovered { 0.22 } else { 0.10 } * alpha));
    ctx.draw
        .add_line(Vec2::new(cc.x - 4.0, cc.y - 4.0), Vec2::new(cc.x + 4.0, cc.y + 4.0), 1.8, ctx.theme.text_primary.mul_alpha(alpha));
    ctx.draw
        .add_line(Vec2::new(cc.x + 4.0, cc.y - 4.0), Vec2::new(cc.x - 4.0, cc.y + 4.0), 1.8, ctx.theme.text_primary.mul_alpha(alpha));

    let inner = Rect::new(rect.x + 22.0, rect.y + 56.0, (rect.w - 44.0).max(20.0), (rect.h - 74.0).max(20.0));
    ctx.draw.push_clip_unclipped(inner);
    ctx.push_id(title);
    ctx.layout_stack.push(LayoutFrame::new(
        inner,
        LayoutDir::Vertical,
        ctx.theme.item_spacing,
        0.0,
    ));
    body(ctx);
    let _ = ctx.layout_stack.pop();
    ctx.pop_id();
    ctx.draw.pop_clip();

    ctx.inside_modal = prev_inside;
    if *open {
        ctx.open_popup = prev_popup.or(Some(id));
        ctx.modal_blocking = true;
    } else {
        ctx.open_popup = None;
        ctx.modal_blocking = false;
    }
    ctx.draw.set_layer(prev_layer);
}

// =============================================================================
// SVG ICONS, RASTER IMAGES (PNG / JPEG / WebP / BMP), AND VIDEO PLAYER
// =============================================================================

/// Draws a crisp vector SVG icon rasterized via `resvg` and cached in `ctx.media`.
pub fn svg_icon(ctx: &mut Context, svg_src: &str, size: f32, tint: Color) {
    let rect = ctx.allocate(Vec2::new(size, size));
    let px = size.round().clamp(8.0, 256.0) as u32;
    if let Some(handle) = ctx.media.load_svg(svg_src, px) {
        ctx.draw
            .add_image(handle, rect, 0.0, tint, 0.0, Color::TRANSPARENT);
    }
}

/// Interactive button displaying a crisp vector SVG icon with hover/press animation.
pub fn icon_button(
    ctx: &mut Context,
    id_label: &str,
    svg_src: &str,
    btn_size: f32,
    icon_size: f32,
    tooltip: &str,
) -> bool {
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(btn_size, btn_size));
    let resp = ctx.interact(id, rect, true);
    if resp.hovered && !tooltip.is_empty() {
        ctx.set_tooltip(tooltip);
    }

    let hover = ctx.anim.animate_bool(id.with("__hov"), resp.hovered, 16.0);
    let scale = ctx.anim.spring(
        id.with("__sc"),
        if resp.held { 0.92 } else { 1.0 },
        SpringConfig::BUTTON,
    );
    let c = rect.center();
    let visual = Rect::new(
        c.x - rect.w * 0.5 * scale,
        c.y - rect.h * 0.5 * scale,
        rect.w * scale,
        rect.h * scale,
    );

    ctx.draw.add_rect(
        visual,
        ctx.theme.rounding_control,
        ctx.theme.control_bg.lerp(ctx.theme.control_bg_hover, hover),
        1.0,
        ctx.theme.border_solid,
    );

    let px = icon_size.round().clamp(8.0, 256.0) as u32;
    if let Some(handle) = ctx.media.load_svg(svg_src, px) {
        let ir = Rect::new(
            c.x - icon_size * 0.5,
            c.y - icon_size * 0.5,
            icon_size,
            icon_size,
        );
        let tint = ctx.theme.text_secondary.lerp(ctx.theme.text_primary, hover);
        ctx.draw
            .add_image(handle, ir, 0.0, tint, 0.0, Color::TRANSPARENT);
    }
    resp.clicked
}

/// Renders an already-loaded [`crate::media::MediaHandle`] (PNG/JPEG/WebP/BMP/GIF)
/// with anti-aliased rounded corners and a subtle hairline border.
pub fn image_view(
    ctx: &mut Context,
    handle: crate::media::MediaHandle,
    size: Vec2,
    rounding: f32,
) {
    let rect = ctx.allocate(size);
    ctx.draw.add_image(
        handle,
        rect,
        rounding,
        Color::WHITE,
        1.0,
        ctx.theme.border_solid,
    );
}

/// Loads a PNG/JPEG/WebP/BMP/GIF image from disk (cached in `ctx.media`) and draws it.
pub fn image_file(
    ctx: &mut Context,
    path: impl AsRef<std::path::Path>,
    size: Vec2,
    rounding: f32,
) {
    let max_dim = size.x.max(size.y).round().clamp(64.0, 1024.0) as u32;
    if let Some(handle) = ctx.media.load_image_file(path, max_dim) {
        image_view(ctx, handle, size, rounding);
    } else {
        let rect = ctx.allocate(size);
        ctx.draw
            .add_rect(rect, rounding, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(rect.x + 12.0, rect.center().y - 8.0),
            ctx.theme.caption_size,
            ctx.theme.text_muted,
            "Image not found",
        );
    }
}

/// Full interactive **Video Player** widget with live frame surface, Play/Pause,
/// Skip Back/Forward, Loop toggle, Mute toggle, Speed selector (`0.5× / 1× / 1.5× / 2×`),
/// interactive Timeline Scrubber, and crisp built-in SVG transport icons!
pub fn video_player(
    ctx: &mut Context,
    player: &mut crate::media::VideoPlayer,
    display_height: f32,
) {
    let id = player.id;
    let avail_w = ctx.layout().available_width();
    let total_h = display_height + 68.0;
    let outer = ctx.allocate(Vec2::new(avail_w, total_h));
    let rounding = ctx.theme.rounding_card;

    ctx.draw.add_surface(
        outer,
        rounding,
        ctx.theme.glass_enabled,
        &ctx.theme.panel_glass,
        ctx.theme.panel_solid,
        ctx.theme.border_solid,
        1.0,
    );

    // 1) Active video frame area
    let frame_rect = Rect::new(outer.x + 6.0, outer.y + 6.0, outer.w - 12.0, display_height - 6.0);
    let dt = ctx.anim.dt;
    if let Some(handle) = player.tick_and_upload(dt, &mut ctx.media) {
        ctx.draw.add_image(
            handle,
            frame_rect,
            (rounding - 3.0).max(4.0),
            Color::WHITE,
            1.0,
            ctx.theme.border_solid,
        );
    } else {
        ctx.draw.add_rect(
            frame_rect,
            (rounding - 3.0).max(4.0),
            Color::hex(0x0D0E10),
            1.0,
            ctx.theme.border_solid,
        );
    }

    // Clicking the video surface toggles Play/Pause
    let surf_resp = ctx.interact(id.with("__surf"), frame_rect, true);
    if surf_resp.clicked {
        player.playing = !player.playing;
    }

    // Show subtle centered Play glyph when paused
    if !player.playing {
        let c = frame_rect.center();
        ctx.draw
            .add_circle_filled(c, 22.0, Color::rgba(0.08, 0.08, 0.09, 0.78));
        ctx.draw
            .add_ring(c, 22.0, 1.0, 0.0, TAU, Color::rgba(1.0, 1.0, 1.0, 0.28));
        if let Some(play_h) = ctx.media.load_svg(crate::icons::PLAY, 20) {
            ctx.draw.add_image(
                play_h,
                Rect::new(c.x - 8.0, c.y - 10.0, 20.0, 20.0),
                0.0,
                Color::WHITE,
                0.0,
                Color::TRANSPARENT,
            );
        }
    }

    // 2) Timeline Scrubber
    let scrub_y = frame_rect.bottom() + 12.0;
    let scrub_rect = Rect::new(outer.x + 12.0, scrub_y, outer.w - 24.0, 5.0);
    let scrub_hit = Rect::new(scrub_rect.x - 4.0, scrub_rect.y - 9.0, scrub_rect.w + 8.0, 22.0);
    let scrub_id = id.with("__scrub");
    let scrub_resp = ctx.interact(scrub_id, scrub_hit, true);
    if ctx.active_id == scrub_id && ctx.input.is_down(MouseButton::Left) && player.duration_secs > 0.0
    {
        let frac = ((ctx.input.mouse_pos.x - scrub_rect.x) / scrub_rect.w.max(1.0)).clamp(0.0, 1.0);
        player.seek(frac * player.duration_secs);
    }

    let frac = if player.duration_secs > 0.0 {
        (player.position_secs / player.duration_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ctx.draw
        .add_rect_filled(scrub_rect, 2.5, ctx.theme.control_bg_hover);
    if frac > 0.002 {
        ctx.draw.add_rect_filled(
            Rect::new(scrub_rect.x, scrub_rect.y, scrub_rect.w * frac, scrub_rect.h),
            2.5,
            ctx.theme.accent,
        );
    }
    let thumb_r = if scrub_resp.hovered || scrub_resp.held { 6.5 } else { 5.0 };
    ctx.draw.add_circle_filled(
        Vec2::new(scrub_rect.x + scrub_rect.w * frac, scrub_rect.center().y),
        thumb_r,
        ctx.theme.accent,
    );

    // 3) Transport Controls Row (SVG Icons)
    let ctrl_y = scrub_rect.bottom() + 10.0;
    let mut cx = outer.x + 12.0;
    let bsz = 28.0;

    let mut mini_icon_btn = |key: &str, svg: &str, active: bool| -> bool {
        let br = Rect::new(cx, ctrl_y, bsz, bsz);
        cx += bsz + 6.0;
        let bid = id.with(key);
        let r = ctx.interact(bid, br, true);
        let hov = ctx.anim.animate_bool(bid.with("__h"), r.hovered, 16.0);
        if active || hov > 0.01 {
            ctx.draw.add_rect_filled(
                br,
                6.0,
                if active {
                    ctx.theme.accent.with_alpha(0.18)
                } else {
                    ctx.theme.control_bg_hover.mul_alpha(hov)
                },
            );
        }
        if let Some(ih) = ctx.media.load_svg(svg, 16) {
            let tint = if active {
                ctx.theme.accent
            } else {
                ctx.theme.text_secondary.lerp(ctx.theme.text_primary, hov)
            };
            ctx.draw.add_image(
                ih,
                Rect::new(br.center().x - 8.0, br.center().y - 8.0, 16.0, 16.0),
                0.0,
                tint,
                0.0,
                Color::TRANSPARENT,
            );
        }
        r.clicked
    };

    if mini_icon_btn("skip_back", crate::icons::SKIP_BACK, false) {
        player.seek((player.position_secs - 2.0).max(0.0));
    }
    let play_icon = if player.playing {
        crate::icons::PAUSE
    } else {
        crate::icons::PLAY
    };
    if mini_icon_btn("play_pause", play_icon, player.playing) {
        player.playing = !player.playing;
    }
    if mini_icon_btn("skip_fwd", crate::icons::SKIP_FORWARD, false) {
        player.seek((player.position_secs + 2.0).min(player.duration_secs));
    }
    if mini_icon_btn("loop", crate::icons::REPEAT, player.looping) {
        player.looping = !player.looping;
    }
    let vol_icon = if player.muted {
        crate::icons::VOLUME_MUTE
    } else {
        crate::icons::VOLUME
    };
    if mini_icon_btn("mute", vol_icon, player.muted) {
        player.muted = !player.muted;
    }

    // Speed cycle pill (0.5x / 1.0x / 1.5x / 2.0x)
    let speed_lbl = format!("{:.1}x", player.speed);
    let (sw, _) = ctx.font.measure_text(&speed_lbl, 12.0);
    let spd_rect = Rect::new(cx + 4.0, ctrl_y + 2.0, sw + 14.0, bsz - 4.0);
    let spd_resp = ctx.interact(id.with("speed"), spd_rect, true);
    if spd_resp.clicked {
        player.speed = match player.speed {
            s if s < 0.75 => 1.0,
            s if s < 1.25 => 1.5,
            s if s < 1.75 => 2.0,
            _ => 0.5,
        };
    }
    ctx.draw.add_rect(
        spd_rect,
        6.0,
        if spd_resp.hovered {
            ctx.theme.control_bg_hover
        } else {
            ctx.theme.control_bg
        },
        1.0,
        ctx.theme.border_solid,
    );
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(spd_rect.x + 7.0, spd_rect.y + 4.0),
        12.0,
        ctx.theme.text_secondary,
        &speed_lbl,
    );

    // Right-aligned timecode readout (`00:03 / 00:08`)
    let tc = format!(
        "{} / {}",
        crate::media::VideoPlayer::format_time(player.position_secs),
        crate::media::VideoPlayer::format_time(player.duration_secs)
    );
    let (tcw, _) = ctx.font.measure_text(&tc, 12.0);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(outer.right() - tcw - 14.0, ctrl_y + 6.0),
        12.0,
        ctx.theme.text_muted,
        &tc,
    );
}
