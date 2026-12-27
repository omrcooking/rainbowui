//! Dynamic multi-size glyph atlas powered by `fontdue`, with OS system font loading
//! and a guaranteed built-in 5×7 bitmap fallback font.

use std::collections::HashMap;
use std::path::Path;

/// Dimensions of the RGBA/R8 font atlas texture on the GPU.
pub const ATLAS_SIZE: u32 = 1024;

/// Cached UV & layout metrics for a single rasterized glyph.
#[derive(Debug, Clone, Copy)]
pub struct GlyphInfo {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub w: u32,
    pub h: u32,
    pub xmin: i32,
    pub ymin: i32,
    pub advance: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    ch: char,
    px_size_x2: u16,
}

/// CPU-backed dynamic glyph atlas uploaded lazily to the GPU whenever `dirty == true`.
pub struct FontAtlas {
    font: Option<fontdue::Font>,
    /// Tightly packed RGBA8 atlas (white RGB with glyph coverage in Alpha, or R8 mapped).
    /// Using RGBA8 ensures universal compatibility with both DX12 and Vulkan shaders.
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub dirty: bool,
    pen_x: u32,
    pen_y: u32,
    row_h: u32,
    cache: HashMap<GlyphKey, GlyphInfo>,
    pub font_name: String,
}

impl std::fmt::Debug for FontAtlas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontAtlas")
            .field("font_name", &self.font_name)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("cached_glyphs", &self.cache.len())
            .finish()
    }
}

impl Default for FontAtlas {
    fn default() -> Self {
        Self::new_system()
    }
}

impl FontAtlas {
    /// Creates a `FontAtlas` automatically loading a crisp OS UI font (Segoe UI / Arial on
    /// Windows, Noto Sans / DejaVu Sans on Linux) with a safe bitmap fallback.
    pub fn new_system() -> Self {
        let candidates: &[&str] = &[
            // Windows crisp Semibold UI font (strong, clear stems at 13–18px with zero thinness)
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\calibri.ttf",
            // Linux crisp Medium/Regular UI fonts
            "/usr/share/fonts/truetype/noto/NotoSans-Medium.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            // macOS (future)
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
        ];

        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                let name = Path::new(path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("system")
                    .to_string();
                if let Ok(atlas) = Self::from_bytes(&bytes, name) {
                    return atlas;
                }
            }
        }

