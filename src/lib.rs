//! # `rainbowui`
//!
//! An immediate-mode (ImGui-style) Rust UI engine with rich spring/easing animations
//! and genuine optical **Liquid Glass** rendering built-in:
//!
//! - **Windows**: DirectX 12 via [`siftx12`](https://crates.io/crates/siftx12)
//! - **Linux**: Vulkan 1.0–1.3 via [`siftvulkan`](https://crates.io/crates/siftvulkan)
//! - **macOS / Metal**: Not supported yet
//!
//! Every frame redraws the entire UI from scratch with zero retained widget trees,
//! while smooth springs, hover states, ripples, scrolling inertia, and sliding glass
//! indicators persist automatically via [`AnimStore`].

pub mod anim;
pub mod app;
pub mod backend;
pub mod context;
pub mod draw;
pub mod ffi;
pub mod font;
pub mod icons;
pub mod id;
pub mod input;
pub mod layout;
pub mod math;
pub mod media;
pub mod style;
pub mod theme;
pub mod widgets;
pub mod widgets_extra;
pub mod widgets_pro;

pub use anim::{AnimStore, Easing, Ripple, SpringConfig, SpringState};
pub use app::{AppConfig, run};
pub use backend::{
    BackendError, BackendInfo, BackendKind, GraphicsBackend, PreferredBackend, default_backend_kind,
};
pub use context::{Context, Response, Toast, WindowState};
pub use draw::{DrawCmd, DrawList, UiVertex};
pub use font::FontAtlas;
pub use id::Id;
pub use input::{InputState, Key, Modifiers, MouseButton};
pub use math::{Color, Padding, Rect, Vec2};
pub use media::{MediaAtlas, MediaHandle, VideoFrame, VideoPlayer};
pub use style::{
    Align, BoxModel, FrameStats, Justify, Margin, StyleStack, ThemeExt, UiDensity, WidgetStyle,
    fuzzy_filter, fuzzy_match, fuzzy_score, spectrum,
};
pub use theme::{GlassMaterial, Theme, ThemePreset};
pub use widgets::ButtonVariant;
pub use widgets_extra::{AlertKind, CommandItem, DonutSlice, PresenceStatus, TimelineItem};
pub use widgets_pro::{
    ChartSeries, ListGroup, ListRow, LogEntry, LogLevel, PropertyItem, ReorderAction, SortOrder,
    TreeEntry,
};

/// Convenient prelude exporting all common `rainbowui` types and widgets.
pub mod prelude {
    pub use crate::anim::{Easing, SpringConfig};
    pub use crate::app::{AppConfig, run};
    pub use crate::context::Context;
    pub use crate::icons;
    pub use crate::math::{Color, Padding, Rect, Vec2};
    pub use crate::media::{MediaHandle, VideoPlayer};
    pub use crate::style::{
        Align, BoxModel, FrameStats, Justify, Margin, ThemeExt, UiDensity, WidgetStyle,
        fuzzy_filter, fuzzy_match, fuzzy_score, spectrum,
    };
    pub use crate::theme::{GlassMaterial, Theme, ThemePreset};
    pub use crate::widgets::{self, ButtonVariant};
    pub use crate::widgets_extra::{
        self, AlertKind, CommandItem, DonutSlice, PresenceStatus, TimelineItem,
    };
    pub use crate::widgets_pro::{
        self, ChartSeries, ListGroup, ListRow, LogEntry, LogLevel, PropertyItem, ReorderAction,
        SortOrder, TreeEntry,
    };
}
