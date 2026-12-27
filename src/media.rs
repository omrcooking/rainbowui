//! Unified GPU Media Atlas for SVG vector icons (`resvg`), raster images
//! (PNG / JPEG / WebP / GIF / BMP via `image`), and live streaming Video frames.
//!
//! Uses **dirty bounding-box tracking** (`dirty_rect`) so updating a 32×32 icon or a
//! 384×216 video frame uploads only the changed sub-region instead of the entire atlas.

use std::collections::HashMap;
use std::path::Path;

use crate::id::Id;

/// Dimensions of the single GPU RGBA8 media atlas texture (`t3`).
/// `1024×1024×4 = 4 MB` — 4× less RAM than 2048×2048 while fitting SVG icons, images, and video.
pub const MEDIA_ATLAS_SIZE: u32 = 1024;

/// Axis-aligned pixel region `(x, y, w, h)` modified since the last GPU upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirtyRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl DirtyRect {
    pub fn union(self, other: Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = (self.x + self.w).max(other.x + other.w);
        let y1 = (self.y + self.h).max(other.y + other.h);
        Self {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }
}

/// Cached UV & pixel rectangle of an entry inside [`MediaAtlas`].
#[derive(Debug, Clone, Copy, Default)]
pub struct MediaHandle {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

impl MediaHandle {
    #[inline]
    pub const fn is_valid(self) -> bool {
        self.w > 0 && self.h > 0
    }
}

/// CPU-backed RGBA8 shelf-packed texture atlas uploaded lazily via dirty sub-rect copies.
pub struct MediaAtlas {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub dirty: bool,
    pub dirty_rect: Option<DirtyRect>,
    pen_x: u32,
    pen_y: u32,
    row_h: u32,
    entries: HashMap<Id, MediaHandle>,
}

impl std::fmt::Debug for MediaAtlas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaAtlas")
            .field("size", &(self.width, self.height))
            .field("entries", &self.entries.len())
            .finish()
    }
}

impl Default for MediaAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaAtlas {
    pub fn new() -> Self {
        Self {
            pixels: vec![0u8; (MEDIA_ATLAS_SIZE * MEDIA_ATLAS_SIZE * 4) as usize],
            width: MEDIA_ATLAS_SIZE,
            height: MEDIA_ATLAS_SIZE,
            dirty: false,
            dirty_rect: None,
            pen_x: 2,
            pen_y: 2,
            row_h: 0,
            entries: HashMap::new(),
        }
    }

    #[inline]
    pub fn get(&self, id: Id) -> Option<MediaHandle> {
        self.entries.get(&id).copied()
    }

    /// Marks the atlas clean after the GPU backend uploads `dirty_rect`.
    #[inline]
    pub fn clear_dirty(&mut self) {
        self.dirty = false;
        self.dirty_rect = None;
    }

    fn mark_dirty(&mut self, rect: DirtyRect) {
        self.dirty = true;
        self.dirty_rect = Some(match self.dirty_rect {
            Some(prev) => prev.union(rect),
            None => rect,
        });
    }

    /// Allocates (or reuses in-place) a slot in the atlas and writes tightly-packed RGBA8 pixels.
    pub fn upload_rgba(&mut self, id: Id, width: u32, height: u32, rgba: &[u8]) -> Option<MediaHandle> {
        if width == 0 || height == 0 {
            return None;
        }
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        if rgba.len() < expected {
            return None;
        }

        // Reuse existing slot in-place when dimensions match (zero churn for streaming video!)
        if let Some(&existing) = self.entries.get(&id) {
            if existing.w == width && existing.h == height {
                self.blit_rgba(existing.x, existing.y, width, height, rgba);
                return Some(existing);
            }
        }

        let border = 1u32;
        let pad = 3u32;
        let cell_w = width + border * 2;
        let cell_h = height + border * 2;
        if cell_w + pad >= self.width || cell_h + pad >= self.height {
            return None;
        }

        if self.pen_x + cell_w + pad >= self.width {
            self.pen_x = 2;
            self.pen_y += self.row_h + pad;
            self.row_h = 0;
        }
        if self.pen_y + cell_h + pad >= self.height {
            return None;
        }

        let x0 = self.pen_x + border;
        let y0 = self.pen_y + border;
        self.blit_rgba(x0, y0, width, height, rgba);

        self.pen_x += cell_w + pad;
        self.row_h = self.row_h.max(cell_h);

        let inv_w = 1.0 / self.width as f32;
        let inv_h = 1.0 / self.height as f32;
        let handle = MediaHandle {
            x: x0,
            y: y0,
            w: width,
            h: height,
            u0: x0 as f32 * inv_w,
            v0: y0 as f32 * inv_h,
            u1: (x0 + width) as f32 * inv_w,
            v1: (y0 + height) as f32 * inv_h,
        };
        self.entries.insert(id, handle);
        Some(handle)
    }

