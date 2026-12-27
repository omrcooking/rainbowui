//! High-performance pro widget suite for `rainbowui`:
//! - **Search boxes**: live search with SVG icon, clear button, Esc clear, result badge, filter chips, fuzzy autocomplete
//! - **Lists & Trees**: `list_virtual` (100k+ rows in O(visible)), `list_view`, `list_selectable`, `list_multi_select`,
//!   `list_checkable`, `list_reorderable`, `list_key_value`, `list_grouped`, `list_item_rich`, `tree_node`, `list_tree`
//! - **Box Model & Layout**: `margin_box`, `padded_box`, `styled_box`, `inset_panel`, `divider_labeled`, `spacer`,
//!   `columns_2`, `columns_3`, `split_pane_h`, `toolbar`, `status_bar`, `tab_bar_closable`, `callout_card`
//! - **Studio Inputs**: `knob_rotary`, `xy_pad`, `slider_log`, `textarea`, `number_input_i32`, `inline_edit`,
//!   `copyable_field`, `code_block`, `secret_field`, `hex_color_input`, `unit_value`, `radio_group`,
//!   `switch_row_desc`, `filter_bar`, `sort_toggle`
//! - **Telemetry & Data Viz**: `perf_hud`, `log_viewer`, `meter_segmented`, `bullet_chart`, `stacked_bar`,
//!   `line_chart_multi`, `metric_delta`, `property_grid`, `status_dot`, `progress_stepped`, `countdown_ring`,
//!   `confirm_inline`, `keyboard_hint_bar`, `empty_search_state`

use std::f32::consts::PI;

use crate::anim::SpringConfig;
use crate::context::Context;
use crate::icons;
use crate::id::Id;
use crate::input::{Key, MouseButton};
use crate::layout::{LayoutDir, LayoutFrame};
use crate::math::{Color, Padding, Rect, Vec2};
use crate::style::{BoxModel, Margin, fuzzy_filter, fuzzy_score, spectrum};

// ============================================================================
//  Public helper structs
// ============================================================================

/// Log severity level for [`log_viewer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trace => "TRC",
            Self::Debug => "DBG",
            Self::Info => "INF",
            Self::Warn => "WRN",
            Self::Error => "ERR",
        }
    }

    pub fn color(self, ctx: &Context) -> Color {
        match self {
            Self::Trace => ctx.theme.text_muted,
            Self::Debug => ctx.theme.text_secondary,
            Self::Info => spectrum::SKY,
            Self::Warn => ctx.theme.warning,
            Self::Error => ctx.theme.danger,
        }
    }
}

/// Single log line rendered inside [`log_viewer`].
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

/// Rich list row model for [`list_item_rich`].
#[derive(Debug, Clone, Copy)]
pub struct ListRow<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub badge: Option<&'a str>,
    pub badge_color: Color,
    pub icon_svg: Option<&'a str>,
}

/// Sectioned list group for [`list_grouped`].
#[derive(Debug, Clone, Copy)]
pub struct ListGroup<'a> {
    pub header: &'a str,
    pub items: &'a [&'a str],
}

/// Action returned by [`list_reorderable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReorderAction {
    None,
    MovedUp(usize),
    MovedDown(usize),
    Removed(usize),
}

/// Sort direction for [`sort_toggle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    None,
    Asc,
    Desc,
}

/// Series for [`line_chart_multi`].
#[derive(Debug, Clone, Copy)]
pub struct ChartSeries<'a> {
    pub name: &'a str,
    pub values: &'a [f32],
    pub color: Color,
}

/// Key/value entry for [`property_grid`].
#[derive(Debug, Clone, Copy)]
pub struct PropertyItem<'a> {
    pub key: &'a str,
    pub value: &'a str,
    pub accent: Option<Color>,
}

/// Tree node model for [`list_tree`].
#[derive(Debug, Clone)]
pub struct TreeEntry {
    pub id: String,
    pub label: String,
    pub depth: usize,
    pub has_children: bool,
    pub badge: Option<String>,
}

// ============================================================================
//  1. SEARCH BOXES & FUZZY AUTOCOMPLETE
// ============================================================================

/// Crisp single-line search input with SVG magnifying glass icon, live clear `×` button,
/// Esc-to-clear, and smooth animated focus ring. Returns `true` when `query` changed.
pub fn search_box(
    ctx: &mut Context,
    id_label: &str,
    query: &mut String,
    placeholder: &str,
) -> bool {
    search_box_with_count(ctx, id_label, query, placeholder, None)
}

/// Search box displaying an optional live result counter pill on the right edge.
pub fn search_box_with_count(
    ctx: &mut Context,
    id_label: &str,
    query: &mut String,
    placeholder: &str,
    result_count: Option<usize>,
) -> bool {
    let id = ctx.make_id(id_label).with("__search");
    let h = 36.0;
    let rect = ctx.allocate(Vec2::new(0.0, h));
    let clear_size = 24.0;
    let has_query = !query.is_empty();
    let clear_rect = Rect::new(
        rect.right() - clear_size - 6.0,
        rect.y + (h - clear_size) * 0.5,
        clear_size,
        clear_size,
    );

    let mut changed = false;
    if has_query && ctx.input.is_pressed(MouseButton::Left) && clear_rect.contains(ctx.input.mouse_pos)
    {
        query.clear();
        changed = true;
    }

    let resp = ctx.interact(id, rect, true);
    let focus_t = ctx
        .anim
        .animate_bool(id.with("__foc"), resp.focused, 16.0);
    let hover_t = ctx
        .anim
        .animate_bool(id.with("__hov"), resp.hovered, 16.0);

    let bg = ctx
        .theme
        .control_bg
        .lerp(ctx.theme.control_bg_hover, hover_t.max(focus_t * 0.6));
    let border = ctx
        .theme
        .border_solid
        .lerp(ctx.effective_accent(), focus_t * 0.85);
    let r = ctx.effective_rounding();
    ctx.draw.add_rect(rect, r, bg, 1.0 + focus_t * 0.5, border);

    // Search SVG icon
    let icon_rect = Rect::new(rect.x + 10.0, rect.y + (h - 16.0) * 0.5, 16.0, 16.0);
    if let Some(handle) = ctx.media.load_svg(icons::SEARCH, 32) {
        let icon_col = ctx.theme.text_muted.lerp(ctx.effective_accent(), focus_t);
        ctx.draw.add_image(handle, icon_rect, 0.0, icon_col, 0.0, Color::TRANSPARENT);
    }

    // Handle typing when focused
    if resp.focused {
        if !ctx.input.text_input.is_empty() {
            let txt = ctx.input.text_input.clone();
            for ch in txt.chars() {
                if !ch.is_control() {
                    query.push(ch);
                    changed = true;
                }
            }
        }
        if ctx.input.key_pressed(Key::Backspace) && query.pop().is_some() {
            changed = true;
        }
        if ctx.input.key_pressed(Key::Escape) && !query.is_empty() {
            query.clear();
            changed = true;
        }
        if ctx.input.modifiers.ctrl && ctx.input.key_pressed(Key::V) && !ctx.clipboard_text.is_empty()
        {
            query.push_str(&ctx.clipboard_text);
            changed = true;
        }
    }

    // Reserve right side for clear button + optional count pill
    let mut right_edge = rect.right() - 10.0;
    if has_query {
        let chov = clear_rect.contains(ctx.input.mouse_pos);
        if chov {
            ctx.draw
                .add_rect_filled(clear_rect, clear_size * 0.5, ctx.theme.control_bg_hover);
        }
        if let Some(xh) = ctx.media.load_svg(icons::CLOSE, 28) {
            let xrect = clear_rect.shrink(6.0);
            ctx.draw.add_image(
                xh,
                xrect,
                0.0,
                if chov {
                    ctx.theme.text_primary
                } else {
                    ctx.theme.text_muted
                },
                0.0,
                Color::TRANSPARENT,
            );
        }
        right_edge = clear_rect.x - 6.0;
    }

    if let Some(count) = result_count {
        let badge = format!("{count}");
        let (bw, bh) = ctx.font.measure_text(&badge, 11.5);
        let pill_w = bw + 12.0;
        let pill_h = 20.0;
        let pill = Rect::new(right_edge - pill_w, rect.y + (h - pill_h) * 0.5, pill_w, pill_h);
        ctx.draw
            .add_rect_filled(pill, pill_h * 0.5, ctx.theme.control_bg_hover);
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(pill.x + 6.0, pill.y + (pill_h - bh) * 0.5 - 1.0),
            11.5,
            ctx.theme.text_secondary,
            &badge,
        );
        right_edge = pill.x - 8.0;
    }

    // Query or placeholder text clipped cleanly
    let text_x = rect.x + 34.0;
    let text_clip = Rect::new(text_x, rect.y, (right_edge - text_x).max(0.0), h);
    ctx.draw.push_clip(text_clip);
    let font_size = ctx.theme.font_size - 1.0;
    let (_, th) = ctx.font.measure_text("Ag", font_size);
    let ty = rect.y + (h - th) * 0.5 - 1.0;
    if query.is_empty() {
        ctx.draw
            .add_text(&mut ctx.font, Vec2::new(text_x, ty), font_size, ctx.theme.text_muted, placeholder);
    } else {
        ctx.draw
            .add_text(&mut ctx.font, Vec2::new(text_x, ty), font_size, ctx.theme.text_primary, query);
    }
    if resp.focused {
        let blink = (ctx.anim.cycle(2.0) * PI * 2.0).sin() > -0.1;
        if blink {
            let (tw, _) = ctx.font.measure_text(query, font_size);
            let cx = text_x + tw + 1.0;
            ctx.draw.add_rect_filled(
                Rect::new(cx, rect.y + 9.0, 1.5, h - 18.0),
                1.0,
                ctx.effective_accent(),
            );
        }
    }
    ctx.draw.pop_clip();

    changed
}

