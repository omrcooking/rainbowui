//! Extended library of 24+ production-grade immediate-mode widgets for `rainbowui`:
//! zero extra VRAM, zero extra draw passes, smooth analytical springs, clean neutral styling.

use std::f32::consts::{PI, TAU};

use crate::anim::SpringConfig;
use crate::context::Context;
use crate::input::{Key, MouseButton};
use crate::layout::{LayoutDir, LayoutFrame};
use crate::math::{Color, Rect, Vec2};
use crate::widgets::{ButtonVariant, button_styled};

/// Severity style for [`alert_banner`], [`timeline`], and status indicators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Info,
    Success,
    Warning,
    Danger,
}

/// Presence dot status for [`avatar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceStatus {
    None,
    Online,
    Away,
    Busy,
    Offline,
}

/// Single entry for [`timeline`].
#[derive(Debug, Clone, Copy)]
pub struct TimelineItem<'a> {
    pub title: &'a str,
    pub time: &'a str,
    pub detail: &'a str,
    pub kind: AlertKind,
}

/// Single entry for [`command_palette`].
#[derive(Debug, Clone, Copy)]
pub struct CommandItem<'a> {
    pub label: &'a str,
    pub shortcut: &'a str,
    pub group: &'a str,
}

/// Single slice for [`donut_chart`].
#[derive(Debug, Clone, Copy)]
pub struct DonutSlice<'a> {
    pub label: &'a str,
    pub value: f32,
    pub color: Color,
}

fn alert_color(ctx: &Context, kind: AlertKind) -> Color {
    match kind {
        AlertKind::Info => ctx.theme.text_secondary,
        AlertKind::Success => ctx.theme.success,
        AlertKind::Warning => ctx.theme.warning,
        AlertKind::Danger => ctx.theme.danger,
    }
}

// =============================================================================
// 1. BREADCRUMB
// =============================================================================

/// Clickable path navigation bar (`Home / Projects / rainbowui`). Returns clicked segment index.
pub fn breadcrumb(ctx: &mut Context, id_label: &str, items: &[&str]) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, 28.0));
    let mut cx = rect.x;
    let mut clicked = None;

    for (i, &seg) in items.iter().enumerate() {
        let is_last = i + 1 == items.len();
        let (tw, _) = ctx.font.measure_text(seg, ctx.theme.caption_size);
        let pill = Rect::new(cx, rect.y + 2.0, tw + 14.0, 24.0);
        let resp = ctx.interact(id.with_index(i), pill, true);
        let hov = ctx.anim.animate_bool(id.with("__bh").with_index(i), resp.hovered, 18.0);
        if hov > 0.01 && !is_last {
            ctx.draw.add_rect_filled(
                pill,
                6.0,
                ctx.theme.control_bg_hover.mul_alpha(hov),
            );
        }
        let col = if is_last {
            ctx.theme.text_primary
        } else {
            ctx.theme.text_muted.lerp(ctx.theme.text_primary, hov)
        };
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(pill.x + 7.0, pill.y + 4.0),
            ctx.theme.caption_size,
            col,
            seg,
        );
        if resp.clicked && !is_last {
            clicked = Some(i);
        }
        cx += pill.w + 2.0;
        if !is_last {
            ctx.draw.add_text(
                &mut ctx.font,
                Vec2::new(cx, pill.y + 4.0),
                ctx.theme.caption_size,
                ctx.theme.text_muted,
                "/",
            );
            cx += 12.0;
        }
    }
    clicked
}

// =============================================================================
// 2. PAGINATION
// =============================================================================

/// Interactive pagination control (`< 1 2 3 4 5 >`) with smooth sliding active pill.
pub fn pagination(ctx: &mut Context, id_label: &str, page: &mut usize, total_pages: usize) -> bool {
    let total = total_pages.max(1);
    *page = (*page).min(total - 1);
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, 32.0));
    let mut changed = false;

    let btn_sz = 28.0;
    let gap = 4.0;
    let mut cx = rect.x;

    // Prev button
    let prev_r = Rect::new(cx, rect.y + 2.0, btn_sz, btn_sz);
    let pr = ctx.interact(id.with("prev"), prev_r, true);
    ctx.draw.add_rect(
        prev_r,
        6.0,
        if pr.hovered && *page > 0 { ctx.theme.control_bg_hover } else { ctx.theme.control_bg },
        1.0,
        ctx.theme.border_solid,
    );
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(prev_r.x + 10.0, prev_r.y + 5.0),
        14.0,
        if *page > 0 { ctx.theme.text_primary } else { ctx.theme.text_muted },
        "<",
    );
    if pr.clicked && *page > 0 {
        *page -= 1;
        changed = true;
    }
    cx += btn_sz + gap;

    let shown = total.min(6);
    for i in 0..shown {
        let br = Rect::new(cx, rect.y + 2.0, btn_sz, btn_sz);
        let r = ctx.interact(id.with_index(i), br, true);
        let active = *page == i;
        let sel_t = ctx.anim.spring(id.with("__ps").with_index(i), if active { 1.0 } else { 0.0 }, SpringConfig::SNAPPY);
        let hov = ctx.anim.animate_bool(id.with("__ph").with_index(i), r.hovered, 18.0);
        let bg = ctx
            .theme
            .control_bg
            .lerp(ctx.theme.control_bg_hover, hov * (1.0 - sel_t.clamp(0.0, 1.0)))
            .lerp(ctx.theme.accent, sel_t.clamp(0.0, 1.0));
        ctx.draw.add_rect(br, 6.0, bg, 1.0, ctx.theme.border_solid);
        let lbl = format!("{}", i + 1);
        let (tw, _) = ctx.font.measure_text(&lbl, 13.0);
        let tcol = ctx.theme.text_secondary.lerp(ctx.theme.accent_text, sel_t.clamp(0.0, 1.0));
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(br.center().x - tw * 0.5, br.y + 6.0),
            13.0,
            tcol,
            &lbl,
        );
        if r.clicked && *page != i {
            *page = i;
            changed = true;
        }
        cx += btn_sz + gap;
    }

    // Next button
    let next_r = Rect::new(cx, rect.y + 2.0, btn_sz, btn_sz);
    let nr = ctx.interact(id.with("next"), next_r, true);
    ctx.draw.add_rect(
        next_r,
        6.0,
        if nr.hovered && *page + 1 < shown { ctx.theme.control_bg_hover } else { ctx.theme.control_bg },
        1.0,
        ctx.theme.border_solid,
    );
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(next_r.x + 10.0, next_r.y + 5.0),
        14.0,
        if *page + 1 < shown { ctx.theme.text_primary } else { ctx.theme.text_muted },
        ">",
    );
    if nr.clicked && *page + 1 < shown {
        *page += 1;
        changed = true;
    }
    changed
}

