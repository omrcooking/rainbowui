//! Complete CSS-inspired Box Model (`Margin`, `Padding`, `Border`), per-widget
//! [`WidgetStyle`] overrides, [`StyleStack`] scoping, [`UiDensity`] presets,
//! alignment enums, and accessibility/contrast helpers for `rainbowui`.

use crate::math::{Color, Padding, Rect, Vec2};
use crate::theme::{GlassMaterial, Theme, ThemePreset};

/// CSS-style outer margin around any widget or layout container.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Margin {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Margin {
    pub const ZERO: Self = Self::all(0.0);

    #[inline]
    pub const fn all(v: f32) -> Self {
        Self {
            left: v,
            top: v,
            right: v,
            bottom: v,
        }
    }

    #[inline]
    pub const fn xy(x: f32, y: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x,
            bottom: y,
        }
    }

    /// Top, Right, Bottom, Left (CSS shorthand order).
    #[inline]
    pub const fn trbl(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    #[inline]
    pub const fn left(v: f32) -> Self {
        Self::trbl(0.0, 0.0, 0.0, v)
    }

    #[inline]
    pub const fn right(v: f32) -> Self {
        Self::trbl(0.0, v, 0.0, 0.0)
    }

    #[inline]
    pub const fn top(v: f32) -> Self {
        Self::trbl(v, 0.0, 0.0, 0.0)
    }

    #[inline]
    pub const fn bottom(v: f32) -> Self {
        Self::trbl(0.0, 0.0, v, 0.0)
    }

    #[inline]
    pub const fn x(v: f32) -> Self {
        Self::xy(v, 0.0)
    }

    #[inline]
    pub const fn y(v: f32) -> Self {
        Self::xy(0.0, v)
    }

    #[inline]
    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    #[inline]
    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }

    #[inline]
    pub fn add(self, other: Self) -> Self {
        Self {
            left: self.left + other.left,
            top: self.top + other.top,
            right: self.right + other.right,
            bottom: self.bottom + other.bottom,
        }
    }

    #[inline]
    pub fn scale(self, factor: f32) -> Self {
        Self {
            left: self.left * factor,
            top: self.top * factor,
            right: self.right * factor,
            bottom: self.bottom * factor,
        }
    }

    #[inline]
    pub fn apply_to(self, rect: Rect) -> Rect {
        Rect::new(
            rect.x + self.left,
            rect.y + self.top,
            (rect.w - self.horizontal()).max(0.0),
            (rect.h - self.vertical()).max(0.0),
        )
    }

    #[inline]
    pub fn expand_rect(self, rect: Rect) -> Rect {
        Rect::new(
            rect.x - self.left,
            rect.y - self.top,
            (rect.w + self.horizontal()).max(0.0),
            (rect.h + self.vertical()).max(0.0),
        )
    }

    #[inline]
    pub const fn as_padding(self) -> Padding {
        Padding {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

impl From<f32> for Margin {
    #[inline]
    fn from(v: f32) -> Self {
        Self::all(v)
    }
}

impl From<(f32, f32)> for Margin {
    #[inline]
    fn from((x, y): (f32, f32)) -> Self {
        Self::xy(x, y)
    }
}

impl From<(f32, f32, f32, f32)> for Margin {
    #[inline]
    fn from((t, r, b, l): (f32, f32, f32, f32)) -> Self {
        Self::trbl(t, r, b, l)
    }
}

impl From<Padding> for Margin {
    #[inline]
    fn from(p: Padding) -> Self {
        Self {
            left: p.left,
            top: p.top,
            right: p.right,
            bottom: p.bottom,
        }
    }
}

/// Spatial sizing density presets affecting padding, margins, row heights, and gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiDensity {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl UiDensity {
    #[inline]
    pub fn scale(self) -> f32 {
        match self {
            Self::Compact => 0.78,
            Self::Comfortable => 1.0,
            Self::Spacious => 1.28,
        }
    }

    #[inline]
    pub fn row_height(self) -> f32 {
        match self {
            Self::Compact => 28.0,
            Self::Comfortable => 34.0,
            Self::Spacious => 42.0,
        }
    }

    #[inline]
    pub fn item_spacing(self) -> f32 {
        match self {
            Self::Compact => 5.0,
            Self::Comfortable => 9.0,
            Self::Spacious => 14.0,
        }
    }

    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Comfortable => "Comfortable",
            Self::Spacious => "Spacious",
        }
    }
}

