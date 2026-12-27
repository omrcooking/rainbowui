//! Immediate-mode layout container stack (vertical, horizontal, grid, scroll areas).

use crate::math::{Rect, Vec2};

/// Flow direction inside a layout container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutDir {
    Vertical,
    Horizontal,
}

/// Active container frame controlling automatic widget placement.
#[derive(Debug, Clone)]
pub struct LayoutFrame {
    pub bounds: Rect,
    pub cursor: Vec2,
    pub max_extent: Vec2,
    pub dir: LayoutDir,
    pub spacing: f32,
    pub line_height: f32,
    pub scroll_y: f32,
}

impl LayoutFrame {
    pub fn new(bounds: Rect, dir: LayoutDir, spacing: f32, scroll_y: f32) -> Self {
        Self {
            bounds,
            cursor: Vec2::new(bounds.x, bounds.y - scroll_y),
            max_extent: Vec2::new(bounds.x, bounds.y),
            dir,
            spacing,
            line_height: 0.0,
            scroll_y,
        }
    }

    /// Allocates a widget rectangle of `size` and advances the layout cursor.
    pub fn allocate(&mut self, size: Vec2) -> Rect {
        let w = if size.x <= 0.0 {
            self.available_width()
        } else {
            size.x
        };
        let rect = Rect::new(self.cursor.x, self.cursor.y, w, size.y);
        match self.dir {
            LayoutDir::Vertical => {
                self.cursor.y += size.y + self.spacing;
                self.max_extent.x = self.max_extent.x.max(rect.right());
                self.max_extent.y = self.max_extent.y.max(rect.bottom() + self.scroll_y);
            }
            LayoutDir::Horizontal => {
                self.cursor.x += w + self.spacing;
                self.line_height = self.line_height.max(size.y);
                self.max_extent.x = self.max_extent.x.max(rect.right());
                self.max_extent.y = self.max_extent.y.max(rect.bottom() + self.scroll_y);
            }
        }
        rect
    }

    /// Remaining width from the current cursor to the container's right edge.
    #[inline]
    pub fn available_width(&self) -> f32 {
        (self.bounds.right() - self.cursor.x).max(20.0)
    }

    /// Remaining height from the current cursor to the container's bottom edge.
    #[inline]
    pub fn available_height(&self) -> f32 {
        (self.bounds.bottom() - self.cursor.y).max(0.0)
    }

    /// Total content height emitted so far (independent of scroll offset).
    #[inline]
    pub fn content_height(&self) -> f32 {
        (self.max_extent.y - self.bounds.y).max(0.0)
    }
}