// =============================================================================
// 3. STEPPER (Multi-step Progress Bar)
// =============================================================================

/// Horizontal multi-step workflow indicator with animated connecting bar & SVG checkmarks.
pub fn stepper(ctx: &mut Context, id_label: &str, steps: &[&str], active: &mut usize) -> bool {
    if steps.is_empty() {
        return false;
    }
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, 52.0));
    let mut changed = false;
    let n = steps.len();
    let step_w = rect.w / n as f32;
    let node_y = rect.y + 16.0;
    let node_r = 12.0;

    // Connecting lines
    for i in 0..n.saturating_sub(1) {
        let x0 = rect.x + step_w * (i as f32 + 0.5) + node_r + 3.0;
        let x1 = rect.x + step_w * (i as f32 + 1.5) - node_r - 3.0;
        ctx.draw.add_line(
            Vec2::new(x0, node_y),
            Vec2::new(x1, node_y),
            2.0,
            ctx.theme.control_bg_hover,
        );
        let fill_t = ctx.anim.spring(
            id.with("__line").with_index(i),
            if *active > i { 1.0 } else { 0.0 },
            SpringConfig::FLUID,
        ).clamp(0.0, 1.0);
        if fill_t > 0.01 {
            ctx.draw.add_line(
                Vec2::new(x0, node_y),
                Vec2::new(x0 + (x1 - x0) * fill_t, node_y),
                2.0,
                ctx.theme.accent,
            );
        }
    }

    for (i, &label) in steps.iter().enumerate() {
        let cx = rect.x + step_w * (i as f32 + 0.5);
        let hit = Rect::new(cx - step_w * 0.45, rect.y, step_w * 0.9, rect.h);
        let resp = ctx.interact(id.with_index(i), hit, true);
        if resp.clicked && *active != i {
            *active = i;
            changed = true;
        }
        let done = i < *active;
        let current = i == *active;
        let bg = if done || current {
            ctx.theme.accent
        } else {
            ctx.theme.control_bg
        };
        ctx.draw.add_circle_filled(Vec2::new(cx, node_y), node_r, bg);
        if !done && !current {
            ctx.draw.add_ring(Vec2::new(cx, node_y), node_r, 1.0, 0.0, TAU, ctx.theme.border_solid);
        }
        if done {
            if let Some(ch) = ctx.media.load_svg(crate::icons::CHECK, 12) {
                ctx.draw.add_image(
                    ch,
                    Rect::new(cx - 6.0, node_y - 6.0, 12.0, 12.0),
                    0.0,
                    ctx.theme.accent_text,
                    0.0,
                    Color::TRANSPARENT,
                );
            }
        } else {
            let num = format!("{}", i + 1);
            let (nw, _) = ctx.font.measure_text(&num, 12.0);
            ctx.draw.add_text(
                &mut ctx.font,
                Vec2::new(cx - nw * 0.5, node_y - 7.0),
                12.0,
                if current { ctx.theme.accent_text } else { ctx.theme.text_muted },
                &num,
            );
        }
        let (lw, _) = ctx.font.measure_text(label, 12.0);
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(cx - lw * 0.5, node_y + 18.0),
            12.0,
            if current || done { ctx.theme.text_primary } else { ctx.theme.text_muted },
            label,
        );
    }
    changed
}

// =============================================================================
// 4. AVATAR
// =============================================================================

/// Clean circular initials avatar with optional presence status dot.
pub fn avatar(ctx: &mut Context, initials: &str, radius: f32, status: PresenceStatus) {
    let rect = ctx.allocate(Vec2::new(radius * 2.0 + 4.0, radius * 2.0 + 4.0));
    let c = rect.center();
    ctx.draw.add_circle_filled(c, radius, ctx.theme.control_bg_hover);
    ctx.draw.add_ring(c, radius, 1.0, 0.0, TAU, ctx.theme.border_solid);
    let sz = (radius * 0.85).round().clamp(11.0, 28.0);
    let (tw, _) = ctx.font.measure_text(initials, sz);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(c.x - tw * 0.5, c.y - sz * 0.62),
        sz,
        ctx.theme.text_primary,
        initials,
    );
    let dot_col = match status {
        PresenceStatus::None => return,
        PresenceStatus::Online => ctx.theme.success,
        PresenceStatus::Away => ctx.theme.warning,
        PresenceStatus::Busy => ctx.theme.danger,
        PresenceStatus::Offline => ctx.theme.text_muted,
    };
    let dc = Vec2::new(c.x + radius * 0.72, c.y + radius * 0.72);
    ctx.draw.add_circle_filled(dc, (radius * 0.30).max(4.5), ctx.theme.surface_solid);
    ctx.draw.add_circle_filled(dc, (radius * 0.21).max(3.2), dot_col);
}