/// Combined search box + single-row filter chips bar. Returns `(query_changed, filter_changed)`.
pub fn search_box_with_filters(
    ctx: &mut Context,
    id_label: &str,
    query: &mut String,
    placeholder: &str,
    filters: &[&str],
    active_filter: &mut usize,
    result_count: Option<usize>,
) -> (bool, bool) {
    let q_changed = search_box_with_count(ctx, id_label, query, placeholder, result_count);
    let f_changed = filter_bar(ctx, &format!("{id_label}_flt"), filters, active_filter);
    (q_changed, f_changed)
}

/// Search box with a live fuzzy-filtered dropdown suggestion list on Layer 1.
/// Returns `Some(selected_index)` into `options` when a suggestion is clicked.
pub fn search_autocomplete(
    ctx: &mut Context,
    id_label: &str,
    query: &mut String,
    options: &[&str],
    placeholder: &str,
    max_suggestions: usize,
) -> Option<usize> {
    let anchor_id = ctx.make_id(id_label).with("__search");
    let before = ctx.layout().cursor;
    let _ = search_box(ctx, id_label, query, placeholder);
    let after = ctx.layout().cursor;
    let w = ctx.layout().available_width();
    let box_rect = Rect::new(before.x, before.y, w, (after.y - before.y - ctx.effective_spacing()).max(32.0));

    let focused = ctx.focus_id == anchor_id;
    let matches = fuzzy_filter(options, query, |s| s);
    let show = focused && !query.is_empty() && !matches.is_empty();
    if !show {
        return None;
    }

    let mut picked = None;
    let shown = matches.len().min(max_suggestions.max(1));
    let row_h = 30.0;
    let pop_rect = Rect::new(box_rect.x, box_rect.bottom() + 4.0, box_rect.w, shown as f32 * row_h + 8.0);

    ctx.draw.set_layer(1);
    ctx.draw.add_surface(
        pop_rect,
        ctx.theme.rounding_control + 2.0,
        ctx.theme.glass_enabled,
        &ctx.theme.popup_glass,
        ctx.theme.popup_solid,
        ctx.theme.border_solid,
        1.0,
    );

    for (k, (orig_idx, _score)) in matches.iter().take(shown).enumerate() {
        let r = Rect::new(pop_rect.x + 4.0, pop_rect.y + 4.0 + k as f32 * row_h, pop_rect.w - 8.0, row_h);
        let hov = r.contains(ctx.input.mouse_pos);
        if hov {
            ctx.draw.add_rect_filled(r, 6.0, ctx.theme.control_bg_hover);
            if ctx.input.is_pressed(MouseButton::Left) {
                *query = String::from(options[*orig_idx]);
                picked = Some(*orig_idx);
                ctx.focus_id = Id::NONE;
            }
        }
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(r.x + 10.0, r.y + 6.0),
            ctx.theme.font_size - 1.5,
            if hov { ctx.theme.text_primary } else { ctx.theme.text_secondary },
            options[*orig_idx],
        );
    }
    ctx.draw.set_layer(0);
    picked
}

/// Renders a crisp zero-results state when a search query matches nothing.
pub fn empty_search_state(ctx: &mut Context, query: &str, reset_label: &str) -> bool {
    let rect = ctx.allocate(Vec2::new(0.0, 92.0));
    ctx.draw
        .add_rect(rect, ctx.theme.rounding_card, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    let msg = format!("No matches for \"{}\"", query.trim());
    let (mw, _) = ctx.font.measure_text(&msg, ctx.theme.font_size);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(rect.center().x - mw * 0.5, rect.y + 20.0),
        ctx.theme.font_size,
        ctx.theme.text_secondary,
        &msg,
    );
    let bw = 116.0;
    let bh = 28.0;
    let brect = Rect::new(rect.center().x - bw * 0.5, rect.y + 50.0, bw, bh);
    let id = ctx.make_id("__empty_reset");
    let resp = ctx.interact(id, brect, true);
    ctx.draw.add_rect(
        brect,
        6.0,
        if resp.hovered { ctx.theme.control_bg_hover } else { ctx.theme.panel_solid },
        1.0,
        ctx.theme.border_solid,
    );
    let (rw, rh) = ctx.font.measure_text(reset_label, 12.5);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(brect.center().x - rw * 0.5, brect.center().y - rh * 0.5 - 1.0),
        12.5,
        ctx.theme.text_primary,
        reset_label,
    );
    resp.clicked
}

// ============================================================================
//  2. LISTS (VIRTUALIZED 100k+, SELECTABLE, CHECKABLE, REORDER, GROUPED, TREE)
// ============================================================================

/// **O(visible) virtualized list** capable of scrolling through **100,000+ rows**
/// at full monitor refresh rate with constant CPU & memory cost.
pub fn list_virtual(
    ctx: &mut Context,
    id_label: &str,
    height: f32,
    total_rows: usize,
    row_height: f32,
    mut draw_row: impl FnMut(&mut Context, usize, Rect, bool),
) {
    let id = ctx.make_id(id_label).with("__vlist");
    let rect = ctx.allocate(Vec2::new(0.0, height.max(48.0)));
    let row_h = row_height.max(16.0);
    let total_h = total_rows as f32 * row_h;
    let max_scroll = (total_h - rect.h).max(0.0);

    let scroll_id = id.with("__sy");
    let target_id = id.with("__syt");
    let mut target = ctx.anim.get_float(target_id, 0.0).clamp(0.0, max_scroll);
    if rect.contains(ctx.input.mouse_pos) && ctx.open_popup.is_none() && ctx.input.scroll_delta.y.abs() > 0.001
    {
        target = (target - ctx.input.scroll_delta.y * 44.0).clamp(0.0, max_scroll);
    }
    ctx.anim.set_float(target_id, target);
    let scroll_y = ctx
        .anim
        .spring(scroll_id, target, SpringConfig::SNAPPY)
        .clamp(0.0, max_scroll);

    ctx.draw.add_rect(
        rect,
        ctx.theme.rounding_control + 2.0,
        ctx.theme.control_bg,
        1.0,
        ctx.theme.border_solid,
    );

    let first = (scroll_y / row_h).floor().max(0.0) as usize;
    let visible = (rect.h / row_h).ceil() as usize + 2;
    let last = (first + visible).min(total_rows);
    let scrollbar_w = if max_scroll > 0.5 { 8.0 } else { 0.0 };

    ctx.draw.push_clip(rect.shrink(1.0));
    for idx in first..last {
        let ry = rect.y + idx as f32 * row_h - scroll_y;
        let row_rect = Rect::new(rect.x + 2.0, ry, (rect.w - 4.0 - scrollbar_w).max(20.0), row_h);
        if idx % 2 == 1 {
            ctx.draw.add_rect_filled(row_rect, 0.0, Color::rgba(1.0, 1.0, 1.0, 0.02));
        }
        let hovered = rect.contains(ctx.input.mouse_pos) && row_rect.contains(ctx.input.mouse_pos);
        if hovered {
            ctx.draw.add_rect_filled(row_rect, 5.0, ctx.theme.control_bg_hover);
        }
        draw_row(ctx, idx, row_rect, hovered);
    }
    ctx.draw.pop_clip();

    // Smooth slim scrollbar thumb
    if max_scroll > 0.5 {
        let track = Rect::new(rect.right() - 6.0, rect.y + 4.0, 3.5, rect.h - 8.0);
        ctx.draw.add_rect_filled(track, 2.0, Color::rgba(1.0, 1.0, 1.0, 0.06));
        let thumb_h = (track.h * (rect.h / total_h)).clamp(22.0, track.h);
        let frac = scroll_y / max_scroll;
        let thumb_y = track.y + (track.h - thumb_h) * frac;
        ctx.draw.add_rect_filled(
            Rect::new(track.x, thumb_y, track.w, thumb_h),
            2.0,
            ctx.theme.text_muted.mul_alpha(0.7),
        );
    }
}

/// Simple virtualized scrollable text list with optional live search filter.
pub fn list_view(
    ctx: &mut Context,
    id_label: &str,
    items: &[&str],
    height: f32,
    selected: &mut usize,
    filter_query: &str,
) -> bool {
    let filtered: Vec<usize> = if filter_query.trim().is_empty() {
        (0..items.len()).collect()
    } else {
        fuzzy_filter(items, filter_query, |s| s)
            .into_iter()
            .map(|(i, _)| i)
            .collect()
    };

    let mut changed = false;
    let mut clicked_orig: Option<usize> = None;
    let sel = *selected;

    list_virtual(ctx, id_label, height, filtered.len(), 30.0, |ctx, vis_idx, r, _hov| {
        let orig = filtered[vis_idx];
        let is_sel = orig == sel;
        if is_sel {
            ctx.draw.add_rect_filled(r, 5.0, ctx.effective_accent().mul_alpha(0.22));
            ctx.draw.add_rect_filled(Rect::new(r.x + 2.0, r.y + 6.0, 3.0, r.h - 12.0), 1.5, ctx.effective_accent());
        }
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(r.x + 12.0, r.y + 6.0),
            ctx.theme.font_size - 1.5,
            if is_sel { ctx.theme.text_primary } else { ctx.theme.text_secondary },
            items[orig],
        );
        if r.contains(ctx.input.mouse_pos) && ctx.input.is_pressed(MouseButton::Left) && ctx.open_popup.is_none() {
            clicked_orig = Some(orig);
        }
    });

    if let Some(idx) = clicked_orig {
        if *selected != idx {
            *selected = idx;
            changed = true;
        }
    }
    changed
}

