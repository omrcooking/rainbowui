//! GPU-ready immediate-mode draw list supporting SDF primitives, gradients, glyphs, and real Liquid Glass.

use bytemuck::{Pod, Zeroable};

use crate::font::FontAtlas;
use crate::math::{Color, Rect, Vec2};
use crate::theme::GlassMaterial;

/// Render mode tags packed into `UiVertex::params0[2]`.
pub const MODE_SOLID: f32 = 0.0;
pub const MODE_ROUNDED_RECT: f32 = 1.0;
pub const MODE_GLYPH: f32 = 2.0;
pub const MODE_LIQUID_GLASS: f32 = 3.0;
pub const MODE_RING: f32 = 4.0;
pub const MODE_SHADOW: f32 = 5.0;
pub const MODE_GRADIENT_H: f32 = 6.0;
pub const MODE_GRADIENT_V: f32 = 7.0;
pub const MODE_CIRCLE: f32 = 8.0;
pub const MODE_SV_SQUARE: f32 = 9.0;
pub const MODE_HUE_BAR: f32 = 10.0;
pub const MODE_IMAGE: f32 = 11.0;

/// Compact vertex format consumed identically by the DX12 (`siftx12`) and Vulkan (`siftvulkan`) shaders.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub rect_center: [f32; 2],
    pub rect_half: [f32; 2],
    pub params0: [f32; 4],
    pub params1: [f32; 4],
    pub params2: [f32; 4],
    pub params3: [f32; 4],
}

/// Draw command slice with scissor clipping and layer tag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawCmd {
    pub index_offset: u32,
    pub index_count: u32,
    pub clip_rect: Rect,
    /// `0` = base UI layer, `1` = overlay layer (popups/dropdowns/modals/toasts)
    /// that can trigger a fresh backdrop snapshot/blur before rendering so floating
    /// glass genuinely refracts the widgets beneath it!
    pub layer: u8,
}

/// Immediate-mode command buffer emitted every frame.
#[derive(Debug, Default)]
pub struct DrawList {
    pub vertices: Vec<UiVertex>,
    pub indices: Vec<u32>,
    pub commands: Vec<DrawCmd>,
    clip_stack: Vec<Rect>,
    current_layer: u8,
    viewport: Rect,
    pub quads_emitted: u32,
    pub quads_culled: u32,
    pub culling_enabled: bool,
}

impl DrawList {
    pub fn new() -> Self {
        Self {
            culling_enabled: true,
            ..Self::default()
        }
    }

    pub fn clear(&mut self, viewport: Rect) {
        self.vertices.clear();
        self.indices.clear();
        self.commands.clear();
        self.clip_stack.clear();
        self.viewport = viewport;
        self.current_layer = 0;
        self.quads_emitted = 0;
        self.quads_culled = 0;
        self.clip_stack.push(viewport);
    }

    /// Pre-reserves GPU command buffer capacity to eliminate mid-frame reallocations.
    pub fn reserve_quads(&mut self, quad_count: usize) {
        self.vertices.reserve(quad_count.saturating_mul(4));
        self.indices.reserve(quad_count.saturating_mul(6));
    }

    /// Returns `true` when `rect` lies completely outside the active scissor clip rect.
    #[inline]
    pub fn is_culled(&self, rect: Rect) -> bool {
        if !self.culling_enabled {
            return false;
        }
        let clip = self.current_clip();
        if clip.is_empty() {
            return true;
        }
        rect.right() < clip.x
            || rect.x > clip.right()
            || rect.bottom() < clip.y
            || rect.y > clip.bottom()
    }

    #[inline]
    pub fn current_clip(&self) -> Rect {
        self.clip_stack.last().copied().unwrap_or(self.viewport)
    }

    pub fn push_clip(&mut self, rect: Rect) {
        let intersected = self.current_clip().intersect(rect);
        self.clip_stack.push(intersected);
    }