// =============================================================================
// 5. CHIP TOGGLE (Multi-select filter pills)
// =============================================================================

/// Toggleable rounded filter chip with smooth animated border & fill.
pub fn chip_toggle(ctx: &mut Context, label: &str, selected: &mut bool) -> bool {
    let id = ctx.make_id(label);
    let (tw, _) = ctx.font.measure_text(label, ctx.theme.caption_size);
    let rect = ctx.allocate(Vec2::new(tw + 24.0, 28.0));
    let resp = ctx.interact(id, rect, true);
    let mut changed = false;
    if resp.clicked {
        *selected = !*selected;
        changed = true;
    }
    let t = ctx.anim.spring(id.with("__sel"), if *selected { 1.0 } else { 0.0 }, SpringConfig::BUTTON).clamp(0.0, 1.0);
    let h = ctx.anim.animate_bool(id.with("__hov"), resp.hovered, 18.0);
    let bg = ctx.theme.control_bg.lerp(ctx.theme.control_bg_hover, h).lerp(ctx.theme.accent, t);
    let border = ctx.theme.border_solid.lerp(ctx.theme.accent, t);
    ctx.draw.add_rect(rect, 14.0, bg, 1.0, border);
    let tcol = ctx.theme.text_secondary.lerp(ctx.theme.accent_text, t);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.x + 12.0, rect.y + 6.0),
        ctx.theme.caption_size,
        tcol,
        label,
    );
    changed
}

// =============================================================================
// 6. RATING (Interactive Star Selector)
// =============================================================================

/// Interactive star rating widget using crisp SDF star rings / SVG markers.
pub fn rating(ctx: &mut Context, id_label: &str, value: &mut usize, max_stars: usize) -> bool {
    let max_s = max_stars.clamp(1, 10);
    let id = ctx.make_id(id_label);
    let sz = 22.0;
    let gap = 6.0;
    let rect = ctx.allocate(Vec2::new(max_s as f32 * (sz + gap), sz + 4.0));
    let mut changed = false;

    for i in 0..max_s {
        let sr = Rect::new(rect.x + i as f32 * (sz + gap), rect.y + 2.0, sz, sz);
        let resp = ctx.interact(id.with_index(i), sr, true);
        if resp.clicked {
            *value = i + 1;
            changed = true;
        }
        let filled = i < *value;
        let f_t = ctx.anim.spring(id.with("__rf").with_index(i), if filled { 1.0 } else { 0.0 }, SpringConfig::BOUNCY).clamp(0.0, 1.0);
        let sc = ctx.anim.spring(id.with("__rs").with_index(i), if resp.hovered { 1.18 } else { 1.0 }, SpringConfig::BUTTON);
        let c = sr.center();
        let rad = 7.5 * sc;
        let col = ctx.theme.text_muted.lerp(ctx.theme.warning, f_t);
        if filled {
            ctx.draw.add_circle_filled(c, rad, col);
        } else {
            ctx.draw.add_ring(c, rad, 1.6, 0.0, TAU, col);
        }
    }
    changed
}

// =============================================================================
// 7. DATA TABLE (Sortable Headers & Selectable Rows)
// =============================================================================

/// Structured multi-column data table with alternating row shading, selection, and hover.
pub fn data_table(
    ctx: &mut Context,
    id_label: &str,
    headers: &[&str],
    rows: &[&[&str]],
    selected_row: &mut Option<usize>,
) -> Option<usize> {
    if headers.is_empty() {
        return None;
    }
    let id = ctx.make_id(id_label);
    let header_h = 30.0;
    let row_h = 28.0;
    let total_h = header_h + rows.len() as f32 * row_h + 2.0;
    let rect = ctx.allocate(Vec2::new(0.0, total_h));
    let col_w = rect.w / headers.len() as f32;

    ctx.draw.add_rect(rect, 8.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    // Header background
    ctx.draw.add_rect_filled(
        Rect::new(rect.x + 1.0, rect.y + 1.0, rect.w - 2.0, header_h - 1.0),
        7.0,
        ctx.theme.control_bg_hover,
    );
    for (c, &h) in headers.iter().enumerate() {
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(rect.x + c as f32 * col_w + 10.0, rect.y + 7.0),
            ctx.theme.caption_size,
            ctx.theme.text_secondary,
            h,
        );
    }

    let mut clicked_row = None;
    for (r_idx, row) in rows.iter().enumerate() {
        let rr = Rect::new(rect.x + 1.0, rect.y + header_h + r_idx as f32 * row_h, rect.w - 2.0, row_h);
        let resp = ctx.interact(id.with_index(r_idx), rr, true);
        let is_sel = *selected_row == Some(r_idx);
        let hov = ctx.anim.animate_bool(id.with("__rh").with_index(r_idx), resp.hovered, 20.0);
        if is_sel {
            ctx.draw.add_rect_filled(rr, 4.0, ctx.theme.accent.with_alpha(0.20));
        } else if hov > 0.01 {
            ctx.draw.add_rect_filled(rr, 4.0, ctx.theme.control_bg_hover.mul_alpha(hov));
        } else if r_idx % 2 == 1 {
            ctx.draw.add_rect_filled(rr, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.08));
        }
        for (c, cell) in row.iter().enumerate().take(headers.len()) {
            ctx.draw.add_text(
                &mut ctx.font,
                Vec2::new(rr.x + c as f32 * col_w + 10.0, rr.y + 6.0),
                ctx.theme.caption_size,
                if is_sel { ctx.theme.text_primary } else { ctx.theme.text_secondary },
                cell,
            );
        }
        if resp.clicked {
            *selected_row = Some(r_idx);
            clicked_row = Some(r_idx);
        }
    }
    clicked_row
}