/// Horizontal/cross-axis alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

/// Main-axis distribution inside flex rows/columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Complete CSS-like Box Model descriptor for container widgets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxModel {
    pub margin: Margin,
    pub padding: Padding,
    pub border_width: f32,
    pub border_color: Option<Color>,
    pub fill: Option<Color>,
    pub rounding: f32,
    pub min_size: Vec2,
    pub max_size: Option<Vec2>,
    pub shadow_alpha: f32,
    pub shadow_spread: f32,
    pub glass_override: Option<bool>,
    pub glass_material: Option<GlassMaterial>,
    pub gap: Option<f32>,
}

impl Default for BoxModel {
    fn default() -> Self {
        Self {
            margin: Margin::ZERO,
            padding: Padding::all(12.0),
            border_width: 1.0,
            border_color: None,
            fill: None,
            rounding: 10.0,
            min_size: Vec2::ZERO,
            max_size: None,
            shadow_alpha: 0.0,
            shadow_spread: 14.0,
            glass_override: None,
            glass_material: None,
            gap: None,
        }
    }
}

impl BoxModel {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn margin(mut self, m: impl Into<Margin>) -> Self {
        self.margin = m.into();
        self
    }

    #[inline]
    pub fn padding(mut self, p: Padding) -> Self {
        self.padding = p;
        self
    }

    #[inline]
    pub fn padding_all(mut self, v: f32) -> Self {
        self.padding = Padding::all(v);
        self
    }

    #[inline]
    pub fn padding_xy(mut self, x: f32, y: f32) -> Self {
        self.padding = Padding::xy(x, y);
        self
    }

    #[inline]
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border_width = width;
        self.border_color = Some(color);
        self
    }

    #[inline]
    pub fn fill(mut self, color: Color) -> Self {
        self.fill = Some(color);
        self
    }

    #[inline]
    pub fn rounding(mut self, r: f32) -> Self {
        self.rounding = r;
        self
    }

    #[inline]
    pub fn min_size(mut self, w: f32, h: f32) -> Self {
        self.min_size = Vec2::new(w, h);
        self
    }

    #[inline]
    pub fn max_size(mut self, w: f32, h: f32) -> Self {
        self.max_size = Some(Vec2::new(w, h));
        self
    }

    #[inline]
    pub fn shadow(mut self, alpha: f32, spread: f32) -> Self {
        self.shadow_alpha = alpha;
        self.shadow_spread = spread;
        self
    }

    #[inline]
    pub fn glass(mut self, enabled: bool) -> Self {
        self.glass_override = Some(enabled);
        self
    }

    #[inline]
    pub fn glass_material(mut self, mat: GlassMaterial) -> Self {
        self.glass_material = Some(mat);
        self.glass_override = Some(true);
        self
    }

    #[inline]
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }
}

/// Scoped per-widget style override pushed onto [`StyleStack`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetStyle {
    pub margin: Option<Margin>,
    pub padding: Option<Padding>,
    pub item_spacing: Option<f32>,
    pub rounding: Option<f32>,
    pub border_width: Option<f32>,
    pub bg: Option<Color>,
    pub bg_hover: Option<Color>,
    pub bg_active: Option<Color>,
    pub border_color: Option<Color>,
    pub text_color: Option<Color>,
    pub accent: Option<Color>,
    pub font_size: Option<f32>,
    pub opacity: Option<f32>,
    pub glass_enabled: Option<bool>,
    pub density: Option<UiDensity>,
    pub disabled: Option<bool>,
}

impl WidgetStyle {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn margin(mut self, m: impl Into<Margin>) -> Self {
        self.margin = Some(m.into());
        self
    }

    #[inline]
    pub fn padding(mut self, p: Padding) -> Self {
        self.padding = Some(p);
        self
    }

    #[inline]
    pub fn spacing(mut self, s: f32) -> Self {
        self.item_spacing = Some(s);
        self
    }