    /// Pushes a clip rect clamped only to the viewport (ignoring parent container clip),
    /// allowing Layer 1 popups/dropdowns spawned inside scrolled windows to render unclipped.
    pub fn push_clip_unclipped(&mut self, rect: Rect) {
        let clamped = self.viewport.intersect(rect);
        self.clip_stack.push(clamped);
    }

    pub fn pop_clip(&mut self) {
        if self.clip_stack.len() > 1 {
            self.clip_stack.pop();
        }
    }

    #[inline]
    pub fn set_layer(&mut self, layer: u8) {
        self.current_layer = layer;
    }

    #[inline]
    pub fn current_layer(&self) -> u8 {
        self.current_layer
    }

    fn ensure_cmd(&mut self, index_count: u32) {
        let clip = self.current_clip();
        let layer = self.current_layer;
        if let Some(last) = self.commands.last_mut() {
            if last.layer == layer && rects_close(last.clip_rect, clip) {
                last.index_count += index_count;
                return;
            }
        }
        self.commands.push(DrawCmd {
            index_offset: self.indices.len() as u32,
            index_count,
            clip_rect: clip,
            layer,
        });
    }

    fn push_quad(&mut self, verts: [UiVertex; 4]) {
        if self.culling_enabled {
            let min_x = verts[0].pos[0].min(verts[1].pos[0]).min(verts[2].pos[0]).min(verts[3].pos[0]);
            let max_x = verts[0].pos[0].max(verts[1].pos[0]).max(verts[2].pos[0]).max(verts[3].pos[0]);
            let min_y = verts[0].pos[1].min(verts[1].pos[1]).min(verts[2].pos[1]).min(verts[3].pos[1]);
            let max_y = verts[0].pos[1].max(verts[1].pos[1]).max(verts[2].pos[1]).max(verts[3].pos[1]);
            let clip = self.current_clip();
            if clip.is_empty()
                || max_x < clip.x
                || min_x > clip.right()
                || max_y < clip.y
                || min_y > clip.bottom()
            {
                self.quads_culled += 1;
                return;
            }
        }
        self.quads_emitted += 1;
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&verts);
        let idx_start = self.indices.len() as u32;
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        // Update command tracking with the actual index start
        let clip = self.current_clip();
        let layer = self.current_layer;
        if let Some(last) = self.commands.last_mut() {
            if last.layer == layer && rects_close(last.clip_rect, clip) {
                last.index_count += 6;
                return;
            }
        }
        self.commands.push(DrawCmd {
            index_offset: idx_start,
            index_count: 6,
            clip_rect: clip,
            layer,
        });
    }

    fn make_quad_verts(
        draw_rect: Rect,
        uv_min: Vec2,
        uv_max: Vec2,
        color: Color,
        shape_rect: Rect,
        params0: [f32; 4],
        params1: [f32; 4],
        params2: [f32; 4],
        params3: [f32; 4],
    ) -> [UiVertex; 4] {
        let c = shape_rect.center().to_array();
        let h = [shape_rect.w * 0.5, shape_rect.h * 0.5];
        let col = color.to_array();
        let x0 = draw_rect.x;
        let y0 = draw_rect.y;
        let x1 = draw_rect.right();
        let y1 = draw_rect.bottom();
        [
            UiVertex {
                pos: [x0, y0],
                uv: [uv_min.x, uv_min.y],
                color: col,
                rect_center: c,
                rect_half: h,
                params0,
                params1,
                params2,
                params3,
            },
            UiVertex {
                pos: [x1, y0],
                uv: [uv_max.x, uv_min.y],
                color: col,
                rect_center: c,
                rect_half: h,
                params0,
                params1,
                params2,
                params3,
            },
            UiVertex {
                pos: [x1, y1],
                uv: [uv_max.x, uv_max.y],
                color: col,
                rect_center: c,
                rect_half: h,
                params0,
                params1,
                params2,
                params3,
            },
            UiVertex {
                pos: [x0, y1],
                uv: [uv_min.x, uv_max.y],
                color: col,
                rect_center: c,
                rect_half: h,
                params0,
                params1,
                params2,
                params3,
            },
        ]
    }

    /// Draws an anti-aliased solid or bordered rounded rectangle.
    pub fn add_rect_filled(&mut self, rect: Rect, rounding: f32, color: Color) {
        self.add_rect(rect, rounding, color, 0.0, Color::TRANSPARENT);
    }

    /// Draws an anti-aliased rounded rectangle with optional border.
    pub fn add_rect(
        &mut self,
        rect: Rect,
        rounding: f32,
        fill: Color,
        border_width: f32,
        border_color: Color,
    ) {
        if rect.is_empty() || (fill.a <= 0.001 && (border_width <= 0.0 || border_color.a <= 0.001))
        {
            return;
        }
        let max_r = rect.w.min(rect.h) * 0.5;
        let r = rounding.clamp(0.0, max_r);
        let pad = 2.0 + border_width * 0.5;
        let draw_rect = rect.expand(pad);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            fill,
            rect,
            [r, border_width, MODE_ROUNDED_RECT, 1.0],
            border_color.to_array(),
            [0.0; 4],
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws a horizontal linear gradient rounded rectangle.
    pub fn add_gradient_h(
        &mut self,
        rect: Rect,
        rounding: f32,
        left: Color,
        right: Color,
        border_width: f32,
        border_color: Color,
    ) {
        if rect.is_empty() {
            return;
        }
        let r = rounding.clamp(0.0, rect.w.min(rect.h) * 0.5);
        let draw_rect = rect.expand(2.0);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            left,
            rect,
            [r, border_width, MODE_GRADIENT_H, 0.0],
            right.to_array(),
            border_color.to_array(),
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws a vertical linear gradient rounded rectangle.
    pub fn add_gradient_v(
        &mut self,
        rect: Rect,
        rounding: f32,
        top: Color,
        bottom: Color,
        border_width: f32,
        border_color: Color,
    ) {
        if rect.is_empty() {
            return;
        }
        let r = rounding.clamp(0.0, rect.w.min(rect.h) * 0.5);
        let draw_rect = rect.expand(2.0);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            top,
            rect,
            [r, border_width, MODE_GRADIENT_V, 0.0],
            bottom.to_array(),
            border_color.to_array(),
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws a soft analytical SDF drop shadow.
    pub fn add_shadow(
        &mut self,
        rect: Rect,
        rounding: f32,
        offset_y: f32,
        spread: f32,
        color: Color,
    ) {
        if rect.is_empty() || color.a <= 0.001 || spread <= 0.0 {
            return;
        }
        let shadow_rect = rect.translate(Vec2::new(0.0, offset_y));
        let draw_rect = shadow_rect.expand(spread + 4.0);
        let r = rounding.clamp(0.0, shadow_rect.w.min(shadow_rect.h) * 0.5);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            color,
            shadow_rect,
            [r, 0.0, MODE_SHADOW, spread],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws a genuine optical **Liquid Glass** surface with live backdrop refraction,
    /// dual-pass frosted blur, spectral chromatic aberration, curved meniscus normals,
    /// Fresnel specular rim highlights, animated caustic sheen, and soft ambient shadow.
    pub fn add_liquid_glass(
        &mut self,
        rect: Rect,
        rounding: f32,
        material: &GlassMaterial,
        opacity: f32,
    ) {
        if rect.is_empty() || opacity <= 0.001 {
            return;
        }
        let opacity = opacity.clamp(0.0, 1.0);
        // 1) Soft ambient drop shadow behind the glass slab
        if material.shadow_alpha > 0.005 {
            self.add_shadow(
                rect,
                rounding,
                material.shadow_offset_y,
                material.shadow_spread,
                Color::rgba(0.0, 0.02, 0.06, material.shadow_alpha * opacity),
            );
        }

        // 2) Optical Liquid Glass body + refraction + specular bevel + inner Fresnel hairline
        let max_r = rect.w.min(rect.h) * 0.5;
        let r = rounding.clamp(0.0, max_r);
        let draw_rect = rect.expand(2.5);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            material.border_color.mul_alpha(opacity),
            rect,
            [r, 1.15, MODE_LIQUID_GLASS, opacity],
            [
                material.frost,
                material.refraction,
                material.chromatic_aberration,
                material.specular,
            ],
            [
                material.fresnel,
                material.vibrancy,
                material.bevel_width.min(rect.w.min(rect.h) * 0.45),
                0.0,
            ],
            material.tint.to_array(),
        );
        self.push_quad(verts);
    }

    /// Draws either real optical **Liquid Glass** (when `glass_enabled == true`)
    /// or a crisp opaque matte solid surface with hairline border (when `glass_enabled == false`).
    pub fn add_surface(
        &mut self,
        rect: Rect,
        rounding: f32,
        glass_enabled: bool,
        glass_material: &GlassMaterial,
        solid_fill: Color,
        solid_border: Color,
        opacity: f32,
    ) {
        if glass_enabled {
            self.add_liquid_glass(rect, rounding, glass_material, opacity);
        } else if !rect.is_empty() && opacity > 0.001 {
            if glass_material.shadow_alpha > 0.005 {
                self.add_shadow(
                    rect,
                    rounding,
                    glass_material.shadow_offset_y * 0.7,
                    glass_material.shadow_spread * 0.75,
                    Color::rgba(0.0, 0.0, 0.0, glass_material.shadow_alpha * 0.65 * opacity),
                );
            }
            self.add_rect(
                rect,
                rounding,
                solid_fill.mul_alpha(opacity),
                1.0,
                solid_border.mul_alpha(opacity),
            );
        }
    }

    /// Draws an anti-aliased filled circle.
    pub fn add_circle_filled(&mut self, center: Vec2, radius: f32, color: Color) {
        if radius <= 0.0 || color.a <= 0.001 {
            return;
        }
        let rect = Rect::new(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0);
        let draw_rect = rect.expand(2.0);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            color,
            rect,
            [radius, 0.0, MODE_CIRCLE, 1.0],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws an anti-aliased stroked circle or arc ring (for spinners, gauges, radio buttons).
    pub fn add_ring(
        &mut self,
        center: Vec2,
        radius: f32,
        thickness: f32,
        start_angle: f32,
        sweep_angle: f32,
        color: Color,
    ) {
        if radius <= 0.0 || thickness <= 0.0 || color.a <= 0.001 {
            return;
        }
        let outer = radius + thickness * 0.5 + 2.0;
        let rect = Rect::new(center.x - outer, center.y - outer, outer * 2.0, outer * 2.0);
        let verts = Self::make_quad_verts(
            rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            color,
            Rect::new(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0),
            [radius, thickness, MODE_RING, 1.0],
            [start_angle, sweep_angle, 0.0, 0.0],
            [0.0; 4],
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws a GPU media atlas entry (SVG icon, PNG/JPEG/WebP image, or live Video frame)
    /// with anti-aliased rounded corners, optional hairline border, and tint multiplication.
    pub fn add_image(
        &mut self,
        handle: crate::media::MediaHandle,
        rect: Rect,
        rounding: f32,
        tint: Color,
        border_width: f32,
        border_color: Color,
    ) {
        if !handle.is_valid() || rect.is_empty() || tint.a <= 0.001 {
            return;
        }
        let max_r = rect.w.min(rect.h) * 0.5;
        let r = rounding.clamp(0.0, max_r);
        let draw_rect = rect.expand(if border_width > 0.0 { 1.5 } else { 0.0 });
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::new(handle.u0, handle.v0),
            Vec2::new(handle.u1, handle.v1),
            tint,
            rect,
            [r, border_width, MODE_IMAGE, 1.0],
            border_color.to_array(),
            [0.0; 4],
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws a smooth anti-aliased line segment between `a` and `b`.
    pub fn add_line(&mut self, a: Vec2, b: Vec2, thickness: f32, color: Color) {
        if color.a <= 0.001 || thickness <= 0.0 {
            return;
        }
        let dir = b - a;
        let len = dir.length();
        if len < 0.01 {
            return;
        }
        let n = Vec2::new(-dir.y / len, dir.x / len) * (thickness * 0.5 + 1.0);
        let p0 = a + n;
        let p1 = b + n;
        let p2 = b - n;
        let p3 = a - n;
        let col = color.to_array();
        let make = |p: Vec2, v: f32| UiVertex {
            pos: p.to_array(),
            uv: [0.0, v],
            color: col,
            rect_center: [0.0; 2],
            rect_half: [0.0; 2],
            params0: [0.0, thickness, MODE_SOLID, 0.0],
            params1: [0.0; 4],
            params2: [0.0; 4],
            params3: [0.0; 4],
        };
        self.push_quad([make(p0, 0.0), make(p1, 0.0), make(p2, 1.0), make(p3, 1.0)]);
    }

    /// Draws a connected polyline (used by sparklines, plots, animated checkmarks).
    pub fn add_polyline(&mut self, points: &[Vec2], thickness: f32, color: Color) {
        if points.len() < 2 {
            return;
        }
        for pair in points.windows(2) {
            self.add_line(pair[0], pair[1], thickness, color);
        }
    }

    /// Draws an interactive HSV Saturation-Value square (for ColorPicker).
    pub fn add_sv_square(&mut self, rect: Rect, rounding: f32, hue: f32) {
        if rect.is_empty() {
            return;
        }
        let r = rounding.clamp(0.0, rect.w.min(rect.h) * 0.5);
        let draw_rect = rect.expand(1.5);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            Color::WHITE,
            rect,
            [r, 1.0, MODE_SV_SQUARE, hue],
            [1.0, 1.0, 1.0, 0.35],
            [0.0; 4],
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws a rainbow HSV hue gradient bar.
    pub fn add_hue_bar(&mut self, rect: Rect, rounding: f32) {
        if rect.is_empty() {
            return;
        }
        let r = rounding.clamp(0.0, rect.w.min(rect.h) * 0.5);
        let draw_rect = rect.expand(1.5);
        let verts = Self::make_quad_verts(
            draw_rect,
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            Color::WHITE,
            rect,
            [r, 1.0, MODE_HUE_BAR, 0.0],
            [1.0, 1.0, 1.0, 0.35],
            [0.0; 4],
            [0.0; 4],
        );
        self.push_quad(verts);
    }

    /// Draws pixel-snapped, artifact-free anti-aliased text using the `FontAtlas`.
    pub fn add_text(
        &mut self,
        atlas: &mut FontAtlas,
        pos: Vec2,
        size: f32,
        color: Color,
        text: &str,
    ) -> f32 {
        if text.is_empty() || color.a <= 0.001 {
            return 0.0;
        }
        let line_h = atlas.line_height(size);
        let clip = self.current_clip();
        // Fast vertical early-out for single-line text completely outside the clip rect
        if self.culling_enabled && !text.contains('\n') && (pos.y + line_h + 4.0 < clip.y || pos.y - 4.0 > clip.bottom()) {
            self.quads_culled += text.len() as u32;
            return atlas.measure_text(text, size).0;
        }
        let origin_x = pos.x.round();
        let mut cursor_x = origin_x;
        let baseline_y = (pos.y + atlas.ascent(size)).round();
        let mut cur_y = baseline_y;
        let mut max_w: f32 = 0.0;

        for ch in text.chars() {
            if ch == '\n' {
                max_w = max_w.max(cursor_x - origin_x);
                cursor_x = origin_x;
                cur_y += line_h;
                continue;
            }
            let glyph = atlas.glyph(ch, size);
            if glyph.w > 0 && glyph.h > 0 {
                // Snap EVERY glyph quad strictly to integer pixel coordinates so every
                // fragment center lands dead-center on its rasterized atlas texel (1:1).
                let gx = (cursor_x + glyph.xmin as f32).round();
                let gy = (cur_y - glyph.ymin as f32 - glyph.h as f32).round();
                let g_rect = Rect::new(gx, gy, glyph.w as f32, glyph.h as f32);
                let verts = Self::make_quad_verts(
                    g_rect,
                    Vec2::new(glyph.u0, glyph.v0),
                    Vec2::new(glyph.u1, glyph.v1),
                    color,
                    g_rect,
                    [0.0, 0.0, MODE_GLYPH, 0.0],
                    [0.0; 4],
                    [0.0; 4],
                    [0.0; 4],
                );
                self.push_quad(verts);
            }
            cursor_x += glyph.advance.round();
        }
        max_w.max(cursor_x - origin_x)
    }

    /// Draws single-line text optically centered BOTH horizontally and vertically inside `rect`.
    pub fn add_text_centered(
        &mut self,
        atlas: &mut FontAtlas,
        rect: Rect,
        size: f32,
        color: Color,
        text: &str,
    ) -> f32 {
        let pos = atlas.centered_text_pos(rect, text, size);
        self.add_text(atlas, pos, size, color, text)
    }

    /// Draws single-line text left-aligned at `x` and optically centered vertically on `center_y`.
    pub fn add_text_vcenter(
        &mut self,
        atlas: &mut FontAtlas,
        x: f32,
        center_y: f32,
        size: f32,
        color: Color,
        text: &str,
    ) -> f32 {
        let y = atlas.centered_text_y(center_y, size);
        self.add_text(atlas, Vec2::new(x, y), size, color, text)
    }

    /// Draws a filled convex polygon (for sliders, triangles, area fills beneath sparklines).
    pub fn add_triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        if color.a <= 0.001 {
            return;
        }
        let base = self.vertices.len() as u32;
        let col = color.to_array();
        let mk = |p: Vec2| UiVertex {
            pos: p.to_array(),
            uv: [0.5, 0.5],
            color: col,
            rect_center: [0.0; 2],
            rect_half: [0.0; 2],
            params0: [0.0, 0.0, MODE_SOLID, 0.0],
            params1: [0.0; 4],
            params2: [0.0; 4],
            params3: [0.0; 4],
        };
        self.vertices.extend_from_slice(&[mk(a), mk(b), mk(c)]);
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
        self.ensure_cmd(3);
    }

    /// Draws a solid vertical gradient quad strip under a sparkline curve.
    pub fn add_area_chart(&mut self, points: &[Vec2], baseline_y: f32, top_col: Color, bot_col: Color) {
        if points.len() < 2 {
            return;
        }
        for pair in points.windows(2) {
            let p0 = pair[0];
            let p1 = pair[1];
            let base = self.vertices.len() as u32;
            let mk = |p: Vec2, c: Color| UiVertex {
                pos: p.to_array(),
                uv: [0.5, 0.5],
                color: c.to_array(),
                rect_center: [0.0; 2],
                rect_half: [0.0; 2],
                params0: [0.0, 0.0, MODE_SOLID, 0.0],
                params1: [0.0; 4],
                params2: [0.0; 4],
                params3: [0.0; 4],
            };
            self.vertices.extend_from_slice(&[
                mk(p0, top_col),
                mk(p1, top_col),
                mk(Vec2::new(p1.x, baseline_y), bot_col),
                mk(Vec2::new(p0.x, baseline_y), bot_col),
            ]);
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            self.ensure_cmd(6);
        }
    }

    /// Draws a smooth crisp glass ripple inside a rounded control clip.
    pub fn add_ripple(&mut self, origin: Vec2, radius: f32, color: Color) {
        self.add_circle_filled(origin, radius, color);
    }
}

#[inline]
fn rects_close(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.5
        && (a.y - b.y).abs() < 0.5
        && (a.w - b.w).abs() < 0.5
        && (a.h - b.h).abs() < 0.5
}