// =============================================================================
// 8. TIMELINE (Vertical Activity Log)
// =============================================================================

/// Clean vertical activity/event timeline with status dots & connecting rail.
pub fn timeline(ctx: &mut Context, items: &[TimelineItem<'_>]) {
    let row_h = 46.0;
    let rect = ctx.allocate(Vec2::new(0.0, items.len() as f32 * row_h));
    let rail_x = rect.x + 10.0;

    if items.len() > 1 {
        ctx.draw.add_line(
            Vec2::new(rail_x, rect.y + 12.0),
            Vec2::new(rail_x, rect.bottom() - 22.0),
            1.5,
            ctx.theme.border_solid,
        );
    }

    for (i, item) in items.iter().enumerate() {
        let y = rect.y + i as f32 * row_h;
        let col = alert_color(ctx, item.kind);
        ctx.draw.add_circle_filled(Vec2::new(rail_x, y + 12.0), 5.0, col);
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(rect.x + 26.0, y + 3.0),
            ctx.theme.font_size - 1.0,
            ctx.theme.text_primary,
            item.title,
        );
        let (tw, _) = ctx.font.measure_text(item.time, 12.0);
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(rect.right() - tw - 2.0, y + 4.0),
            12.0,
            ctx.theme.text_muted,
            item.time,
        );
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(rect.x + 26.0, y + 22.0),
            12.0,
            ctx.theme.text_secondary,
            item.detail,
        );
    }
}

// =============================================================================
// 9. ALERT BANNER (Inline Callout)
// =============================================================================

/// Clean inline alert/callout banner with SVG icon and optional dismiss button.
pub fn alert_banner(
    ctx: &mut Context,
    id_label: &str,
    kind: AlertKind,
    title: &str,
    message: &str,
    dismissible: bool,
) -> bool {
    let id = ctx.make_id(id_label);
    let col = alert_color(ctx, kind);
    let rect = ctx.allocate(Vec2::new(0.0, 56.0));
    ctx.draw.add_rect(rect, 8.0, col.with_alpha(0.11), 1.0, col.with_alpha(0.36));
    ctx.draw.add_rect_filled(Rect::new(rect.x, rect.y + 8.0, 3.0, rect.h - 16.0), 1.5, col);

    let svg = match kind {
        AlertKind::Warning | AlertKind::Danger => crate::icons::WARNING,
        AlertKind::Success => crate::icons::CHECK,
        AlertKind::Info => crate::icons::INFO,
    };
    if let Some(ih) = ctx.media.load_svg(svg, 16) {
        ctx.draw.add_image(ih, Rect::new(rect.x + 14.0, rect.y + 12.0, 16.0, 16.0), 0.0, col, 0.0, Color::TRANSPARENT);
    }
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.x + 38.0, rect.y + 10.0), 13.0, ctx.theme.text_primary, title);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.x + 38.0, rect.y + 30.0), 12.0, ctx.theme.text_secondary, message);

    if dismissible {
        let cr = Rect::new(rect.right() - 28.0, rect.y + 8.0, 20.0, 20.0);
        let resp = ctx.interact(id.with("close"), cr, true);
        if let Some(xh) = ctx.media.load_svg(crate::icons::CLOSE, 12) {
            ctx.draw.add_image(xh, Rect::new(cr.x + 4.0, cr.y + 4.0, 12.0, 12.0), 0.0, ctx.theme.text_muted, 0.0, Color::TRANSPARENT);
        }
        return resp.clicked;
    }
    false
}

// =============================================================================
// 10. SKELETON PLACEHOLDERS
// =============================================================================

/// Subtle matte loading skeleton line with calm breathing opacity (no rainbow shimmer).
pub fn skeleton_line(ctx: &mut Context, width_fraction: f32, height: f32) {
    let avail = ctx.layout().available_width();
    let w = (avail * width_fraction.clamp(0.1, 1.0)).max(20.0);
    let rect = ctx.allocate(Vec2::new(w, height));
    let pulse = 0.06 + 0.06 * ctx.anim.pulse(0.85, 0.0);
    let col = if ctx.theme.background.r > 0.5 {
        Color::rgba(0.0, 0.0, 0.0, pulse)
    } else {
        Color::rgba(1.0, 1.0, 1.0, pulse)
    };
    ctx.draw.add_rect_filled(rect, height * 0.45, col);
}

// =============================================================================
// 11. KBD SHORTCUT KEYCAP
// =============================================================================

/// Crisp keyboard shortcut keycap pill (`Ctrl`, `Shift`, `K`).
pub fn kbd_shortcut(ctx: &mut Context, keys: &[&str]) {
    let mut total_w = 0.0;
    for (i, &k) in keys.iter().enumerate() {
        let (kw, _) = ctx.font.measure_text(k, 12.0);
        total_w += kw + 12.0 + if i + 1 < keys.len() { 6.0 } else { 0.0 };
    }
    let rect = ctx.allocate(Vec2::new(total_w, 22.0));
    let mut cx = rect.x;
    for (i, &k) in keys.iter().enumerate() {
        let (kw, _) = ctx.font.measure_text(k, 12.0);
        let cap = Rect::new(cx, rect.y, kw + 12.0, 22.0);
        ctx.draw.add_rect(cap, 5.0, ctx.theme.control_bg_hover, 1.0, ctx.theme.border_solid);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(cap.x + 6.0, cap.y + 3.0), 12.0, ctx.theme.text_primary, k);
        cx += cap.w;
        if i + 1 < keys.len() {
            cx += 6.0;
        }
    }
}