    #[inline]
    pub fn rounding(mut self, r: f32) -> Self {
        self.rounding = Some(r);
        self
    }

    #[inline]
    pub fn border_width(mut self, w: f32) -> Self {
        self.border_width = Some(w);
        self
    }

    #[inline]
    pub fn bg(mut self, c: Color) -> Self {
        self.bg = Some(c);
        self
    }

    #[inline]
    pub fn bg_hover(mut self, c: Color) -> Self {
        self.bg_hover = Some(c);
        self
    }

    #[inline]
    pub fn bg_active(mut self, c: Color) -> Self {
        self.bg_active = Some(c);
        self
    }

    #[inline]
    pub fn border_color(mut self, c: Color) -> Self {
        self.border_color = Some(c);
        self
    }

    #[inline]
    pub fn text_color(mut self, c: Color) -> Self {
        self.text_color = Some(c);
        self
    }

    #[inline]
    pub fn accent(mut self, c: Color) -> Self {
        self.accent = Some(c);
        self
    }

    #[inline]
    pub fn font_size(mut self, s: f32) -> Self {
        self.font_size = Some(s);
        self
    }

    #[inline]
    pub fn opacity(mut self, a: f32) -> Self {
        self.opacity = Some(a.clamp(0.0, 1.0));
        self
    }

    #[inline]
    pub fn glass(mut self, enabled: bool) -> Self {
        self.glass_enabled = Some(enabled);
        self
    }

    #[inline]
    pub fn density(mut self, d: UiDensity) -> Self {
        self.density = Some(d);
        self
    }

    #[inline]
    pub fn disabled(mut self, flag: bool) -> Self {
        self.disabled = Some(flag);
        self
    }

    /// Merges `child` overrides on top of `self`.
    pub fn merge(&self, child: &Self) -> Self {
        Self {
            margin: child.margin.or(self.margin),
            padding: child.padding.or(self.padding),
            item_spacing: child.item_spacing.or(self.item_spacing),
            rounding: child.rounding.or(self.rounding),
            border_width: child.border_width.or(self.border_width),
            bg: child.bg.or(self.bg),
            bg_hover: child.bg_hover.or(self.bg_hover),
            bg_active: child.bg_active.or(self.bg_active),
            border_color: child.border_color.or(self.border_color),
            text_color: child.text_color.or(self.text_color),
            accent: child.accent.or(self.accent),
            font_size: child.font_size.or(self.font_size),
            opacity: match (self.opacity, child.opacity) {
                (Some(a), Some(b)) => Some(a * b),
                (a, b) => b.or(a),
            },
            glass_enabled: child.glass_enabled.or(self.glass_enabled),
            density: child.density.or(self.density),
            disabled: child.disabled.or(self.disabled),
        }
    }
}

/// Zero-churn scoped style override stack stored on `Context`.
#[derive(Debug, Default, Clone)]
pub struct StyleStack {
    layers: Vec<WidgetStyle>,
    resolved: WidgetStyle,
}

impl StyleStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.layers.clear();
        self.resolved = WidgetStyle::default();
    }

    pub fn push(&mut self, style: WidgetStyle) {
        self.resolved = self.resolved.merge(&style);
        self.layers.push(style);
    }

    pub fn pop(&mut self) {
        if self.layers.pop().is_some() {
            let mut acc = WidgetStyle::default();
            for s in &self.layers {
                acc = acc.merge(s);
            }
            self.resolved = acc;
        }
    }

    #[inline]
    pub fn current(&self) -> &WidgetStyle {
        &self.resolved
    }

    #[inline]
    pub fn depth(&self) -> usize {
        self.layers.len()
    }
}

/// Curated 4-band rainbowui spectrum colors (coral red, amber gold, emerald green, sky blue).
pub mod spectrum {
    use crate::math::Color;

    pub const RED: Color = Color::hex(0xEF4444);
    pub const AMBER: Color = Color::hex(0xF59E0B);
    pub const EMERALD: Color = Color::hex(0x10B981);
    pub const SKY: Color = Color::hex(0x0EA5E9);

    pub const BANDS: [Color; 4] = [RED, AMBER, EMERALD, SKY];