    fn blit_rgba(&mut self, x0: u32, y0: u32, w: u32, h: u32, rgba: &[u8]) {
        let row_bytes = (w * 4) as usize;
        for row in 0..h {
            let src_off = row as usize * row_bytes;
            let dst_off = (((y0 + row) * self.width + x0) * 4) as usize;
            self.pixels[dst_off..dst_off + row_bytes]
                .copy_from_slice(&rgba[src_off..src_off + row_bytes]);
        }
        self.mark_dirty(DirtyRect {
            x: x0,
            y: y0,
            w,
            h,
        });
    }

    /// Rasterizes an inline SVG string via `resvg` at exact pixel size `(size_px × size_px)`.
    pub fn load_svg(&mut self, svg_src: &str, size_px: u32) -> Option<MediaHandle> {
        let sz = size_px.clamp(8, 256);
        let id = Id::new("svg").with(svg_src).with_index(sz as usize);
        if let Some(h) = self.entries.get(&id).copied() {
            return Some(h);
        }
        let rgba = rasterize_svg(svg_src.as_bytes(), sz, sz)?;
        self.upload_rgba(id, sz, sz, &rgba)
    }

    /// Loads & rasterizes an SVG file from disk.
    pub fn load_svg_file(&mut self, path: impl AsRef<Path>, size_px: u32) -> Option<MediaHandle> {
        let p = path.as_ref();
        let sz = size_px.clamp(8, 256);
        let id = Id::new("svg_file")
            .with(&p.to_string_lossy())
            .with_index(sz as usize);
        if let Some(h) = self.entries.get(&id).copied() {
            return Some(h);
        }
        let bytes = std::fs::read(p).ok()?;
        let rgba = rasterize_svg(&bytes, sz, sz)?;
        self.upload_rgba(id, sz, sz, &rgba)
    }

    /// Decodes a PNG/JPEG/WebP/BMP/GIF image from memory bytes (auto-downscales to `max_dim`).
    pub fn load_image_bytes(
        &mut self,
        id: Id,
        bytes: &[u8],
        max_dim: u32,
    ) -> Option<MediaHandle> {
        if let Some(h) = self.entries.get(&id).copied() {
            return Some(h);
        }
        let img = image::load_from_memory(bytes).ok()?;
        let resized = if max_dim > 0 && (img.width() > max_dim || img.height() > max_dim) {
            img.resize(max_dim, max_dim, image::imageops::FilterType::CatmullRom)
        } else {
            img
        };
        let rgba = resized.to_rgba8();
        self.upload_rgba(id, rgba.width(), rgba.height(), rgba.as_raw())
    }

    /// Decodes a PNG/JPEG/WebP/BMP/GIF image from disk (cached by path).
    pub fn load_image_file(&mut self, path: impl AsRef<Path>, max_dim: u32) -> Option<MediaHandle> {
        let p = path.as_ref();
        let id = Id::new("img_file")
            .with(&p.to_string_lossy())
            .with_index(max_dim as usize);
        if let Some(h) = self.entries.get(&id).copied() {
            return Some(h);
        }
        let bytes = std::fs::read(p).ok()?;
        self.load_image_bytes(id, &bytes, max_dim)
    }
}

/// Rasterizes raw SVG bytes into straight RGBA8 pixels via `resvg`.
pub fn rasterize_svg(svg_bytes: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg_bytes, &opt).ok()?;
    let size = tree.size();
    let sx = width as f32 / size.width().max(1.0);
    let sy = height as f32 / size.height().max(1.0);
    let scale = sx.min(sy);
    let tx = (width as f32 - size.width() * scale) * 0.5;
    let ty = (height as f32 - size.height() * scale) * 0.5;

    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    let tf = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, tf, &mut pixmap.as_mut());

    let mut out = pixmap.take();
    for px in out.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            let inv = 255.0 / a as f32;
            px[0] = (px[0] as f32 * inv).min(255.0) as u8;
            px[1] = (px[1] as f32 * inv).min(255.0) as u8;
            px[2] = (px[2] as f32 * inv).min(255.0) as u8;
        }
    }
    Some(out)
}