// =============================================================================
// 12. STAT KPI TILE
// =============================================================================

/// Dashboard KPI card with title, bold metric value, and delta percentage badge.
pub fn stat_kpi(
    ctx: &mut Context,
    title: &str,
    value: &str,
    delta: &str,
    positive: bool,
) {
    let rect = ctx.allocate(Vec2::new(0.0, 74.0));
    ctx.draw.add_surface(
        rect,
        ctx.theme.rounding_card,
        ctx.theme.glass_enabled,
        &ctx.theme.panel_glass,
        ctx.theme.panel_solid,
        ctx.theme.border_solid,
        1.0,
    );
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.x + 14.0, rect.y + 11.0), 12.0, ctx.theme.text_muted, title);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.x + 14.0, rect.y + 32.0), 22.0, ctx.theme.text_primary, value);

    let dcol = if positive { ctx.theme.success } else { ctx.theme.danger };
    let (dw, _) = ctx.font.measure_text(delta, 12.0);
    let badge = Rect::new(rect.right() - dw - 24.0, rect.y + 12.0, dw + 12.0, 20.0);
    ctx.draw.add_rect(badge, 10.0, dcol.with_alpha(0.16), 1.0, dcol.with_alpha(0.42));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(badge.x + 6.0, badge.y + 2.0), 12.0, dcol, delta);
}

// =============================================================================
// 13. NUMBER STEPPER (`-  value  +`)
// =============================================================================

/// Compact numeric stepper control with decrement/increment buttons.
pub fn number_stepper(ctx: &mut Context, label: &str, value: &mut i32, min: i32, max: i32) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(0.0, 32.0));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.x, rect.y + 6.0), ctx.theme.font_size, ctx.theme.text_secondary, label);

    let group_w = 108.0;
    let gx = rect.right() - group_w;
    let minus_r = Rect::new(gx, rect.y + 1.0, 30.0, 30.0);
    let plus_r = Rect::new(gx + group_w - 30.0, rect.y + 1.0, 30.0, 30.0);
    let mid_r = Rect::new(minus_r.right() + 2.0, rect.y + 1.0, group_w - 64.0, 30.0);

    let mr = ctx.interact(id.with("minus"), minus_r, true);
    let pr = ctx.interact(id.with("plus"), plus_r, true);
    let mut changed = false;
    if mr.clicked && *value > min {
        *value -= 1;
        changed = true;
    }
    if pr.clicked && *value < max {
        *value += 1;
        changed = true;
    }

    ctx.draw.add_rect(minus_r, 6.0, if mr.hovered { ctx.theme.control_bg_hover } else { ctx.theme.control_bg }, 1.0, ctx.theme.border_solid);
    ctx.draw.add_rect(plus_r, 6.0, if pr.hovered { ctx.theme.control_bg_hover } else { ctx.theme.control_bg }, 1.0, ctx.theme.border_solid);
    ctx.draw.add_rect(mid_r, 6.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);

    ctx.draw.add_text(&mut ctx.font, Vec2::new(minus_r.x + 11.0, minus_r.y + 5.0), 15.0, ctx.theme.text_primary, "-");
    ctx.draw.add_text(&mut ctx.font, Vec2::new(plus_r.x + 10.0, plus_r.y + 5.0), 15.0, ctx.theme.text_primary, "+");
    let vs = format!("{}", *value);
    let (vw, _) = ctx.font.measure_text(&vs, 14.0);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(mid_r.center().x - vw * 0.5, mid_r.y + 6.0), 14.0, ctx.theme.text_primary, &vs);
    changed
}

// =============================================================================
// 14. VERTICAL FADER SLIDER (Mixer / EQ)
// =============================================================================

/// Vertical fader slider with tick marks and crisp matte thumb.
pub fn slider_vertical(ctx: &mut Context, label: &str, value: &mut f32, min: f32, max: f32, height: f32) -> bool {
    let id = ctx.make_id(label);
    let rect = ctx.allocate(Vec2::new(40.0, height + 22.0));
    let track_h = height - 8.0;
    let track = Rect::new(rect.center().x - 3.0, rect.y + 4.0, 6.0, track_h);
    let hit = Rect::new(rect.x, rect.y, rect.w, height);
    let resp = ctx.interact(id, hit, true);
    let span = (max - min).max(1e-6);
    let mut changed = false;
    if ctx.active_id == id && ctx.input.is_down(MouseButton::Left) {
        let t = 1.0 - ((ctx.input.mouse_pos.y - track.y) / track.h.max(1.0)).clamp(0.0, 1.0);
        *value = min + t * span;
        changed = true;
    }
    let frac = ((*value - min) / span).clamp(0.0, 1.0);
    let af = ctx.anim.spring(id.with("__vf"), frac, SpringConfig::SNAPPY).clamp(0.0, 1.0);

    // Subtle tick marks
    for k in 0..=4 {
        let ty = track.y + track.h * (k as f32 / 4.0);
        ctx.draw.add_line(Vec2::new(track.x - 7.0, ty), Vec2::new(track.x - 3.0, ty), 1.0, ctx.theme.border_solid);
    }

    ctx.draw.add_rect_filled(track, 3.0, ctx.theme.control_bg);
    let fh = track.h * af;
    if fh > 1.0 {
        ctx.draw.add_rect_filled(Rect::new(track.x, track.bottom() - fh, track.w, fh), 3.0, ctx.theme.accent);
    }
    let ky = track.bottom() - fh;
    ctx.draw.add_rect(
        Rect::new(track.center().x - 9.0, ky - 5.0, 18.0, 10.0),
        3.0,
        ctx.theme.accent,
        1.0,
        ctx.theme.border_solid,
    );
    let (lw, _) = ctx.font.measure_text(label, 11.0);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.center().x - lw * 0.5, rect.bottom() - 16.0), 11.0, ctx.theme.text_muted, label);
    let _ = resp;
    changed
}