    /// Samples smoothly along the 4-band rainbowui spectrum for `t` in `[0.0, 1.0]`.
    pub fn sample(t: f32) -> Color {
        let t = t.rem_euclid(1.0) * 3.0;
        let idx = (t.floor() as usize).min(2);
        let f = t - idx as f32;
        BANDS[idx].lerp(BANDS[idx + 1], f)
    }
}

/// Per-frame real-time performance and culling telemetry.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameStats {
    pub draw_calls: u32,
    pub quads_emitted: u32,
    pub quads_culled: u32,
    pub vertices: u32,
    pub indices: u32,
    pub frame_ms: f32,
    pub avg_frame_ms: f32,
    pub peak_frame_ms: f32,
    pub fps: f32,
    pub estimated_vtx_kb: f32,
    pub active_animations: u32,
    pub glass_enabled: bool,
}

impl FrameStats {
    #[inline]
    pub fn cull_ratio(&self) -> f32 {
        let total = self.quads_emitted + self.quads_culled;
        if total == 0 {
            0.0
        } else {
            self.quads_culled as f32 / total as f32
        }
    }
}

/// Fluent customization builders extending [`Theme`].
pub trait ThemeExt: Sized {
    fn with_glass(self, enabled: bool) -> Self;
    fn with_accent(self, accent: Color) -> Self;
    fn with_rounding(self, window: f32, card: f32, control: f32) -> Self;
    fn with_spacing(self, spacing: f32) -> Self;
    fn with_window_padding(self, pad: Padding) -> Self;
    fn with_font_scale(self, scale: f32) -> Self;
    fn with_density(self, density: UiDensity) -> Self;
    fn with_frost(self, frost: f32) -> Self;
    fn with_refraction(self, refraction: f32) -> Self;
    fn with_chromatic_aberration(self, ca: f32) -> Self;
    fn preset_by_name(name: &str) -> Self;
}

impl ThemeExt for Theme {
    #[inline]
    fn with_glass(mut self, enabled: bool) -> Self {
        self.glass_enabled = enabled;
        self
    }

    #[inline]
    fn with_accent(mut self, accent: Color) -> Self {
        self.accent = accent;
        self.accent_text = accent.readable_text_on();
        self
    }

    #[inline]
    fn with_rounding(mut self, window: f32, card: f32, control: f32) -> Self {
        self.rounding_window = window.max(0.0);
        self.rounding_card = card.max(0.0);
        self.rounding_control = control.max(0.0);
        self
    }

    #[inline]
    fn with_spacing(mut self, spacing: f32) -> Self {
        self.item_spacing = spacing.max(0.0);
        self
    }

    #[inline]
    fn with_window_padding(mut self, pad: Padding) -> Self {
        self.window_padding = pad;
        self
    }

    #[inline]
    fn with_font_scale(mut self, scale: f32) -> Self {
        let s = scale.clamp(0.75, 2.0);
        self.font_size = (self.font_size * s).round();
        self.heading_size = (self.heading_size * s).round();
        self.title_size = (self.title_size * s).round();
        self.caption_size = (self.caption_size * s).round();
        self
    }

    #[inline]
    fn with_density(mut self, density: UiDensity) -> Self {
        let s = density.scale();
        self.item_spacing = density.item_spacing();
        self.window_padding = Padding::all((16.0 * s).round());
        self
    }

    #[inline]
    fn with_frost(mut self, frost: f32) -> Self {
        let f = frost.clamp(0.0, 1.0);
        self.surface_glass.frost = f;
        self.panel_glass.frost = (f * 0.82).clamp(0.0, 1.0);
        self.control_glass.frost = (f * 0.65).clamp(0.0, 1.0);
        self.popup_glass.frost = (f * 1.1).clamp(0.0, 1.0);
        self
    }

    #[inline]
    fn with_refraction(mut self, refraction: f32) -> Self {
        let r = refraction.clamp(0.0, 48.0);
        self.surface_glass.refraction = r;
        self.panel_glass.refraction = r * 0.65;
        self.control_glass.refraction = r * 0.45;
        self.popup_glass.refraction = (r * 1.1).min(48.0);
        self
    }