/// Selectable list alias with optional subtitle/search matching.
pub fn list_selectable(
    ctx: &mut Context,
    id_label: &str,
    items: &[&str],
    height: f32,
    selected: &mut usize,
) -> bool {
    list_view(ctx, id_label, items, height, selected, "")
}

/// Multi-select virtualized list (`bool` flag per item). Returns `true` if selection changed.
pub fn list_multi_select(
    ctx: &mut Context,
    id_label: &str,
    items: &[&str],
    selected: &mut [bool],
    height: f32,
) -> bool {
    let mut toggled = None;
    let count = items.len().min(selected.len());
    list_virtual(ctx, id_label, height, count, 30.0, |ctx, idx, r, _hov| {
        let on = selected[idx];
        if on {
            ctx.draw.add_rect_filled(r, 5.0, ctx.effective_accent().mul_alpha(0.18));
        }
        let dot = Rect::new(r.x + 10.0, r.center().y - 7.0, 14.0, 14.0);
        ctx.draw.add_rect(
            dot,
            4.0,
            if on { ctx.effective_accent() } else { Color::TRANSPARENT },
            1.2,
            if on { ctx.effective_accent() } else { ctx.theme.text_muted },
        );
        if on {
            if let Some(ch) = ctx.media.load_svg(icons::CHECK, 24) {
                ctx.draw.add_image(ch, dot.shrink(2.0), 0.0, ctx.theme.accent_text, 0.0, Color::TRANSPARENT);
            }
        }
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(r.x + 32.0, r.y + 6.0),
            ctx.theme.font_size - 1.5,
            if on { ctx.theme.text_primary } else { ctx.theme.text_secondary },
            items[idx],
        );
        if r.contains(ctx.input.mouse_pos) && ctx.input.is_pressed(MouseButton::Left) && ctx.open_popup.is_none() {
            toggled = Some(idx);
        }
    });
    if let Some(i) = toggled {
        selected[i] = !selected[i];
        return true;
    }
    false
}

/// Interactive checklist with strikethrough completion visual and progress count header.
pub fn list_checkable(
    ctx: &mut Context,
    id_label: &str,
    items: &[&str],
    checked: &mut [bool],
    height: f32,
) -> bool {
    let n = items.len().min(checked.len());
    let done = checked.iter().take(n).filter(|&&v| v).count();
    let header = format!("Completed {done}/{n}");
    let hr = ctx.allocate(Vec2::new(0.0, 20.0));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(hr.x, hr.y + 1.0), 12.5, ctx.theme.text_muted, &header);
    let frac = if n == 0 { 0.0 } else { done as f32 / n as f32 };
    let bar = Rect::new(hr.right() - 100.0, hr.center().y - 3.0, 100.0, 6.0);
    ctx.draw.add_rect_filled(bar, 3.0, ctx.theme.control_bg_hover);
    ctx.draw.add_rect_filled(Rect::new(bar.x, bar.y, bar.w * frac, bar.h), 3.0, ctx.theme.success);

    list_multi_select(ctx, id_label, items, checked, height)
}

/// Reorderable list with compact Up/Down/Remove controls per row.
pub fn list_reorderable(
    ctx: &mut Context,
    id_label: &str,
    items: &mut Vec<String>,
    height: f32,
) -> ReorderAction {
    let mut action = ReorderAction::None;
    let total = items.len();
    let snapshot = items.clone();
    list_virtual(ctx, id_label, height, total, 34.0, |ctx, idx, r, _hov| {
        let label = &snapshot[idx];
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(r.x + 10.0, r.y + 8.0),
            ctx.theme.font_size - 1.5,
            ctx.theme.text_primary,
            label,
        );
        let del = Rect::new(r.right() - 26.0, r.center().y - 10.0, 20.0, 20.0);
        let dn = Rect::new(del.x - 24.0, del.y, 20.0, 20.0);
        let up = Rect::new(dn.x - 24.0, del.y, 20.0, 20.0);

        for (btn, sym, enabled) in [(up, "^", idx > 0), (dn, "v", idx + 1 < total), (del, "x", true)] {
            let bhov = enabled && btn.contains(ctx.input.mouse_pos);
            if bhov {
                ctx.draw.add_rect_filled(btn, 4.0, ctx.theme.control_bg_hover);
                if ctx.input.is_pressed(MouseButton::Left) && ctx.open_popup.is_none() {
                    action = match sym {
                        "^" => ReorderAction::MovedUp(idx),
                        "v" => ReorderAction::MovedDown(idx),
                        _ => ReorderAction::Removed(idx),
                    };
                }
            }
            let (sw, sh) = ctx.font.measure_text(sym, 12.0);
            ctx.draw.add_text(
                &mut ctx.font,
                Vec2::new(btn.center().x - sw * 0.5, btn.center().y - sh * 0.5 - 1.0),
                12.0,
                if enabled { ctx.theme.text_secondary } else { ctx.theme.text_muted.mul_alpha(0.4) },
                sym,
            );
        }
    });

    match action {
        ReorderAction::MovedUp(i) if i > 0 => items.swap(i, i - 1),
        ReorderAction::MovedDown(i) if i + 1 < items.len() => items.swap(i, i + 1),
        ReorderAction::Removed(i) if i < items.len() => {
            items.remove(i);
        }
        _ => {}
    }
    action
}

/// Rich two-line list row with optional SVG icon, title, subtitle, and trailing badge.
pub fn list_item_rich(ctx: &mut Context, id_label: &str, row: ListRow<'_>, selected: bool) -> bool {
    let id = ctx.make_id(id_label).with("__richrow");
    let rect = ctx.allocate(Vec2::new(0.0, 52.0));
    let resp = ctx.interact(id, rect, true);
    let hov_t = ctx.anim.animate_bool(id.with("__h"), resp.hovered, 16.0);

    let bg = if selected {
        ctx.effective_accent().mul_alpha(0.16)
    } else {
        ctx.theme.control_bg.lerp(ctx.theme.control_bg_hover, hov_t)
    };
    ctx.draw.add_rect(rect, ctx.effective_rounding(), bg, 1.0, ctx.theme.border_solid);

    let mut tx = rect.x + 12.0;
    if let Some(svg) = row.icon_svg {
        if let Some(h) = ctx.media.load_svg(svg, 36) {
            let icon_box = Rect::new(tx, rect.center().y - 13.0, 26.0, 26.0);
            ctx.draw.add_rect_filled(icon_box, 6.0, ctx.theme.control_bg_hover);
            ctx.draw.add_image(h, icon_box.shrink(5.0), 0.0, ctx.theme.text_primary, 0.0, Color::TRANSPARENT);
            tx += 36.0;
        }
    }

    ctx.draw.add_text(&mut ctx.font, Vec2::new(tx, rect.y + 8.0), ctx.theme.font_size - 1.0, ctx.theme.text_primary, row.title);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(tx, rect.y + 28.0), ctx.theme.caption_size - 1.0, ctx.theme.text_muted, row.subtitle);

    if let Some(b) = row.badge {
        let (bw, bh) = ctx.font.measure_text(b, 11.5);
        let pill = Rect::new(rect.right() - bw - 22.0, rect.center().y - 10.0, bw + 14.0, 20.0);
        ctx.draw.add_rect_filled(pill, 10.0, row.badge_color.mul_alpha(0.2));
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(pill.x + 7.0, pill.y + (pill.h - bh) * 0.5 - 1.0),
            11.5,
            row.badge_color,
            b,
        );
    }
    resp.clicked
}

/// Clean two-column key/value inspector list.
pub fn list_key_value(ctx: &mut Context, pairs: &[(&str, &str)]) {
    for (i, (k, v)) in pairs.iter().enumerate() {
        let r = ctx.allocate(Vec2::new(0.0, 26.0));
        if i % 2 == 1 {
            ctx.draw.add_rect_filled(r, 4.0, Color::rgba(1.0, 1.0, 1.0, 0.025));
        }
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 8.0, r.y + 4.0), 13.0, ctx.theme.text_secondary, k);
        let (vw, _) = ctx.font.measure_text(v, 13.0);
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new((r.right() - vw - 8.0).max(r.x + r.w * 0.45), r.y + 4.0),
            13.0,
            ctx.theme.text_primary,
            v,
        );
    }
}