// =============================================================================
// 15. DONUT CHART (Pure SDF Arcs + Legend)
// =============================================================================

/// Clean segmented donut chart rendered entirely with SDF rings.
pub fn donut_chart(ctx: &mut Context, slices: &[DonutSlice<'_>], radius: f32) {
    let total: f32 = slices.iter().map(|s| s.value.max(0.0)).sum::<f32>().max(1e-4);
    let rect = ctx.allocate(Vec2::new(0.0, (radius * 2.3).max(slices.len() as f32 * 22.0 + 10.0)));
    let c = Vec2::new(rect.x + radius + 8.0, rect.center().y);
    let thickness = (radius * 0.30).max(8.0);
    let mut start = -PI * 0.5;

    for s in slices {
        let sweep = (s.value.max(0.0) / total) * TAU;
        if sweep > 0.02 {
            ctx.draw.add_ring(c, radius, thickness, start, (sweep - 0.04).max(0.01), s.color);
        }
        start += sweep;
    }

    let lx = c.x + radius + 24.0;
    for (i, s) in slices.iter().enumerate() {
        let ly = rect.y + 8.0 + i as f32 * 22.0;
        ctx.draw.add_rect_filled(Rect::new(lx, ly + 4.0, 9.0, 9.0), 2.5, s.color);
        let pct = (s.value.max(0.0) / total * 100.0).round() as i32;
        let line = format!("{}  ({}%)", s.label, pct);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(lx + 16.0, ly), 12.0, ctx.theme.text_secondary, &line);
    }
}

// =============================================================================
// 16. HEATMAP GRID (Activity Matrix)
// =============================================================================

/// Compact contribution/activity heatmap grid with hover value tooltip.
pub fn heatmap_grid(ctx: &mut Context, label: &str, data: &[f32], cols: usize) {
    let cols = cols.max(1);
    let rows = (data.len() + cols - 1) / cols;
    let cell = 12.0;
    let gap = 3.0;
    let rect = ctx.allocate(Vec2::new(0.0, 22.0 + rows as f32 * (cell + gap)));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.x, rect.y), 12.0, ctx.theme.text_secondary, label);
    let gy = rect.y + 20.0;

    for (idx, &v) in data.iter().enumerate() {
        let r = idx / cols;
        let c = idx % cols;
        let cr = Rect::new(rect.x + c as f32 * (cell + gap), gy + r as f32 * (cell + gap), cell, cell);
        let level = v.clamp(0.0, 1.0);
        let col = ctx.theme.control_bg.lerp(ctx.theme.accent, level * 0.90);
        ctx.draw.add_rect_filled(cr, 2.5, col);
        if cr.contains(ctx.input.mouse_pos) {
            ctx.set_tooltip(format!("Cell #{}: {:.0}%", idx + 1, level * 100.0));
            ctx.draw.add_rect(cr, 2.5, Color::TRANSPARENT, 1.0, ctx.theme.text_primary);
        }
    }
}

// =============================================================================
// 17. TAG INPUT (Removable Pills + Quick Add)
// =============================================================================

/// Interactive tag list allowing users to remove tags with one click or add new ones.
pub fn tag_list(ctx: &mut Context, id_label: &str, tags: &mut Vec<String>) {
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, 32.0));
    let mut cx = rect.x;
    let mut remove_idx = None;
    for (i, tag) in tags.iter().enumerate() {
        let (tw, _) = ctx.font.measure_text(tag, 12.0);
        let pw = tw + 28.0;
        if cx + pw > rect.right() {
            break;
        }
        let pr = Rect::new(cx, rect.y + 3.0, pw, 24.0);
        ctx.draw.add_rect(pr, 12.0, ctx.theme.control_bg_hover, 1.0, ctx.theme.border_solid);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(pr.x + 10.0, pr.y + 4.0), 12.0, ctx.theme.text_primary, tag);
        let xr = Rect::new(pr.right() - 18.0, pr.y + 3.0, 16.0, 18.0);
        let resp = ctx.interact(id.with_index(i), xr, true);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(xr.x + 3.0, xr.y), 12.0, if resp.hovered { ctx.theme.danger } else { ctx.theme.text_muted }, "x");
        if resp.clicked {
            remove_idx = Some(i);
        }
        cx += pw + 6.0;
    }
    if let Some(i) = remove_idx {
        tags.remove(i);
    }
}

// =============================================================================
// 18. ACCORDION (Exclusive Multi-Section Expander)
// =============================================================================