// =============================================================================
// VIDEO PLAYER
// =============================================================================

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub duration_secs: f32,
}

#[derive(Debug, Clone)]
pub struct VideoPlayer {
    pub id: Id,
    pub width: u32,
    pub height: u32,
    pub frames: Vec<VideoFrame>,
    pub playing: bool,
    pub looping: bool,
    pub muted: bool,
    pub speed: f32,
    pub position_secs: f32,
    pub duration_secs: f32,
    pub title: String,
    procedural_demo: bool,
    live_rgba: Vec<u8>,
    last_uploaded_frame: Option<usize>,
    procedural_accum: f32,
}

impl VideoPlayer {
    pub fn new_stream(title: impl Into<String>, width: u32, height: u32) -> Self {
        let t = title.into();
        let w = width.max(1);
        let h = height.max(1);
        Self {
            id: Id::new("video").with(&t),
            width: w,
            height: h,
            frames: Vec::new(),
            playing: true,
            looping: true,
            muted: false,
            speed: 1.0,
            position_secs: 0.0,
            duration_secs: 0.0,
            title: t,
            procedural_demo: false,
            live_rgba: vec![0u8; (w * h * 4) as usize],
            last_uploaded_frame: None,
            procedural_accum: 0.0,
        }
    }

    pub fn demo_clip(title: impl Into<String>, width: u32, height: u32) -> Self {
        let mut vp = Self::new_stream(title, width, height);
        vp.procedural_demo = true;
        vp.duration_secs = 8.0;
        vp
    }

    pub fn from_gif_file(path: impl AsRef<Path>, max_dim: u32) -> Option<Self> {
        let p = path.as_ref();
        let bytes = std::fs::read(p).ok()?;
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("clip.gif")
            .to_string();
        Self::from_gif_bytes(name, &bytes, max_dim)
    }

    pub fn from_gif_bytes(title: impl Into<String>, bytes: &[u8], max_dim: u32) -> Option<Self> {
        use image::AnimationDecoder;
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
        let raw_frames = decoder.into_frames().collect_frames().ok()?;
        if raw_frames.is_empty() {
            return None;
        }
        let mut frames = Vec::with_capacity(raw_frames.len());
        let mut total = 0.0_f32;
        let mut out_w = 1u32;
        let mut out_h = 1u32;
        for f in raw_frames {
            let delay = f.delay().numer_denom_ms();
            let dur = ((delay.0 as f32 / delay.1.max(1) as f32) / 1000.0).max(0.02);
            let buf = f.into_buffer();
            let dyn_img = image::DynamicImage::ImageRgba8(buf);
            let resized = if max_dim > 0 && (dyn_img.width() > max_dim || dyn_img.height() > max_dim)
            {
                dyn_img.resize(max_dim, max_dim, image::imageops::FilterType::Triangle)
            } else {
                dyn_img
            };
            let rgba = resized.to_rgba8();
            out_w = rgba.width();
            out_h = rgba.height();
            frames.push(VideoFrame {
                width: out_w,
                height: out_h,
                rgba: rgba.into_raw(),
                duration_secs: dur,
            });
            total += dur;
        }
        let mut vp = Self::new_stream(title, out_w, out_h);
        vp.frames = frames;
        vp.duration_secs = total.max(0.05);
        Some(vp)
    }