    #[inline]
    fn with_chromatic_aberration(mut self, ca: f32) -> Self {
        let c = ca.clamp(0.0, 1.0);
        self.surface_glass.chromatic_aberration = c;
        self.panel_glass.chromatic_aberration = c * 0.7;
        self.control_glass.chromatic_aberration = c * 0.45;
        self.popup_glass.chromatic_aberration = (c * 1.15).min(1.0);
        self
    }

    fn preset_by_name(name: &str) -> Self {
        let preset = match name.trim().to_ascii_lowercase().as_str() {
            "paper" | "light" => ThemePreset::Paper,
            "stone" | "warm" => ThemePreset::Stone,
            "sage" | "green" => ThemePreset::Sage,
            "obsidian" | "oled" => ThemePreset::Obsidian,
            "slate" | "steel" => ThemePreset::Slate,
            "sand" | "cream" => ThemePreset::Sand,
            "nordic" | "frost" => ThemePreset::Nordic,
            _ => ThemePreset::Graphite,
        };
        Self::from_preset(preset)
    }
}

/// Fast, zero-dependency, case-insensitive subsequence fuzzy matcher returning
/// `(score, match_positions)` for instant live search across thousands of entries.
pub fn fuzzy_match(query: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    let q = query.trim();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let q_lower: Vec<char> = q.chars().flat_map(|c| c.to_lowercase()).collect();
    let t_chars: Vec<char> = text.chars().collect();
    let mut positions = Vec::with_capacity(q_lower.len());
    let mut score: i32 = 0;
    let mut qi = 0usize;
    let mut prev_match: Option<usize> = None;

    for (ti, &ch) in t_chars.iter().enumerate() {
        if qi >= q_lower.len() {
            break;
        }
        let target = q_lower[qi];
        let mut matched = false;
        for lc in ch.to_lowercase() {
            if lc == target {
                matched = true;
                break;
            }
        }
        if matched {
            positions.push(ti);
            // Bonus for start-of-string, word boundaries, and consecutive streaks
            score += 10;
            if ti == 0 {
                score += 18;
            } else if matches!(t_chars[ti - 1], ' ' | '_' | '-' | '/' | '.' | ':') {
                score += 14;
            }
            if let Some(pm) = prev_match {
                if ti == pm + 1 {
                    score += 16;
                } else {
                    score -= (ti - pm - 1).min(8) as i32;
                }
            }
            prev_match = Some(ti);
            qi += 1;
        }
    }

    if qi == q_lower.len() {
        // Favor shorter exact candidates slightly
        score -= (t_chars.len().saturating_sub(q_lower.len())).min(24) as i32 / 2;
        Some((score, positions))
    } else {
        None
    }
}

/// Filters and ranks `items` by fuzzy score against `key(item)`.
pub fn fuzzy_filter<T>(items: &[T], query: &str, key: impl Fn(&T) -> &str) -> Vec<(usize, i32)> {
    let q = query.trim();
    if q.is_empty() {
        return (0..items.len()).map(|i| (i, 0)).collect();
    }
    let mut out = Vec::new();
    for (idx, item) in items.iter().enumerate() {
        if let Some((score, _)) = fuzzy_match(q, key(item)) {
            out.push((idx, score));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// Fast zero-alloc substring/fuzzy score helper without collecting match indices.
#[inline]
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let q = query.trim();
    if q.is_empty() {
        return Some(0);
    }
    let mut q_iter = q.chars().flat_map(|c| c.to_lowercase());
    let mut need = q_iter.next()?;
    let mut score = 0i32;
    let mut prev_matched = false;
    let mut prev_sep = true;
    for (ti, ch) in text.chars().enumerate() {
        let mut matched = false;
        for lc in ch.to_lowercase() {
            if lc == need {
                matched = true;
                break;
            }
        }
        if matched {
            score += 10;
            if ti == 0 {
                score += 18;
            } else if prev_sep {
                score += 14;
            }
            if prev_matched {
                score += 16;
            }
            prev_matched = true;
            if let Some(next) = q_iter.next() {
                need = next;
            } else {
                return Some(score);
            }
        } else {
            prev_matched = false;
        }
        prev_sep = matches!(ch, ' ' | '_' | '-' | '/' | '.' | ':');
    }
    None
}