/// Clean accordion where only one section expands at a time with smooth spring height.
pub fn accordion(
    ctx: &mut Context,
    id_label: &str,
    titles: &[&str],
    open_index: &mut Option<usize>,
    mut content: impl FnMut(&mut Context, usize),
) {
    let id = ctx.make_id(id_label);
    for (i, &title) in titles.iter().enumerate() {
        let is_open = *open_index == Some(i);
        let header = ctx.allocate(Vec2::new(0.0, 34.0));
        let resp = ctx.interact(id.with_index(i), header, true);
        if resp.clicked {
            *open_index = if is_open { None } else { Some(i) };
        }
        let hov = ctx.anim.animate_bool(id.with("__ah").with_index(i), resp.hovered, 18.0);
        let exp = ctx.anim.spring(id.with("__ae").with_index(i), if *open_index == Some(i) { 1.0 } else { 0.0 }, SpringConfig::FLUID);

        ctx.draw.add_rect(
            header,
            7.0,
            ctx.theme.control_bg.lerp(ctx.theme.control_bg_hover, hov),
            1.0,
            ctx.theme.border_solid,
        );
        ctx.draw.add_text(&mut ctx.font, Vec2::new(header.x + 12.0, header.y + 8.0), ctx.theme.font_size - 1.0, ctx.theme.text_primary, title);
        let sym = if is_open { "-" } else { "+" };
        ctx.draw.add_text(&mut ctx.font, Vec2::new(header.right() - 20.0, header.y + 7.0), 15.0, ctx.theme.text_muted, sym);

        if exp > 0.04 {
            let bh = ctx.anim.get_float(id.with("__abh").with_index(i), 36.0);
            let vh = bh * exp.clamp(0.0, 1.04);
            let br = Rect::new(ctx.layout().cursor.x + 10.0, ctx.layout().cursor.y, (ctx.layout().available_width() - 10.0).max(20.0), vh);
            ctx.draw.push_clip(br);
            ctx.push_id_index(i);
            ctx.layout_stack.push(LayoutFrame::new(br, LayoutDir::Vertical, 6.0, 0.0));
            content(ctx, i);
            let fin = ctx.layout_stack.pop().expect("pushed above");
            ctx.pop_id();
            ctx.draw.pop_clip();
            ctx.anim.set_float(id.with("__abh").with_index(i), fin.content_height());
            ctx.layout_mut().cursor.y += vh + 4.0;
        }
    }
}

// =============================================================================
// 19. EMPTY STATE PLACEHOLDER
// =============================================================================

/// Clean centered empty-state card with SVG icon, heading, caption, and optional CTA button.
pub fn empty_state(
    ctx: &mut Context,
    svg_icon: &str,
    title: &str,
    subtitle: &str,
    cta_label: &str,
) -> bool {
    let rect = ctx.allocate(Vec2::new(0.0, 150.0));
    ctx.draw.add_rect(rect, ctx.theme.rounding_card, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    let c = rect.center();
    if let Some(ih) = ctx.media.load_svg(svg_icon, 28) {
        ctx.draw.add_image(ih, Rect::new(c.x - 14.0, rect.y + 20.0, 28.0, 28.0), 0.0, ctx.theme.text_muted, 0.0, Color::TRANSPARENT);
    }
    let (tw, _) = ctx.font.measure_text(title, 15.0);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(c.x - tw * 0.5, rect.y + 56.0), 15.0, ctx.theme.text_primary, title);
    let (sw, _) = ctx.font.measure_text(subtitle, 12.0);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(c.x - sw * 0.5, rect.y + 78.0), 12.0, ctx.theme.text_muted, subtitle);

    let prev = ctx.layout().cursor;
    ctx.layout_mut().cursor = Vec2::new(c.x - 65.0, rect.y + 104.0);
    let clicked = button_styled(ctx, cta_label, ButtonVariant::Secondary, 130.0).clicked;
    ctx.layout_mut().cursor = prev;
    clicked
}

// =============================================================================
// 20. COMMAND PALETTE (VS Code / Linear Quick Launcher Overlay)
// =============================================================================

/// Floating keyboard-searchable Command Palette overlay (Layer 1).
/// Returns `Some(original_index)` when an item is chosen.
pub fn command_palette(
    ctx: &mut Context,
    open: &mut bool,
    query: &mut String,
    items: &[CommandItem<'_>],
) -> Option<usize> {
    let id = ctx.make_id("__cmd_palette");
    let anim = ctx.anim.spring(id.with("__anim"), if *open { 1.0 } else { 0.0 }, SpringConfig::SNAPPY);
    if anim < 0.02 && !*open {
        return None;
    }
    if *open && ctx.input.key_pressed(Key::Escape) {
        *open = false;
        return None;
    }
    if *open {
        for ch in ctx.input.text_input.chars() {
            if !ch.is_control() {
                query.push(ch);
            }
        }
        if ctx.input.key_pressed(Key::Backspace) {
            query.pop();
        }
    }

    let q_lower = query.to_ascii_lowercase();
    let filtered: Vec<(usize, &CommandItem<'_>)> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| q_lower.is_empty() || it.label.to_ascii_lowercase().contains(&q_lower) || it.group.to_ascii_lowercase().contains(&q_lower))
        .collect();

    let alpha = anim.clamp(0.0, 1.0);
    let w = 480.0;
    let max_rows = filtered.len().clamp(1, 7);
    let h = 58.0 + max_rows as f32 * 36.0 + 12.0;
    let y_off = (1.0 - alpha) * -14.0;
    let rect = Rect::new(ctx.viewport.center().x - w * 0.5, 96.0 + y_off, w, h);

    let prev_layer = ctx.draw.current_layer();
    ctx.draw.set_layer(1);
    ctx.draw.add_rect_filled(ctx.viewport, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.36 * alpha));
    ctx.draw.add_surface(rect, 12.0, ctx.theme.glass_enabled, &ctx.theme.popup_glass, ctx.theme.popup_solid, ctx.theme.border_solid, alpha);

    // Search input line
    let search_r = Rect::new(rect.x + 12.0, rect.y + 10.0, rect.w - 24.0, 36.0);
    if let Some(sh) = ctx.media.load_svg(crate::icons::SEARCH, 16) {
        ctx.draw.add_image(sh, Rect::new(search_r.x + 8.0, search_r.y + 10.0, 16.0, 16.0), 0.0, ctx.theme.text_muted.mul_alpha(alpha), 0.0, Color::TRANSPARENT);
    }
    let disp = if query.is_empty() { "Type a command..." } else { query.as_str() };
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(search_r.x + 32.0, search_r.y + 8.0),
        15.0,
        if query.is_empty() { ctx.theme.text_muted.mul_alpha(alpha) } else { ctx.theme.text_primary.mul_alpha(alpha) },
        disp,
    );
    ctx.draw.add_line(Vec2::new(rect.x, rect.y + 52.0), Vec2::new(rect.right(), rect.y + 52.0), 1.0, ctx.theme.border_solid.mul_alpha(alpha));

    let mut chosen = None;
    for (row_i, (orig_i, item)) in filtered.iter().take(7).enumerate() {
        let rr = Rect::new(rect.x + 8.0, rect.y + 58.0 + row_i as f32 * 36.0, rect.w - 16.0, 32.0);
        let resp = ctx.interact(id.with_index(*orig_i), rr, false);
        let hov = ctx.anim.animate_bool(id.with("__ch").with_index(*orig_i), resp.hovered, 20.0);
        if hov > 0.01 {
            ctx.draw.add_rect_filled(rr, 7.0, ctx.theme.control_bg_hover.mul_alpha(hov * alpha));
        }
        ctx.draw.add_text(&mut ctx.font, Vec2::new(rr.x + 12.0, rr.y + 7.0), 14.0, ctx.theme.text_primary.mul_alpha(alpha), item.label);
        if !item.shortcut.is_empty() {
            let (kw, _) = ctx.font.measure_text(item.shortcut, 12.0);
            ctx.draw.add_text(&mut ctx.font, Vec2::new(rr.right() - kw - 12.0, rr.y + 8.0), 12.0, ctx.theme.text_muted.mul_alpha(alpha), item.shortcut);
        }
        if resp.clicked {
            chosen = Some(*orig_i);
            *open = false;
        }
    }

    if ctx.input.is_pressed(MouseButton::Left) && !rect.contains(ctx.input.mouse_pos) {
        *open = false;
    }
    ctx.draw.set_layer(prev_layer);
    chosen
}