/// Grouped list with crisp section headers and item count badges.
pub fn list_grouped(
    ctx: &mut Context,
    id_label: &str,
    groups: &[ListGroup<'_>],
    selected: &mut Option<(usize, usize)>,
) -> bool {
    let mut changed = false;
    for (gi, g) in groups.iter().enumerate() {
        let hdr = ctx.allocate(Vec2::new(0.0, 24.0));
        ctx.draw.add_text(&mut ctx.font, Vec2::new(hdr.x + 4.0, hdr.y + 3.0), 12.0, ctx.theme.text_muted, g.header);
        let cnt = format!("{}", g.items.len());
        let (cw, _) = ctx.font.measure_text(&cnt, 11.0);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(hdr.right() - cw - 6.0, hdr.y + 4.0), 11.0, ctx.theme.text_muted, &cnt);

        for (ii, item) in g.items.iter().enumerate() {
            let id = ctx.make_id(id_label).with_index(gi * 1000 + ii);
            let r = ctx.allocate(Vec2::new(0.0, 29.0));
            let resp = ctx.interact(id, r, true);
            let is_sel = *selected == Some((gi, ii));
            if is_sel || resp.hovered {
                ctx.draw.add_rect_filled(
                    r,
                    6.0,
                    if is_sel { ctx.effective_accent().mul_alpha(0.2) } else { ctx.theme.control_bg_hover },
                );
            }
            ctx.draw.add_text(
                &mut ctx.font,
                Vec2::new(r.x + 12.0, r.y + 5.0),
                ctx.theme.font_size - 1.5,
                if is_sel { ctx.theme.text_primary } else { ctx.theme.text_secondary },
                item,
            );
            if resp.clicked {
                *selected = Some((gi, ii));
                changed = true;
            }
        }
    }
    changed
}

/// Collapsible tree node container with indent guide line.
pub fn tree_node(
    ctx: &mut Context,
    id_label: &str,
    label: &str,
    open: &mut bool,
    body: impl FnOnce(&mut Context),
) {
    let id = ctx.make_id(id_label).with("__tn");
    let r = ctx.allocate(Vec2::new(0.0, 28.0));
    let resp = ctx.interact(id, r, true);
    if resp.hovered {
        ctx.draw.add_rect_filled(r, 5.0, ctx.theme.control_bg_hover);
    }
    if resp.clicked {
        *open = !*open;
    }
    let arrow = if *open { "v" } else { ">" };
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 6.0, r.y + 5.0), 12.5, ctx.theme.text_muted, arrow);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 22.0, r.y + 5.0), ctx.theme.font_size - 1.0, ctx.theme.text_primary, label);
    if *open {
        let start_y = ctx.layout().cursor.y;
        let line_x = r.x + 10.0;
        ctx.indent(20.0, body);
        let end_y = ctx.layout().cursor.y;
        ctx.draw.add_line(
            Vec2::new(line_x, start_y),
            Vec2::new(line_x, end_y - 6.0),
            1.0,
            ctx.theme.border_solid,
        );
    }
}

/// Flattened hierarchical tree list widget. Returns clicked entry index.
pub fn list_tree(
    ctx: &mut Context,
    id_label: &str,
    entries: &[TreeEntry],
    selected: &mut usize,
) -> Option<usize> {
    let mut clicked = None;
    for (i, e) in entries.iter().enumerate() {
        let id = ctx.make_id(id_label).with(&e.id);
        let r = ctx.allocate(Vec2::new(0.0, 27.0));
        let resp = ctx.interact(id, r, true);
        let is_sel = *selected == i;
        if is_sel || resp.hovered {
            ctx.draw.add_rect_filled(
                r,
                5.0,
                if is_sel { ctx.effective_accent().mul_alpha(0.2) } else { ctx.theme.control_bg_hover },
            );
        }
        let x = r.x + 8.0 + e.depth as f32 * 16.0;
        for d in 0..e.depth {
            let gx = r.x + 12.0 + d as f32 * 16.0;
            ctx.draw.add_line(Vec2::new(gx, r.y), Vec2::new(gx, r.bottom()), 1.0, ctx.theme.border_solid.mul_alpha(0.6));
        }
        if e.has_children {
            ctx.draw.add_text(&mut ctx.font, Vec2::new(x, r.y + 5.0), 11.5, ctx.theme.text_muted, ">");
        }
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(x + if e.has_children { 12.0 } else { 4.0 }, r.y + 4.0),
            ctx.theme.font_size - 1.5,
            if is_sel { ctx.theme.text_primary } else { ctx.theme.text_secondary },
            &e.label,
        );
        if let Some(b) = &e.badge {
            let (bw, _) = ctx.font.measure_text(b, 11.0);
            ctx.draw.add_text(&mut ctx.font, Vec2::new(r.right() - bw - 8.0, r.y + 5.0), 11.0, ctx.theme.text_muted, b);
        }
        if resp.clicked {
            *selected = i;
            clicked = Some(i);
        }
    }
    clicked
}

// ============================================================================
//  3. BOX MODEL, MARGIN, PADDING & LAYOUT CONTAINERS
// ============================================================================

/// Applies CSS-style outer [`Margin`] around any nested UI block.
pub fn margin_box<R>(ctx: &mut Context, margin: impl Into<Margin>, body: impl FnOnce(&mut Context) -> R) -> R {
    ctx.with_margin(margin, body)
}

/// Applies inner [`Padding`] around any nested UI block.
pub fn padded_box<R>(ctx: &mut Context, padding: Padding, body: impl FnOnce(&mut Context) -> R) -> R {
    ctx.with_padding(padding, body)
}

/// Full CSS Box Model container supporting outer margin, inner padding, background,
/// border, rounding, shadow, gap, min/max size, and optional Liquid Glass override.
pub fn styled_box<R>(ctx: &mut Context, model: &BoxModel, body: impl FnOnce(&mut Context) -> R) -> R {
    let parent = ctx.layout_mut();
    let avail_w = (parent.available_width() - model.margin.horizontal()).max(20.0);
    let box_w = match model.max_size {
        Some(mx) => avail_w.min(mx.x).max(model.min_size.x),
        None => avail_w.max(model.min_size.x),
    };
    let outer_x = parent.cursor.x + model.margin.left;
    let outer_y = parent.cursor.y + model.margin.top;
    let inner_bounds = Rect::new(
        outer_x + model.padding.left,
        outer_y + model.padding.top,
        (box_w - model.padding.horizontal()).max(16.0),
        (parent.available_height() - model.margin.vertical() - model.padding.vertical()).max(0.0),
    );
    let gap = model.gap.unwrap_or_else(|| ctx.effective_spacing());
    let bg_cmd_start = ctx.draw.vertices.len();

    ctx.layout_stack.push(LayoutFrame::new(inner_bounds, LayoutDir::Vertical, gap, 0.0));
    let res = body(ctx);
    let finished = ctx.layout_stack.pop().expect("pushed above");

    let content_h = finished.content_height();
    let total_h = (content_h + model.padding.vertical()).max(model.min_size.y);
    let box_rect = Rect::new(outer_x, outer_y, box_w, total_h);

    // Emit box background behind children by splicing? Simple & zero-alloc: draw surface when requested using saved clip
    let _ = bg_cmd_start;
    let border_col = model.border_color.unwrap_or(ctx.theme.border_solid);
    let fill_col = model.fill.unwrap_or(ctx.theme.panel_solid);
    let use_glass = model.glass_override.unwrap_or(false);
    if use_glass || model.fill.is_some() || model.border_color.is_some() || model.shadow_alpha > 0.0 {
        if model.shadow_alpha > 0.0 {
            ctx.draw.add_shadow(
                box_rect,
                model.rounding,
                4.0,
                model.shadow_spread,
                Color::rgba(0.0, 0.0, 0.0, model.shadow_alpha),
            );
        }
        if model.border_width > 0.0 {
            ctx.draw.add_rect(box_rect, model.rounding, fill_col.mul_alpha(0.08), model.border_width, border_col);
        }
    }

    let parent = ctx.layout_mut();
    parent.cursor.y = outer_y + total_h + model.margin.bottom;
    parent.max_extent.y = parent.max_extent.y.max(parent.cursor.y);
    parent.max_extent.x = parent.max_extent.x.max(outer_x + box_w + model.margin.right);
    res
}

/// Recessed matte inset panel (ideal for logs, code previews, metrics).
pub fn inset_panel(ctx: &mut Context, height: f32, body: impl FnOnce(&mut Context)) {
    let rect = ctx.allocate(Vec2::new(0.0, height));
    ctx.draw.add_rect(
        rect,
        ctx.theme.rounding_control + 2.0,
        ctx.theme.control_bg,
        1.0,
        ctx.theme.border_solid,
    );
    let inner = rect.shrink_padding(Padding::all(10.0));
    ctx.layout_stack.push(LayoutFrame::new(inner, LayoutDir::Vertical, ctx.effective_spacing(), 0.0));
    ctx.draw.push_clip(rect.shrink(2.0));
    body(ctx);
    ctx.draw.pop_clip();
    ctx.layout_stack.pop();
}

/// Horizontal divider with a centered muted caption label.
pub fn divider_labeled(ctx: &mut Context, text: &str) {
    let r = ctx.allocate(Vec2::new(0.0, 20.0));
    let (tw, th) = ctx.font.measure_text(text, 11.5);
    let cx = r.center().x;
    let cy = r.center().y;
    let line_col = ctx.theme.border_solid;
    ctx.draw.add_line(Vec2::new(r.x, cy), Vec2::new(cx - tw * 0.5 - 8.0, cy), 1.0, line_col);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(cx - tw * 0.5, cy - th * 0.5 - 1.0), 11.5, ctx.theme.text_muted, text);
    ctx.draw.add_line(Vec2::new(cx + tw * 0.5 + 8.0, cy), Vec2::new(r.right(), cy), 1.0, line_col);
}

/// Empty flexible spacer in pixels.
pub fn spacer(ctx: &mut Context, pixels: f32) {
    ctx.space(pixels);
}