    pub fn push_frame(&mut self, width: u32, height: u32, rgba: Vec<u8>) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;
        self.live_rgba = rgba;
        self.last_uploaded_frame = Some(usize::MAX);
    }

    pub fn tick_and_upload(&mut self, dt: f32, atlas: &mut MediaAtlas) -> Option<MediaHandle> {
        if self.playing {
            self.position_secs += dt.max(0.0) * self.speed.clamp(0.1, 4.0);
            if self.duration_secs > 0.0 && self.position_secs >= self.duration_secs {
                if self.looping {
                    self.position_secs %= self.duration_secs;
                } else {
                    self.position_secs = self.duration_secs;
                    self.playing = false;
                }
            }
        }

        if self.procedural_demo {
            self.procedural_accum += dt;
            if self.last_uploaded_frame.is_none() || (self.playing && self.procedural_accum >= (1.0 / 24.0)) {
                self.procedural_accum = 0.0;
                render_demo_frame(
                    &mut self.live_rgba,
                    self.width,
                    self.height,
                    self.position_secs,
                );
                self.last_uploaded_frame = Some(0);
                return atlas.upload_rgba(self.id, self.width, self.height, &self.live_rgba);
            }
            return atlas.get(self.id);
        }

        if !self.frames.is_empty() {
            let mut acc = 0.0_f32;
            let mut idx = self.frames.len() - 1;
            for (i, f) in self.frames.iter().enumerate() {
                acc += f.duration_secs;
                if self.position_secs <= acc {
                    idx = i;
                    break;
                }
            }
            if self.last_uploaded_frame != Some(idx) {
                let f = &self.frames[idx];
                self.last_uploaded_frame = Some(idx);
                return atlas.upload_rgba(self.id, f.width, f.height, &f.rgba);
            }
            return atlas.get(self.id);
        }

        if self.last_uploaded_frame == Some(usize::MAX) {
            self.last_uploaded_frame = Some(0);
            return atlas.upload_rgba(self.id, self.width, self.height, &self.live_rgba);
        }
        atlas.get(self.id)
    }

    pub fn seek(&mut self, seconds: f32) {
        self.position_secs = seconds.clamp(0.0, self.duration_secs.max(0.0));
        self.last_uploaded_frame = None;
    }

    pub fn format_time(secs: f32) -> String {
        let total = secs.max(0.0).floor() as u32;
        let m = total / 60;
        let s = total % 60;
        format!("{m:02}:{s:02}")
    }
}

fn render_demo_frame(out: &mut [u8], w: u32, h: u32, t: f32) {
    let wf = w as f32;
    let hf = h as f32;
    let inv_w = 1.0 / wf;
    let inv_h = 1.0 / hf;
    let aspect = wf * inv_h;
    let phase = (t / 8.0) * std::f32::consts::TAU;
    let cx = 0.24 * phase.cos();
    let cy = 0.14 * (phase * 2.0).sin();
    let sweep_x = ((t * 0.25).fract() * wf) as u32;
    let ldx = (phase * 1.5).cos() * 0.6;
    let ldy = (phase * 1.5).sin() * 0.4;
    let r_sq = 0.20 * 0.20;
    let inv_r = 1.0 / 0.20;

    for y in 0..h {
        let v = y as f32 * inv_h;
        let dy = v - 0.5 - cy;
        let dy2 = dy * dy;
        let row_grid = (y & 31) == 0;
        let row_tick = y < 18 || y + 18 >= h;
        let by = y < 3 || y + 3 >= h;
        let base_row = 0.085 + 0.03 * (1.0 - v);
        let row_off = (y * w * 4) as usize;

        for x in 0..w {
            let mut luma = base_row;
            if row_grid || (x & 31) == 0 {
                luma += 0.045;
            }
            let dx = (x as f32 * inv_w - 0.5) * aspect - cx;
            let d2 = dx * dx + dy2;
            if d2 < r_sq {
                let nz = (1.0 - d2 / r_sq).max(0.0).sqrt();
                let ndotl = (dx * inv_r * ldx + dy * inv_r * ldy + nz * 0.72).max(0.0);
                luma = 0.18 + 0.62 * ndotl;
            } else if d2 > 0.252 * 0.252 && d2 < 0.268 * 0.268 {
                luma = 0.55;
            }
            if x.abs_diff(sweep_x) <= 1 {
                luma = 0.42;
            }
            if ((x < 3 || x + 3 >= w) && row_tick) || (by && (x < 18 || x + 18 >= w)) {
                luma = 0.52;
            }
            let val = (luma.clamp(0.0, 1.0) * 255.0) as u8;
            let idx = row_off + (x * 4) as usize;
            out[idx] = val;
            out[idx + 1] = val;
            out[idx + 2] = val.saturating_add(val >> 6);
            out[idx + 3] = 255;
        }
    }
}