        Self::new_fallback()
    }

    /// Loads a `FontAtlas` from raw TTF/OTF bytes.
    pub fn from_bytes(bytes: &[u8], name: impl Into<String>) -> Result<Self, &'static str> {
        let settings = fontdue::FontSettings {
            collection_index: 0,
            scale: 40.0,
            load_substitutions: true,
        };
        let font = fontdue::Font::from_bytes(bytes, settings)?;
        let mut atlas = Self::empty(name.into(), Some(font));
        atlas.write_white_pixel();
        Ok(atlas)
    }

    /// Returns the font's exact typographic ascent in pixels at `size`.
    pub fn ascent(&self, size: f32) -> f32 {
        let px = size.round().clamp(8.0, 72.0);
        if let Some(font) = &self.font {
            if let Some(m) = font.horizontal_line_metrics(px) {
                return m.ascent.ceil();
            }
        }
        (px * 0.82).ceil()
    }

    /// Returns the font's exact line height in pixels at `size`.
    pub fn line_height(&self, size: f32) -> f32 {
        let px = size.round().clamp(8.0, 72.0);
        if let Some(font) = &self.font {
            if let Some(m) = font.horizontal_line_metrics(px) {
                return m.new_line_size.ceil().max(px * 1.25);
            }
        }
        (px * 1.32).ceil()
    }

    /// Returns the true rasterized capital-letter height (`'H'`) at `size` so text
    /// can be optically centered vertically inside buttons, badges, checkboxes, and inputs.
    pub fn cap_height(&mut self, size: f32) -> f32 {
        let g = self.glyph('H', size);
        if g.h > 0 {
            g.h as f32
        } else {
            (size.round().clamp(8.0, 72.0) * 0.70).round()
        }
    }

    /// Computes the exact top-left `pos.y` to pass to `DrawList::add_text` so the visual
    /// cap-height center of a single line lands dead-center on `center_y`.
    pub fn centered_text_y(&mut self, center_y: f32, size: f32) -> f32 {
        let asc = self.ascent(size);
        let cap = self.cap_height(size);
        (center_y - asc + cap * 0.5).round()
    }

    /// Computes the exact top-left position so `text` is optically centered both
    /// horizontally and vertically inside `rect`.
    pub fn centered_text_pos(&mut self, rect: crate::math::Rect, text: &str, size: f32) -> crate::math::Vec2 {
        let (tw, _) = self.measure_text(text, size);
        let x = (rect.center().x - tw * 0.5).round();
        let y = self.centered_text_y(rect.center().y, size);
        crate::math::Vec2::new(x, y)
    }

    /// Creates a guaranteed dependency-free fallback bitmap font atlas.
    pub fn new_fallback() -> Self {
        let mut atlas = Self::empty("builtin-5x7".to_string(), None);
        atlas.write_white_pixel();
        atlas
    }

    fn empty(font_name: String, font: Option<fontdue::Font>) -> Self {
        let pixels = vec![0u8; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize];
        Self {
            font,
            pixels,
            width: ATLAS_SIZE,
            height: ATLAS_SIZE,
            dirty: true,
            pen_x: 4,
            pen_y: 4,
            row_h: 0,
            cache: HashMap::new(),
            font_name,
        }
    }

    /// Reserves pixel `(0, 0)..(2, 2)` as solid white for fallback untextured sampling.
    fn write_white_pixel(&mut self) {
        for y in 0..2 {
            for x in 0..2 {
                let idx = ((y * self.width + x) * 4) as usize;
                self.pixels[idx] = 255;
                self.pixels[idx + 1] = 255;
                self.pixels[idx + 2] = 255;
                self.pixels[idx + 3] = 255;
            }
        }
        self.dirty = true;
    }

    /// Measures text width & height in logical pixels at the requested font size.
    pub fn measure_text(&mut self, text: &str, size: f32) -> (f32, f32) {
        let mut w: f32 = 0.0;
        let mut max_w: f32 = 0.0;
        let mut lines = 1usize;
        for ch in text.chars() {
            if ch == '\n' {
                max_w = max_w.max(w);
                w = 0.0;
                lines += 1;
                continue;
            }
            w += self.glyph(ch, size).advance.round();
        }
        max_w = max_w.max(w);
        (max_w, lines as f32 * self.line_height(size))
    }

    /// Returns cached glyph metrics & UV coordinates, rasterizing at exact integer pixel
    /// sizes into the atlas on demand so every texel aligns 1:1 with the screen pixel grid.
    pub fn glyph(&mut self, ch: char, size: f32) -> GlyphInfo {
        let px_size = size.round().clamp(8.0, 72.0) as u16;
        let key = GlyphKey {
            ch,
            px_size_x2: px_size,
        };
        if let Some(&info) = self.cache.get(&key) {
            return info;
        }

        let actual_size = px_size as f32;
        let info = if let Some(font) = &self.font {
            let (metrics, bitmap) = font.rasterize(ch, actual_size);
            self.pack_glyph(
                metrics.width as u32,
                metrics.height as u32,
                metrics.xmin,
                metrics.ymin,
                metrics.advance_width,
                &bitmap,
            )
        } else {
            let (w, h, bitmap) = rasterize_fallback_5x7(ch, actual_size);
            self.pack_glyph(w, h, 0, 0, (w as f32) + actual_size * 0.14, &bitmap)
        };

        self.cache.insert(key, info);
        info
    }

    fn pack_glyph(
        &mut self,
        gw: u32,
        gh: u32,
        xmin: i32,
        ymin: i32,
        advance: f32,
        alpha_bitmap: &[u8],
    ) -> GlyphInfo {
        if gw == 0 || gh == 0 {
            return GlyphInfo {
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                w: 0,
                h: 0,
                xmin,
                ymin,
                advance,
            };
        }

        // 1px zeroed border around every glyph guarantees bilinear sampling never bleeds
        // from neighbors or clips anti-aliased edge pixels.
        let border = 1u32;
        let pad = 3u32;
        let cell_w = gw + border * 2;
        let cell_h = gh + border * 2;
        if self.pen_x + cell_w + pad >= self.width {
            self.pen_x = 4;
            self.pen_y += self.row_h + pad;
            self.row_h = 0;
        }
        if self.pen_y + cell_h + pad >= self.height {
            return GlyphInfo {
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                w: 0,
                h: 0,
                xmin,
                ymin,
                advance,
            };
        }

        let x0 = self.pen_x + border;
        let y0 = self.pen_y + border;
        for row in 0..gh {
            for col in 0..gw {
                let a = alpha_bitmap[(row * gw + col) as usize];
                let dst = (((y0 + row) * self.width + (x0 + col)) * 4) as usize;
                self.pixels[dst] = 255;
                self.pixels[dst + 1] = 255;
                self.pixels[dst + 2] = 255;
                self.pixels[dst + 3] = a;
            }
        }

        self.pen_x += cell_w + pad;
        self.row_h = self.row_h.max(cell_h);
        self.dirty = true;

        let inv_w = 1.0 / self.width as f32;
        let inv_h = 1.0 / self.height as f32;
        GlyphInfo {
            u0: x0 as f32 * inv_w,
            v0: y0 as f32 * inv_h,
            u1: (x0 + gw) as f32 * inv_w,
            v1: ((y0 + gh) as f32) * inv_h,
            w: gw,
            h: gh,
            xmin,
            ymin,
            advance,
        }
    }
}

/// Minimal fallback 5×7 ASCII bitmap rasterizer so `rainbowui` always renders legible text
/// even in bare containers with no installed TTF fonts.
fn rasterize_fallback_5x7(ch: char, size: f32) -> (u32, u32, Vec<u8>) {
    if ch == ' ' {
        return (0, 0, Vec::new());
    }
    let scale = (size / 9.0).round().max(1.0) as u32;
    let w = 5 * scale;
    let h = 7 * scale;
    let mut out = vec![0u8; (w * h) as usize];
    let bits: [u8; 7] = match ch.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' | '0' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        _ => [0b11111, 0b10001, 0b10101, 0b10101, 0b10001, 0b10001, 0b11111],
    };
    for (row, mask) in bits.iter().enumerate() {
        for col in 0..5 {
            if (mask >> (4 - col)) & 1 == 1 {
                for sy in 0..scale {
                    for sx in 0..scale {
                        let px = col as u32 * scale + sx;
                        let py = row as u32 * scale + sy;
                        out[(py * w + px) as usize] = 255;
                    }
                }
            }
        }
    }
    (w, h, out)
}