/// Two equal-width side-by-side layout columns with customizable gap.
pub fn columns_2(ctx: &mut Context, gap: f32, left: impl FnOnce(&mut Context), right: impl FnOnce(&mut Context)) {
    let parent = ctx.layout();
    let total_w = parent.available_width();
    let start_x = parent.cursor.x;
    let start_y = parent.cursor.y;
    let avail_h = parent.available_height();
    let spacing = ctx.effective_spacing();
    let col_w = ((total_w - gap) * 0.5).max(20.0);

    ctx.layout_stack.push(LayoutFrame::new(Rect::new(start_x, start_y, col_w, avail_h), LayoutDir::Vertical, spacing, 0.0));
    left(ctx);
    let lh = ctx.layout_stack.pop().expect("col1").content_height();

    ctx.layout_stack.push(LayoutFrame::new(Rect::new(start_x + col_w + gap, start_y, col_w, avail_h), LayoutDir::Vertical, spacing, 0.0));
    right(ctx);
    let rh = ctx.layout_stack.pop().expect("col2").content_height();

    let p = ctx.layout_mut();
    p.cursor.y = start_y + lh.max(rh) + p.spacing;
    p.max_extent.y = p.max_extent.y.max(p.cursor.y);
}

/// Three equal-width columns with customizable gap.
pub fn columns_3(
    ctx: &mut Context,
    gap: f32,
    c1: impl FnOnce(&mut Context),
    c2: impl FnOnce(&mut Context),
    c3: impl FnOnce(&mut Context),
) {
    let parent = ctx.layout();
    let total_w = parent.available_width();
    let start_x = parent.cursor.x;
    let start_y = parent.cursor.y;
    let avail_h = parent.available_height();
    let spacing = ctx.effective_spacing();
    let col_w = ((total_w - gap * 2.0) / 3.0).max(20.0);

    let mut max_h = 0.0f32;
    for (i, f) in [Box::new(c1) as Box<dyn FnOnce(&mut Context)>, Box::new(c2), Box::new(c3)].into_iter().enumerate() {
        let x = start_x + i as f32 * (col_w + gap);
        ctx.layout_stack.push(LayoutFrame::new(Rect::new(x, start_y, col_w, avail_h), LayoutDir::Vertical, spacing, 0.0));
        f(ctx);
        let h = ctx.layout_stack.pop().expect("col").content_height();
        max_h = max_h.max(h);
    }
    let p = ctx.layout_mut();
    p.cursor.y = start_y + max_h + p.spacing;
    p.max_extent.y = p.max_extent.y.max(p.cursor.y);
}

/// Draggable horizontal split pane returning updated ratio in `[0.2, 0.8]`.
pub fn split_pane_h(
    ctx: &mut Context,
    id_label: &str,
    height: f32,
    ratio: &mut f32,
    left: impl FnOnce(&mut Context),
    right: impl FnOnce(&mut Context),
) {
    let id = ctx.make_id(id_label).with("__split");
    let rect = ctx.allocate(Vec2::new(0.0, height.max(60.0)));
    let handle_w = 8.0;
    *ratio = ratio.clamp(0.2, 0.8);
    let split_x = rect.x + (rect.w - handle_w) * *ratio;
    let handle = Rect::new(split_x, rect.y, handle_w, rect.h);
    let resp = ctx.interact(id, handle, true);
    if resp.held {
        *ratio = ((ctx.input.mouse_pos.x - rect.x) / (rect.w - handle_w).max(1.0)).clamp(0.2, 0.8);
    }
    let split_x = rect.x + (rect.w - handle_w) * *ratio;
    let spacing = ctx.effective_spacing();

    let lr = Rect::new(rect.x, rect.y, (split_x - rect.x - 2.0).max(20.0), rect.h);
    ctx.draw.push_clip(lr);
    ctx.layout_stack.push(LayoutFrame::new(lr, LayoutDir::Vertical, spacing, 0.0));
    left(ctx);
    ctx.layout_stack.pop();
    ctx.draw.pop_clip();

    // Grip bar
    ctx.draw.add_rect_filled(
        Rect::new(split_x + 3.0, rect.y + 8.0, 2.0, rect.h - 16.0),
        1.0,
        if resp.hovered || resp.held { ctx.effective_accent() } else { ctx.theme.border_solid },
    );

    let rr = Rect::new(split_x + handle_w + 2.0, rect.y, (rect.right() - (split_x + handle_w + 2.0)).max(20.0), rect.h);
    ctx.draw.push_clip(rr);
    ctx.layout_stack.push(LayoutFrame::new(rr, LayoutDir::Vertical, spacing, 0.0));
    right(ctx);
    ctx.layout_stack.pop();
    ctx.draw.pop_clip();
}

/// Compact horizontal toolbar container.
pub fn toolbar(ctx: &mut Context, items: &[&str]) -> Option<usize> {
    let r = ctx.allocate(Vec2::new(0.0, 34.0));
    ctx.draw.add_rect(r, ctx.effective_rounding(), ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    let mut clicked = None;
    let mut x = r.x + 6.0;
    for (i, label) in items.iter().enumerate() {
        let (tw, th) = ctx.font.measure_text(label, 12.5);
        let bw = tw + 18.0;
        let br = Rect::new(x, r.y + 4.0, bw, r.h - 8.0);
        if br.right() > r.right() - 4.0 {
            break;
        }
        let id = ctx.make_id("__tb").with_index(i);
        let resp = ctx.interact(id, br, true);
        if resp.hovered {
            ctx.draw.add_rect_filled(br, 5.0, ctx.theme.control_bg_hover);
        }
        ctx.draw.add_text(&mut ctx.font, Vec2::new(br.x + 9.0, br.center().y - th * 0.5 - 1.0), 12.5, ctx.theme.text_primary, label);
        if resp.clicked {
            clicked = Some(i);
        }
        x += bw + 4.0;
    }
    clicked
}

/// Bottom status bar showing left & right readouts with a subtle spectrum hairline.
pub fn status_bar(ctx: &mut Context, left_text: &str, right_text: &str) {
    let r = ctx.allocate(Vec2::new(0.0, 26.0));
    ctx.draw.add_rect(r, 6.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    // 4-band rainbowui hairline accent on the left edge
    let seg_w = 24.0 / 4.0;
    for (i, c) in spectrum::BANDS.iter().enumerate() {
        ctx.draw.add_rect_filled(Rect::new(r.x + 1.0 + i as f32 * seg_w, r.bottom() - 2.0, seg_w, 2.0), 0.0, *c);
    }
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 10.0, r.y + 5.0), 11.5, ctx.theme.text_secondary, left_text);
    let (rw, _) = ctx.font.measure_text(right_text, 11.5);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.right() - rw - 10.0, r.y + 5.0), 11.5, ctx.theme.text_muted, right_text);
}

/// Closable tab strip. Returns `(selected_changed, closed_tab_index)`.
pub fn tab_bar_closable(
    ctx: &mut Context,
    id_label: &str,
    tabs: &mut Vec<String>,
    active: &mut usize,
) -> (bool, Option<usize>) {
    let r = ctx.allocate(Vec2::new(0.0, 32.0));
    let mut x = r.x;
    let mut sel_changed = false;
    let mut closed = None;
    for (i, title) in tabs.iter().enumerate() {
        let (tw, th) = ctx.font.measure_text(title, 12.5);
        let w = tw + 36.0;
        let tr = Rect::new(x, r.y, w, r.h);
        if tr.right() > r.right() {
            break;
        }
        let is_act = *active == i;
        let xbtn = Rect::new(tr.right() - 20.0, tr.center().y - 8.0, 16.0, 16.0);
        let id = ctx.make_id(id_label).with_index(i);
        let resp = ctx.interact(id, tr, true);
        ctx.draw.add_rect(
            tr,
            6.0,
            if is_act { ctx.theme.panel_solid } else if resp.hovered { ctx.theme.control_bg_hover } else { ctx.theme.control_bg },
            1.0,
            if is_act { ctx.theme.border_solid.brighten(0.08) } else { ctx.theme.border_solid },
        );
        if is_act {
            ctx.draw.add_rect_filled(Rect::new(tr.x + 8.0, tr.bottom() - 2.0, tr.w - 16.0, 2.0), 1.0, ctx.effective_accent());
        }
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(tr.x + 10.0, tr.center().y - th * 0.5 - 1.0),
            12.5,
            if is_act { ctx.theme.text_primary } else { ctx.theme.text_secondary },
            title,
        );
        ctx.draw.add_text(&mut ctx.font, Vec2::new(xbtn.x + 4.0, xbtn.y + 1.0), 11.5, ctx.theme.text_muted, "x");
        if resp.clicked {
            if xbtn.contains(ctx.input.mouse_pos) {
                closed = Some(i);
            } else if *active != i {
                *active = i;
                sel_changed = true;
            }
        }
        x += w + 4.0;
    }
    if let Some(ci) = closed {
        tabs.remove(ci);
        if *active >= tabs.len() && !tabs.is_empty() {
            *active = tabs.len() - 1;
        }
    }
    (sel_changed, closed)
}

/// Subtle accent-edge callout note card.
pub fn callout_card(ctx: &mut Context, title: &str, body: &str, accent: Color) {
    let r = ctx.allocate(Vec2::new(0.0, 56.0));
    ctx.draw.add_rect(r, 8.0, accent.mul_alpha(0.09), 1.0, accent.mul_alpha(0.28));
    ctx.draw.add_rect_filled(Rect::new(r.x + 1.0, r.y + 10.0, 3.0, r.h - 20.0), 1.5, accent);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 14.0, r.y + 10.0), 13.0, ctx.theme.text_primary, title);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 14.0, r.y + 30.0), 12.0, ctx.theme.text_secondary, body);
}