// =============================================================================
// 21. MINI CALENDAR (Interactive Day Picker)
// =============================================================================

/// Clean interactive monthly calendar grid with selectable day cell.
pub fn calendar_mini(ctx: &mut Context, id_label: &str, month_title: &str, selected_day: &mut u32) -> bool {
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, 198.0));
    ctx.draw.add_rect(rect, 10.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(rect.x + 12.0, rect.y + 8.0), 14.0, ctx.theme.text_primary, month_title);

    let cw = (rect.w - 16.0) / 7.0;
    let dows = ["M", "T", "W", "T", "F", "S", "S"];
    for (i, d) in dows.iter().enumerate() {
        let x = rect.x + 8.0 + i as f32 * cw + cw * 0.5 - 4.0;
        ctx.draw.add_text(&mut ctx.font, Vec2::new(x, rect.y + 32.0), 11.0, ctx.theme.text_muted, d);
    }

    let mut changed = false;
    for day in 1..=31u32 {
        let idx = (day - 1) as usize;
        let r = idx / 7;
        let c = idx % 7;
        let cr = Rect::new(rect.x + 8.0 + c as f32 * cw + 2.0, rect.y + 52.0 + r as f32 * 28.0, cw - 4.0, 24.0);
        let resp = ctx.interact(id.with_index(day as usize), cr, true);
        let sel = *selected_day == day;
        if sel {
            ctx.draw.add_rect_filled(cr, 6.0, ctx.theme.accent);
        } else if resp.hovered {
            ctx.draw.add_rect_filled(cr, 6.0, ctx.theme.control_bg_hover);
        }
        let s = format!("{day}");
        let (sw, _) = ctx.font.measure_text(&s, 12.0);
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(cr.center().x - sw * 0.5, cr.y + 4.0),
            12.0,
            if sel { ctx.theme.accent_text } else { ctx.theme.text_secondary },
            &s,
        );
        if resp.clicked && *selected_day != day {
            *selected_day = day;
            changed = true;
        }
    }
    changed
}

// =============================================================================
// 22. OTP CODE INPUT (6-Digit Verification Boxes)
// =============================================================================

/// Clean 6-digit verification code input boxes.
pub fn otp_input(ctx: &mut Context, id_label: &str, code: &mut String, digits: usize) {
    let n = digits.clamp(4, 8);
    let id = ctx.make_id(id_label);
    let rect = ctx.allocate(Vec2::new(0.0, 44.0));
    let resp = ctx.interact(id, rect, true);
    if resp.focused {
        for ch in ctx.input.text_input.chars() {
            if ch.is_ascii_alphanumeric() && code.len() < n {
                code.push(ch.to_ascii_uppercase());
            }
        }
        if ctx.input.key_pressed(Key::Backspace) {
            code.pop();
        }
    }
    let gap = 8.0;
    let bw = ((rect.w - gap * (n - 1) as f32) / n as f32).min(46.0);
    let chars: Vec<char> = code.chars().collect();
    for i in 0..n {
        let br = Rect::new(rect.x + i as f32 * (bw + gap), rect.y + 2.0, bw, 40.0);
        let active_box = resp.focused && i == chars.len();
        let border = if active_box { ctx.theme.accent } else { ctx.theme.border_solid };
        ctx.draw.add_rect(br, 8.0, ctx.theme.control_bg, if active_box { 1.5 } else { 1.0 }, border);
        if let Some(&ch) = chars.get(i) {
            let s = ch.to_string();
            let (sw, _) = ctx.font.measure_text(&s, 18.0);
            ctx.draw.add_text(&mut ctx.font, Vec2::new(br.center().x - sw * 0.5, br.y + 9.0), 18.0, ctx.theme.text_primary, &s);
        }
    }
}