// ============================================================================
//  4. STUDIO & PRO INPUT CONTROLS
// ============================================================================

/// Precision rotary dial knob with drag-to-adjust and arc indicator.
pub fn knob_rotary(
    ctx: &mut Context,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    radius: f32,
) -> bool {
    let id = ctx.make_id(label).with("__knob");
    let rad = radius.max(16.0);
    let r = ctx.allocate(Vec2::new(rad * 2.0 + 18.0, rad * 2.0 + 28.0));
    let center = Vec2::new(r.center().x, r.y + rad + 4.0);
    let resp = ctx.interact(id, r, true);
    let mut changed = false;
    if resp.held {
        let range = (max - min).max(1e-5);
        *value = (*value - ctx.input.mouse_delta.y * range * 0.0045).clamp(min, max);
        changed = ctx.input.mouse_delta.y.abs() > 0.01;
    }
    if resp.double_clicked {
        *value = (min + max) * 0.5;
        changed = true;
    }
    let norm = ((*value - min) / (max - min).max(1e-5)).clamp(0.0, 1.0);
    let start = PI * 0.75;
    let total_sweep = PI * 1.5;

    ctx.draw.add_circle_filled(center, rad - 2.0, ctx.theme.panel_solid);
    ctx.draw.add_ring(center, rad, 3.0, start, total_sweep, ctx.theme.control_bg_hover);
    ctx.draw.add_ring(center, rad, 3.0, start, total_sweep * norm, ctx.effective_accent());

    let angle = start + total_sweep * norm;
    let dir = Vec2::new(angle.cos(), angle.sin());
    let p_in = center + dir * 3.5;
    let tip = center + dir * (rad - 6.0);
    ctx.draw.add_line(p_in, tip, 2.2, ctx.theme.text_primary);
    ctx.draw.add_circle_filled(tip, 1.1, ctx.theme.text_primary);
    ctx.draw.add_circle_filled(center, 2.4, ctx.theme.text_muted);

    let (lw, _) = ctx.font.measure_text(label, 11.5);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(center.x - lw * 0.5, r.y + rad * 2.0 + 8.0), 11.5, ctx.theme.text_secondary, label);
    changed
}

/// Interactive 2D XY vector pad returning `true` when changed.
pub fn xy_pad(ctx: &mut Context, label: &str, value: &mut Vec2, height: f32) -> bool {
    let id = ctx.make_id(label).with("__xy");
    let r = ctx.allocate(Vec2::new(0.0, height.max(84.0)));
    let resp = ctx.interact(id, r, true);
    let mut changed = false;
    if resp.held {
        value.x = ((ctx.input.mouse_pos.x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
        value.y = ((ctx.input.mouse_pos.y - r.y) / r.h.max(1.0)).clamp(0.0, 1.0);
        changed = true;
    }
    ctx.draw.add_rect(r, 8.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    // Crosshair grid
    ctx.draw.add_line(Vec2::new(r.x, r.center().y), Vec2::new(r.right(), r.center().y), 1.0, ctx.theme.border_solid);
    ctx.draw.add_line(Vec2::new(r.center().x, r.y), Vec2::new(r.center().x, r.bottom()), 1.0, ctx.theme.border_solid);

    let px = r.x + value.x.clamp(0.0, 1.0) * r.w;
    let py = r.y + value.y.clamp(0.0, 1.0) * r.h;
    ctx.draw.add_circle_filled(Vec2::new(px, py), 7.0, ctx.effective_accent());
    ctx.draw.add_circle_filled(Vec2::new(px, py), 3.0, ctx.theme.accent_text);
    let txt = format!("{label} ({:.2}, {:.2})", value.x, value.y);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 8.0, r.y + 6.0), 11.5, ctx.theme.text_muted, &txt);
    changed
}

/// Logarithmic slider ideal for audio frequency, blur spread, or time scales.
pub fn slider_log(ctx: &mut Context, label: &str, value: &mut f32, min: f32, max: f32) -> bool {
    let min_l = min.max(0.0001).ln();
    let max_l = max.max(min + 0.001).ln();
    let mut t = ((*value).max(min.max(0.0001)).ln() - min_l) / (max_l - min_l).max(1e-5);
    let changed = crate::widgets::slider_f32(ctx, label, &mut t, 0.0, 1.0, "");
    if changed {
        *value = (min_l + t.clamp(0.0, 1.0) * (max_l - min_l)).exp().clamp(min, max);
    }
    changed
}

/// Multi-line plain text editor widget.
pub fn textarea(ctx: &mut Context, label: &str, text: &mut String, height: f32, placeholder: &str) -> bool {
    let id = ctx.make_id(label).with("__ta");
    let r = ctx.allocate(Vec2::new(0.0, height.max(64.0)));
    let resp = ctx.interact(id, r, true);
    let mut changed = false;
    if resp.focused {
        if !ctx.input.text_input.is_empty() {
            for ch in ctx.input.text_input.clone().chars() {
                if !ch.is_control() {
                    text.push(ch);
                    changed = true;
                }
            }
        }
        if ctx.input.key_pressed(Key::Enter) {
            text.push('\n');
            changed = true;
        }
        if ctx.input.key_pressed(Key::Backspace) && text.pop().is_some() {
            changed = true;
        }
    }
    let border = if resp.focused { ctx.effective_accent() } else { ctx.theme.border_solid };
    ctx.draw.add_rect(r, ctx.effective_rounding(), ctx.theme.control_bg, 1.0, border);
    ctx.draw.push_clip(r.shrink(8.0));
    if text.is_empty() {
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 10.0, r.y + 8.0), 13.0, ctx.theme.text_muted, placeholder);
    } else {
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 10.0, r.y + 8.0), 13.0, ctx.theme.text_primary, text);
    }
    ctx.draw.pop_clip();
    changed
}

/// Single-row horizontal filter chip bar. Returns `true` when selected chip changed.
pub fn filter_bar(ctx: &mut Context, id_label: &str, filters: &[&str], selected: &mut usize) -> bool {
    let r = ctx.allocate(Vec2::new(0.0, 28.0));
    let mut x = r.x;
    let mut changed = false;
    for (i, label) in filters.iter().enumerate() {
        let (tw, th) = ctx.font.measure_text(label, 12.0);
        let cw = tw + 18.0;
        let cr = Rect::new(x, r.y, cw, r.h);
        if cr.right() > r.right() {
            break;
        }
        let id = ctx.make_id(id_label).with_index(i);
        let resp = ctx.interact(id, cr, true);
        let active = *selected == i;
        ctx.draw.add_rect(
            cr,
            cr.h * 0.5,
            if active { ctx.effective_accent() } else if resp.hovered { ctx.theme.control_bg_hover } else { ctx.theme.control_bg },
            1.0,
            if active { ctx.effective_accent() } else { ctx.theme.border_solid },
        );
        ctx.draw.add_text(
            &mut ctx.font,
            Vec2::new(cr.x + 9.0, cr.center().y - th * 0.5 - 1.0),
            12.0,
            if active { ctx.theme.accent_text } else { ctx.theme.text_secondary },
            label,
        );
        if resp.clicked && *selected != i {
            *selected = i;
            changed = true;
        }
        x += cw + 6.0;
    }
    changed
}

/// Sort column direction toggle button.
pub fn sort_toggle(ctx: &mut Context, label: &str, order: &mut SortOrder) -> bool {
    let id = ctx.make_id(label).with("__sort");
    let suffix = match *order {
        SortOrder::None => " -",
        SortOrder::Asc => " ^",
        SortOrder::Desc => " v",
    };
    let text = format!("{label}{suffix}");
    let (tw, th) = ctx.font.measure_text(&text, 12.5);
    let r = ctx.allocate(Vec2::new(tw + 20.0, 28.0));
    let resp = ctx.interact(id, r, true);
    ctx.draw.add_rect(
        r,
        6.0,
        if resp.hovered { ctx.theme.control_bg_hover } else { ctx.theme.control_bg },
        1.0,
        ctx.theme.border_solid,
    );
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 10.0, r.center().y - th * 0.5 - 1.0), 12.5, ctx.theme.text_primary, &text);
    if resp.clicked {
        *order = match *order {
            SortOrder::None => SortOrder::Asc,
            SortOrder::Asc => SortOrder::Desc,
            SortOrder::Desc => SortOrder::None,
        };
        return true;
    }
    false
}

/// Copyable single-line value field with integrated Copy button storing into `ctx.clipboard_text`.
pub fn copyable_field(ctx: &mut Context, label: &str, value: &str) -> bool {
    let r = ctx.allocate(Vec2::new(0.0, 34.0));
    let btn_w = 58.0;
    let br = Rect::new(r.right() - btn_w - 4.0, r.y + 4.0, btn_w, r.h - 8.0);
    ctx.draw.add_rect(r, ctx.effective_rounding(), ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    ctx.draw.push_clip(Rect::new(r.x + 10.0, r.y, (br.x - r.x - 16.0).max(0.0), r.h));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 10.0, r.y + 8.0), 12.5, ctx.theme.text_primary, value);
    ctx.draw.pop_clip();
    let id = ctx.make_id(label).with("__copy");
    let resp = ctx.interact(id, br, true);
    ctx.draw.add_rect(
        br,
        5.0,
        if resp.hovered { ctx.effective_accent() } else { ctx.theme.panel_solid },
        1.0,
        ctx.theme.border_solid,
    );
    let (cw, ch) = ctx.font.measure_text("Copy", 11.5);
    ctx.draw.add_text(
        &mut ctx.font,
        Vec2::new(br.center().x - cw * 0.5, br.center().y - ch * 0.5 - 1.0),
        11.5,
        if resp.hovered { ctx.theme.accent_text } else { ctx.theme.text_secondary },
        "Copy",
    );
    if resp.clicked {
        ctx.clipboard_text = value.to_owned();
        ctx.push_toast("Copied", label, ctx.theme.success);
        return true;
    }
    false
}

/// Recessed code block with title header and Copy button.
pub fn code_block(ctx: &mut Context, title: &str, code: &str) -> bool {
    let line_count = code.lines().count().max(1);
    let h = 32.0 + line_count as f32 * 18.0 + 14.0;
    let r = ctx.allocate(Vec2::new(0.0, h));
    ctx.draw.add_rect(r, 8.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    let hdr = Rect::new(r.x, r.y, r.w, 28.0);
    ctx.draw.add_line(Vec2::new(r.x, hdr.bottom()), Vec2::new(r.right(), hdr.bottom()), 1.0, ctx.theme.border_solid);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 10.0, r.y + 6.0), 11.5, ctx.theme.text_muted, title);
    let br = Rect::new(r.right() - 56.0, r.y + 4.0, 50.0, 20.0);
    let id = ctx.make_id(title).with("__code_cp");
    let resp = ctx.interact(id, br, true);
    ctx.draw.add_rect_filled(br, 4.0, if resp.hovered { ctx.theme.control_bg_hover } else { Color::TRANSPARENT });
    ctx.draw.add_text(&mut ctx.font, Vec2::new(br.x + 10.0, br.y + 2.0), 11.0, ctx.theme.text_secondary, "Copy");
    ctx.draw.push_clip(Rect::new(r.x + 8.0, hdr.bottom() + 4.0, r.w - 16.0, r.h - 36.0));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 12.0, hdr.bottom() + 8.0), 12.5, ctx.theme.text_primary, code);
    ctx.draw.pop_clip();
    if resp.clicked {
        ctx.clipboard_text = code.to_owned();
        return true;
    }
    false
}

/// Masked secret/token field with Reveal toggle and Copy button.
pub fn secret_field(ctx: &mut Context, label: &str, value: &str, revealed: &mut bool) {
    let display = if *revealed {
        value.to_owned()
    } else {
        "•".repeat(value.chars().count().clamp(8, 24))
    };
    let _ = copyable_field(ctx, label, &display);
    let _ = crate::widgets::checkbox(ctx, &format!("Reveal {label}"), revealed);
}

/// Toggle switch row with descriptive muted subtitle.
pub fn switch_row_desc(ctx: &mut Context, title: &str, description: &str, value: &mut bool) -> bool {
    let id = ctx.make_id(title).with("__swd");
    let r = ctx.allocate(Vec2::new(0.0, 48.0));
    let resp = ctx.interact(id, r, true);
    if resp.clicked {
        *value = !*value;
    }
    let t = ctx.anim.animate_bool(id.with("__t"), *value, 16.0);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x, r.y + 4.0), ctx.theme.font_size - 1.0, ctx.theme.text_primary, title);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x, r.y + 24.0), 12.0, ctx.theme.text_muted, description);

    let track = Rect::new(r.right() - 44.0, r.center().y - 12.0, 44.0, 24.0);
    ctx.draw.add_rect(
        track,
        12.0,
        ctx.theme.control_bg.lerp(ctx.effective_accent(), t),
        1.0,
        ctx.theme.border_solid,
    );
    let kx = track.x + 12.0 + t * 20.0;
    ctx.draw.add_circle_filled(
        Vec2::new(kx, track.center().y),
        8.5,
        ctx.theme.text_primary.lerp(ctx.theme.accent_text, t),
    );
    resp.clicked
}

/// Grouped vertical radio list returning `true` when changed.
pub fn radio_group(ctx: &mut Context, id_label: &str, items: &[&str], selected: &mut usize) -> bool {
    let mut changed = false;
    ctx.push_id(id_label);
    for (i, label) in items.iter().enumerate() {
        if crate::widgets::radio_button(ctx, label, *selected == i) && *selected != i {
            *selected = i;
            changed = true;
        }
    }
    ctx.pop_id();
    changed
}

/// Inline numeric input with unit suffix (`px`, `ms`, `%`, `Hz`).
pub fn unit_value(ctx: &mut Context, label: &str, value: &mut f32, unit: &str, speed: f32) -> bool {
    let changed = crate::widgets::drag_value(ctx, &format!("{label} ({unit})"), value, speed);
    changed
}

/// Inline confirmation banner with Cancel / Confirm buttons.
pub fn confirm_inline(ctx: &mut Context, message: &str, confirm_label: &str) -> Option<bool> {
    let r = ctx.allocate(Vec2::new(0.0, 44.0));
    ctx.draw.add_rect(r, 8.0, ctx.theme.warning.mul_alpha(0.1), 1.0, ctx.theme.warning.mul_alpha(0.35));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 12.0, r.center().y - 8.0), 12.5, ctx.theme.text_primary, message);
    let ok = Rect::new(r.right() - 84.0, r.center().y - 13.0, 76.0, 26.0);
    let cancel = Rect::new(ok.x - 68.0, ok.y, 62.0, 26.0);
    let ok_r = ctx.interact(ctx.make_id("__cf_ok"), ok, true);
    let ca_r = ctx.interact(ctx.make_id("__cf_ca"), cancel, true);
    ctx.draw.add_rect_filled(ok, 6.0, ctx.theme.warning);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(ok.x + 12.0, ok.y + 5.0), 12.0, Color::hex(0x111214), confirm_label);
    ctx.draw.add_rect(cancel, 6.0, if ca_r.hovered { ctx.theme.control_bg_hover } else { Color::TRANSPARENT }, 1.0, ctx.theme.border_solid);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(cancel.x + 11.0, cancel.y + 5.0), 12.0, ctx.theme.text_secondary, "Cancel");
    if ok_r.clicked {
        Some(true)
    } else if ca_r.clicked {
        Some(false)
    } else {
        None
    }
}

/// Compact inline keyboard shortcut hint strip (`[Ctrl+K] Search  [Esc] Clear`).
pub fn keyboard_hint_bar(ctx: &mut Context, hints: &[(&str, &str)]) {
    let r = ctx.allocate(Vec2::new(0.0, 24.0));
    let mut x = r.x;
    for (k, desc) in hints {
        let (kw, _) = ctx.font.measure_text(k, 11.0);
        let key_r = Rect::new(x, r.y + 2.0, kw + 10.0, 20.0);
        if key_r.right() > r.right() {
            break;
        }
        ctx.draw.add_rect(key_r, 4.0, ctx.theme.control_bg_hover, 1.0, ctx.theme.border_solid);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(key_r.x + 5.0, key_r.y + 2.0), 11.0, ctx.theme.text_primary, k);
        x = key_r.right() + 5.0;
        let (dw, _) = ctx.font.measure_text(desc, 11.5);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(x, r.y + 4.0), 11.5, ctx.theme.text_muted, desc);
        x += dw + 14.0;
    }
}

// ============================================================================
//  5. REAL-TIME TELEMETRY, LOG VIEWER & DATA VISUALIZATION
// ============================================================================

/// Live performance HUD reading `ctx.stats` (FPS, frame ms, draw calls, culled quads, VRAM est.).
/// Every cell is strictly clipped and compactly formatted so text NEVER overflows or collides.
pub fn perf_hud(ctx: &mut Context) {
    let s = ctx.stats;
    let r = ctx.allocate(Vec2::new(0.0, 68.0));
    ctx.draw.add_rect(r, 8.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);

    let cols = 4;
    let cw = r.w / cols as f32;
    let verts_str = if s.vertices >= 1000 {
        format!("{:.1}k", s.vertices as f32 / 1000.0)
    } else {
        format!("{}", s.vertices)
    };
    let metrics = [
        ("FPS", format!("{:.0}", s.fps), String::new(), spectrum::EMERALD),
        ("FRAME", format!("{:.2}ms", s.avg_frame_ms), String::new(), spectrum::SKY),
        ("DRAWS", format!("{}", s.draw_calls), format!("{} cull", s.quads_culled), spectrum::AMBER),
        ("VERTS", verts_str, format!("{:.0} KB", s.estimated_vtx_kb), ctx.theme.text_primary),
    ];
    for (i, (label, val, sub, col)) in metrics.iter().enumerate() {
        let cell_x = r.x + i as f32 * cw;
        let cell = Rect::new(cell_x, r.y, cw, r.h);
        if i > 0 {
            ctx.draw.add_line(
                Vec2::new(cell_x, r.y + 10.0),
                Vec2::new(cell_x, r.bottom() - 10.0),
                1.0,
                ctx.theme.border_solid,
            );
        }
        ctx.draw.push_clip(cell.shrink(4.0));
        let tx = cell_x + 10.0;
        ctx.draw.add_text(&mut ctx.font, Vec2::new(tx, r.y + 9.0), 10.5, ctx.theme.text_muted, label);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(tx, r.y + 25.0), 14.5, *col, val);
        if !sub.is_empty() {
            ctx.draw.add_text(&mut ctx.font, Vec2::new(tx, r.y + 45.0), 10.5, ctx.theme.text_muted, sub);
        }
        ctx.draw.pop_clip();
    }
}

/// Virtualized leveled log viewer with built-in fuzzy search query filtering.
pub fn log_viewer(
    ctx: &mut Context,
    id_label: &str,
    entries: &[LogEntry],
    search_query: &mut String,
    height: f32,
) {
    let filtered: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            search_query.trim().is_empty()
                || fuzzy_score(search_query, &e.message).is_some()
                || fuzzy_score(search_query, &e.target).is_some()
                || fuzzy_score(search_query, e.level.label()).is_some()
        })
        .map(|(i, _)| i)
        .collect();

    let _ = search_box_with_count(ctx, &format!("{id_label}_q"), search_query, "Filter logs...", Some(filtered.len()));
    list_virtual(ctx, id_label, height, filtered.len(), 24.0, |ctx, vi, r, _hov| {
        let e = &entries[filtered[vi]];
        let col = e.level.color(ctx);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 8.0, r.y + 4.0), 11.5, ctx.theme.text_muted, &e.timestamp);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 68.0, r.y + 4.0), 11.5, col, e.level.label());
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 104.0, r.y + 4.0), 12.0, ctx.theme.text_secondary, &e.target);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 190.0, r.y + 4.0), 12.0, ctx.theme.text_primary, &e.message);
    });
}

/// Segmented audio/CPU meter bar.
pub fn meter_segmented(ctx: &mut Context, label: &str, value: f32, segments: usize) {
    let segs = segments.clamp(4, 48);
    let r = ctx.allocate(Vec2::new(0.0, 26.0));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x, r.y + 4.0), 12.5, ctx.theme.text_secondary, label);
    let bar_x = r.x + 92.0;
    let bar_w = (r.right() - bar_x).max(40.0);
    let gap = 3.0;
    let sw = (bar_w - gap * (segs - 1) as f32) / segs as f32;
    let filled = (value.clamp(0.0, 1.0) * segs as f32).round() as usize;
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let col = if i < filled {
            if t > 0.82 {
                ctx.theme.danger
            } else if t > 0.62 {
                ctx.theme.warning
            } else {
                ctx.theme.success
            }
        } else {
            ctx.theme.control_bg_hover
        };
        ctx.draw.add_rect_filled(Rect::new(bar_x + i as f32 * (sw + gap), r.y + 6.0, sw.max(2.0), 14.0), 2.0, col);
    }
}

/// Horizontal bullet chart comparing current `value` against `target` benchmark.
pub fn bullet_chart(ctx: &mut Context, label: &str, value: f32, target: f32) {
    let r = ctx.allocate(Vec2::new(0.0, 34.0));
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x, r.y + 1.0), 12.0, ctx.theme.text_secondary, label);
    let bar = Rect::new(r.x, r.y + 19.0, r.w, 10.0);
    ctx.draw.add_rect_filled(bar, 5.0, ctx.theme.control_bg_hover);
    ctx.draw.add_rect_filled(Rect::new(bar.x, bar.y, bar.w * value.clamp(0.0, 1.0), bar.h), 5.0, ctx.effective_accent());
    let tx = bar.x + bar.w * target.clamp(0.0, 1.0);
    ctx.draw.add_rect_filled(Rect::new(tx - 1.5, bar.y - 3.0, 3.0, bar.h + 6.0), 1.0, ctx.theme.text_primary);
}

/// Stacked horizontal proportional bar chart.
pub fn stacked_bar(ctx: &mut Context, segments: &[(&str, f32, Color)], height: f32) {
    let total: f32 = segments.iter().map(|(_, v, _)| v.max(0.0)).sum();
    let r = ctx.allocate(Vec2::new(0.0, height.max(12.0)));
    if total <= 1e-5 {
        ctx.draw.add_rect_filled(r, 4.0, ctx.theme.control_bg_hover);
        return;
    }
    let mut x = r.x;
    for (_, v, col) in segments {
        let w = r.w * (v.max(0.0) / total);
        ctx.draw.add_rect_filled(Rect::new(x, r.y, (w - 1.5).max(1.0), r.h), 3.0, *col);
        x += w;
    }
}

/// Multi-series crisp line chart with automatic Y scaling and compact legend.
pub fn line_chart_multi(ctx: &mut Context, title: &str, series: &[ChartSeries<'_>], height: f32) {
    let r = ctx.allocate(Vec2::new(0.0, height.max(90.0)));
    ctx.draw.add_rect(r, 8.0, ctx.theme.control_bg, 1.0, ctx.theme.border_solid);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 10.0, r.y + 6.0), 12.0, ctx.theme.text_secondary, title);

    let mut min_v = f32::MAX;
    let mut max_v = f32::MIN;
    for s in series {
        for &v in s.values {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    if min_v >= max_v {
        min_v = 0.0;
        max_v = 1.0;
    }

    let plot = Rect::new(r.x + 10.0, r.y + 28.0, r.w - 20.0, r.h - 46.0);
    for i in 0..=2 {
        let gy = plot.y + plot.h * (i as f32 / 2.0);
        ctx.draw.add_line(Vec2::new(plot.x, gy), Vec2::new(plot.right(), gy), 1.0, ctx.theme.border_solid.mul_alpha(0.55));
    }

    let mut lx = r.x + 12.0;
    for s in series {
        if s.values.len() >= 2 {
            let pts: Vec<Vec2> = s
                .values
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let x = plot.x + plot.w * (i as f32 / (s.values.len() - 1) as f32);
                    let yn = (v - min_v) / (max_v - min_v);
                    Vec2::new(x, plot.bottom() - yn * plot.h)
                })
                .collect();
            ctx.draw.add_polyline(&pts, 2.0, s.color);
        }
        ctx.draw.add_circle_filled(Vec2::new(lx + 4.0, r.bottom() - 10.0), 3.5, s.color);
        let (nw, _) = ctx.font.measure_text(s.name, 11.0);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(lx + 11.0, r.bottom() - 16.0), 11.0, ctx.theme.text_muted, s.name);
        lx += nw + 24.0;
    }
}

/// KPI metric card with positive/negative delta indicator.
pub fn metric_delta(ctx: &mut Context, label: &str, value: &str, delta: &str, positive: bool) {
    let r = ctx.allocate(Vec2::new(0.0, 68.0));
    ctx.draw.add_rect(r, 10.0, ctx.theme.panel_solid, 1.0, ctx.theme.border_solid);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 12.0, r.y + 10.0), 12.0, ctx.theme.text_muted, label);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 12.0, r.y + 30.0), 20.0, ctx.theme.text_primary, value);
    let col = if positive { ctx.theme.success } else { ctx.theme.danger };
    let (dw, _) = ctx.font.measure_text(delta, 12.0);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.right() - dw - 12.0, r.y + 36.0), 12.0, col, delta);
}

/// Clean inspector property grid with accent badges.
pub fn property_grid(ctx: &mut Context, props: &[PropertyItem<'_>]) {
    for (i, p) in props.iter().enumerate() {
        let r = ctx.allocate(Vec2::new(0.0, 26.0));
        if i % 2 == 1 {
            ctx.draw.add_rect_filled(r, 4.0, Color::rgba(1.0, 1.0, 1.0, 0.025));
        }
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 8.0, r.y + 4.0), 12.5, ctx.theme.text_secondary, p.key);
        let col = p.accent.unwrap_or(ctx.theme.text_primary);
        let (vw, _) = ctx.font.measure_text(p.value, 12.5);
        ctx.draw.add_text(&mut ctx.font, Vec2::new(r.right() - vw - 8.0, r.y + 4.0), 12.5, col, p.value);
    }
}

/// Compact inline status indicator dot + label.
pub fn status_dot(ctx: &mut Context, label: &str, color: Color) {
    let r = ctx.allocate(Vec2::new(0.0, 22.0));
    ctx.draw.add_circle_filled(Vec2::new(r.x + 6.0, r.center().y), 4.0, color);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x + 16.0, r.y + 2.0), 12.5, ctx.theme.text_primary, label);
}

/// Stepped horizontal progress indicator (`3 / 5` bars).
pub fn progress_stepped(ctx: &mut Context, label: &str, current: usize, total: usize) {
    let t = total.max(1);
    let r = ctx.allocate(Vec2::new(0.0, 28.0));
    let txt = format!("{label}  {current}/{t}");
    ctx.draw.add_text(&mut ctx.font, Vec2::new(r.x, r.y), 12.0, ctx.theme.text_secondary, &txt);
    let gap = 4.0;
    let sw = (r.w - gap * (t - 1) as f32) / t as f32;
    for i in 0..t {
        ctx.draw.add_rect_filled(
            Rect::new(r.x + i as f32 * (sw + gap), r.y + 19.0, sw, 5.0),
            2.5,
            if i < current { ctx.effective_accent() } else { ctx.theme.control_bg_hover },
        );
    }
}

/// Circular countdown ring indicator.
pub fn countdown_ring(ctx: &mut Context, label: &str, remaining_frac: f32, radius: f32) {
    let rad = radius.max(16.0);
    let r = ctx.allocate(Vec2::new(rad * 2.0 + 16.0, rad * 2.0 + 10.0));
    let c = r.center();
    ctx.draw.add_ring(c, rad, 3.5, 0.0, PI * 2.0, ctx.theme.control_bg_hover);
    ctx.draw.add_ring(
        c,
        rad,
        3.5,
        -PI * 0.5,
        PI * 2.0 * remaining_frac.clamp(0.0, 1.0),
        ctx.effective_accent(),
    );
    let (lw, lh) = ctx.font.measure_text(label, 12.0);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(c.x - lw * 0.5, c.y - lh * 0.5 - 1.0), 12.0, ctx.theme.text_primary, label);
}
