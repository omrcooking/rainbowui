//! Theme presets and toggleable Liquid Glass material configuration.
//! Clean, restrained, architectural palettes with zero neon gradients.

use crate::math::{Color, Padding};

/// Curated neutral visual presets (8 total).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreset {
    /// Matte charcoal graphite with crisp silver-white accent (default).
    Graphite,
    /// Clean daylight paper surface with deep ink accent.
    Paper,
    /// Warm architectural stone with subtle sand accent.
    Stone,
    /// Muted matte sage-neutral studio palette.
    Sage,
    /// True OLED deep obsidian neutral.
    Obsidian,
    /// Cool architectural slate studio surface.
    Slate,
    /// Warm sunlit sand/linen light theme.
    Sand,
    /// Crisp Nordic overcast neutral theme.
    Nordic,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 8] = [
        Self::Graphite,
        Self::Paper,
        Self::Stone,
        Self::Sage,
        Self::Obsidian,
        Self::Slate,
        Self::Sand,
        Self::Nordic,
    ];

    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            Self::Graphite => "Graphite",
            Self::Paper => "Paper",
            Self::Stone => "Stone",
            Self::Sage => "Sage",
            Self::Obsidian => "Obsidian",
            Self::Slate => "Slate",
            Self::Sand => "Sand",
            Self::Nordic => "Nordic",
        }
    }
}

/// Physical & optical parameters driving the real Liquid Glass shader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassMaterial {
    /// Frosted blur mix amount (`0.0` = crystal clear, `1.0` = heavy frost).
    pub frost: f32,
    /// Snell-like edge refraction displacement in pixels.
    pub refraction: f32,
    /// Subtle optical RGB edge dispersion along the curved bevel.
    pub chromatic_aberration: f32,
    /// Directional specular highlight intensity.
    pub specular: f32,
    /// Fresnel grazing rim intensity.
    pub fresnel: f32,
    /// Saturation/vibrancy adjustment applied to refracted background colors.
    pub vibrancy: f32,
    /// Optical bevel thickness in pixels (controls curved meniscus width).
    pub bevel_width: f32,
    /// Ambient drop shadow softness/opacity.
    pub shadow_alpha: f32,
    /// Shadow vertical offset in pixels.
    pub shadow_offset_y: f32,
    /// Shadow blur radius in pixels.
    pub shadow_spread: f32,
    /// Glass tint color (alpha controls tint opacity over refracted light).
    pub tint: Color,
    /// Crisp inner hairline border color.
    pub border_color: Color,
}

impl Default for GlassMaterial {
    fn default() -> Self {
        Self {
            frost: 0.65,
            refraction: 20.0,
            chromatic_aberration: 0.15,
            specular: 0.55,
            fresnel: 0.45,
            vibrancy: 1.05,
            bevel_width: 22.0,
            shadow_alpha: 0.34,
            shadow_offset_y: 8.0,
            shadow_spread: 20.0,
            tint: Color::rgba(0.11, 0.115, 0.125, 0.52),
            border_color: Color::rgba(1.0, 1.0, 1.0, 0.14),
        }
    }
}

/// Complete design system tokens for `rainbowui`.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub preset: ThemePreset,
    /// Master switch to enable or disable real optical Liquid Glass morphism.
    /// When `false`, all surfaces render as crisp, solid, opaque matte panels
    /// and GPU blur passes are skipped.
    pub glass_enabled: bool,
    pub background: Color,
    pub surface_solid: Color,
    pub panel_solid: Color,
    pub popup_solid: Color,
    pub border_solid: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub surface_glass: GlassMaterial,
    pub panel_glass: GlassMaterial,
    pub control_glass: GlassMaterial,
    pub popup_glass: GlassMaterial,
    pub control_bg: Color,
    pub control_bg_hover: Color,
    pub control_bg_active: Color,
    pub backdrop_style: u32,
    pub rounding_window: f32,
    pub rounding_card: f32,
    pub rounding_control: f32,
    pub item_spacing: f32,
    pub window_padding: Padding,
    pub font_size: f32,
    pub heading_size: f32,
    pub title_size: f32,
    pub caption_size: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::from_preset(ThemePreset::Graphite)
    }
}

impl Theme {
    pub fn from_preset(preset: ThemePreset) -> Self {
        match preset {
            ThemePreset::Graphite => Self {
                preset,
                glass_enabled: true,
                background: Color::hex(0x111214),
                surface_solid: Color::hex(0x191B1E),
                panel_solid: Color::hex(0x212327),
                popup_solid: Color::hex(0x1D1F23),
                border_solid: Color::rgba(1.0, 1.0, 1.0, 0.09),
                accent: Color::hex(0xE4E4E7),
                accent_text: Color::hex(0x111214),
                success: Color::hex(0x3F9F6D),
                warning: Color::hex(0xC99A3B),
                danger: Color::hex(0xC94F4F),
                text_primary: Color::rgba(0.95, 0.95, 0.96, 0.96),
                text_secondary: Color::rgba(0.70, 0.71, 0.74, 0.85),
                text_muted: Color::rgba(0.50, 0.51, 0.55, 0.75),
                surface_glass: GlassMaterial {
                    frost: 0.68,
                    refraction: 22.0,
                    chromatic_aberration: 0.12,
                    specular: 0.55,
                    fresnel: 0.48,
                    vibrancy: 1.04,
                    bevel_width: 24.0,
                    shadow_alpha: 0.42,
                    shadow_offset_y: 10.0,
                    shadow_spread: 24.0,
                    tint: Color::rgba(0.10, 0.105, 0.115, 0.56),
                    border_color: Color::rgba(1.0, 1.0, 1.0, 0.15),
                },
                panel_glass: GlassMaterial {
                    frost: 0.54,
                    refraction: 14.0,
                    chromatic_aberration: 0.08,
                    specular: 0.40,
                    fresnel: 0.36,
                    vibrancy: 1.02,
                    bevel_width: 16.0,
                    shadow_alpha: 0.20,
                    shadow_offset_y: 3.0,
                    shadow_spread: 10.0,
                    tint: Color::rgba(0.16, 0.17, 0.19, 0.44),
                    border_color: Color::rgba(1.0, 1.0, 1.0, 0.11),
                },
                control_glass: GlassMaterial {
                    frost: 0.42,
                    refraction: 10.0,
                    chromatic_aberration: 0.05,
                    specular: 0.45,
                    fresnel: 0.38,
                    vibrancy: 1.02,
                    bevel_width: 12.0,
                    shadow_alpha: 0.16,
                    shadow_offset_y: 2.0,
                    shadow_spread: 6.0,
                    tint: Color::rgba(0.22, 0.23, 0.25, 0.55),
                    border_color: Color::rgba(1.0, 1.0, 1.0, 0.14),
                },
                popup_glass: GlassMaterial {
                    frost: 0.76,
                    refraction: 24.0,
                    chromatic_aberration: 0.14,
                    specular: 0.60,
                    fresnel: 0.52,
                    vibrancy: 1.06,
                    bevel_width: 24.0,
                    shadow_alpha: 0.50,
                    shadow_offset_y: 14.0,
                    shadow_spread: 32.0,
                    tint: Color::rgba(0.11, 0.115, 0.125, 0.64),
                    border_color: Color::rgba(1.0, 1.0, 1.0, 0.18),
                },
                control_bg: Color::rgba(1.0, 1.0, 1.0, 0.06),
                control_bg_hover: Color::rgba(1.0, 1.0, 1.0, 0.11),
                control_bg_active: Color::rgba(1.0, 1.0, 1.0, 0.16),
                backdrop_style: 0,
                rounding_window: 14.0,
                rounding_card: 10.0,
                rounding_control: 7.0,
                item_spacing: 9.0,
                window_padding: Padding::all(16.0),
                font_size: 15.0,
                heading_size: 18.0,
                title_size: 15.0,
                caption_size: 13.0,
            },
            ThemePreset::Paper => Self {
                preset,
                glass_enabled: true,
                background: Color::hex(0xECECE8),
                surface_solid: Color::hex(0xF7F7F4),
                panel_solid: Color::hex(0xEEEEEA),
                popup_solid: Color::hex(0xFFFFFF),
                border_solid: Color::rgba(0.08, 0.08, 0.09, 0.12),
                accent: Color::hex(0x1F2023),
                accent_text: Color::hex(0xFFFFFF),
                success: Color::hex(0x2F7D57),
                warning: Color::hex(0xA67B24),
                danger: Color::hex(0xB44040),
                text_primary: Color::rgba(0.09, 0.09, 0.10, 0.96),
                text_secondary: Color::rgba(0.28, 0.29, 0.31, 0.85),
                text_muted: Color::rgba(0.45, 0.46, 0.49, 0.78),
                surface_glass: GlassMaterial {
                    frost: 0.72,
                    refraction: 20.0,
                    chromatic_aberration: 0.10,
                    specular: 0.58,
                    fresnel: 0.45,
                    vibrancy: 1.02,
                    bevel_width: 24.0,
                    shadow_alpha: 0.14,
                    shadow_offset_y: 8.0,
                    shadow_spread: 24.0,
                    tint: Color::rgba(0.96, 0.96, 0.94, 0.62),
                    border_color: Color::rgba(0.08, 0.08, 0.10, 0.16),
                },
                panel_glass: GlassMaterial {
                    frost: 0.56,
                    refraction: 12.0,
                    chromatic_aberration: 0.06,
                    specular: 0.42,
                    fresnel: 0.34,
                    vibrancy: 1.0,
                    bevel_width: 16.0,
                    shadow_alpha: 0.08,
                    shadow_offset_y: 2.0,
                    shadow_spread: 10.0,
                    tint: Color::rgba(0.94, 0.94, 0.92, 0.52),
                    border_color: Color::rgba(0.08, 0.08, 0.10, 0.12),
                },
                control_glass: GlassMaterial {
                    frost: 0.44,
                    refraction: 8.0,
                    chromatic_aberration: 0.04,
                    specular: 0.40,
                    fresnel: 0.32,
                    vibrancy: 1.0,
                    bevel_width: 12.0,
                    shadow_alpha: 0.07,
                    shadow_offset_y: 1.5,
                    shadow_spread: 6.0,
                    tint: Color::rgba(1.0, 1.0, 1.0, 0.64),
                    border_color: Color::rgba(0.08, 0.08, 0.10, 0.14),
                },
                popup_glass: GlassMaterial {
                    frost: 0.78,
                    refraction: 22.0,
                    chromatic_aberration: 0.12,
                    specular: 0.62,
                    fresnel: 0.48,
                    vibrancy: 1.02,
                    bevel_width: 24.0,
                    shadow_alpha: 0.20,
                    shadow_offset_y: 12.0,
                    shadow_spread: 32.0,
                    tint: Color::rgba(0.98, 0.98, 0.96, 0.72),
                    border_color: Color::rgba(0.08, 0.08, 0.10, 0.18),
                },
                control_bg: Color::rgba(0.06, 0.06, 0.08, 0.06),
                control_bg_hover: Color::rgba(0.06, 0.06, 0.08, 0.11),
                control_bg_active: Color::rgba(0.06, 0.06, 0.08, 0.17),
                backdrop_style: 1,
                rounding_window: 14.0,
                rounding_card: 10.0,
                rounding_control: 7.0,
                item_spacing: 9.0,
                window_padding: Padding::all(16.0),
                font_size: 15.0,
                heading_size: 18.0,
                title_size: 15.0,
                caption_size: 13.0,
            },
            ThemePreset::Stone => Self {
                preset,
                glass_enabled: true,
                background: Color::hex(0x181614),
                surface_solid: Color::hex(0x211F1C),
                panel_solid: Color::hex(0x2A2724),
                popup_solid: Color::hex(0x24211E),
                border_solid: Color::rgba(0.98, 0.94, 0.88, 0.10),
                accent: Color::hex(0xD4B896),
                accent_text: Color::hex(0x181614),
                success: Color::hex(0x5E9E6E),
                warning: Color::hex(0xCFA047),
                danger: Color::hex(0xC9594D),
                text_primary: Color::rgba(0.96, 0.94, 0.91, 0.96),
                text_secondary: Color::rgba(0.75, 0.72, 0.67, 0.84),
                text_muted: Color::rgba(0.56, 0.53, 0.49, 0.74),
                surface_glass: GlassMaterial {
                    frost: 0.68,
                    refraction: 22.0,
                    chromatic_aberration: 0.12,
                    specular: 0.52,
                    fresnel: 0.45,
                    vibrancy: 1.04,
                    bevel_width: 24.0,
                    shadow_alpha: 0.42,
                    shadow_offset_y: 10.0,
                    shadow_spread: 24.0,
                    tint: Color::rgba(0.14, 0.125, 0.11, 0.58),
                    border_color: Color::rgba(0.98, 0.93, 0.86, 0.15),
                },
                panel_glass: GlassMaterial {
                    frost: 0.54,
                    refraction: 14.0,
                    chromatic_aberration: 0.08,
                    specular: 0.38,
                    fresnel: 0.35,
                    vibrancy: 1.02,
                    bevel_width: 16.0,
                    shadow_alpha: 0.20,
                    shadow_offset_y: 3.0,
                    shadow_spread: 10.0,
                    tint: Color::rgba(0.20, 0.18, 0.16, 0.46),
                    border_color: Color::rgba(0.98, 0.93, 0.86, 0.11),
                },
                control_glass: GlassMaterial {
                    frost: 0.42,
                    refraction: 10.0,
                    chromatic_aberration: 0.05,
                    specular: 0.44,
                    fresnel: 0.36,
                    vibrancy: 1.02,
                    bevel_width: 12.0,
                    shadow_alpha: 0.16,
                    shadow_offset_y: 2.0,
                    shadow_spread: 6.0,
                    tint: Color::rgba(0.26, 0.24, 0.21, 0.56),
                    border_color: Color::rgba(0.98, 0.93, 0.86, 0.14),
                },
                popup_glass: GlassMaterial {
                    frost: 0.76,
                    refraction: 24.0,
                    chromatic_aberration: 0.14,
                    specular: 0.58,
                    fresnel: 0.50,
                    vibrancy: 1.05,
                    bevel_width: 24.0,
                    shadow_alpha: 0.50,
                    shadow_offset_y: 14.0,
                    shadow_spread: 32.0,
                    tint: Color::rgba(0.15, 0.135, 0.12, 0.66),
                    border_color: Color::rgba(0.98, 0.93, 0.86, 0.18),
                },
                control_bg: Color::rgba(0.98, 0.94, 0.88, 0.06),
                control_bg_hover: Color::rgba(0.98, 0.94, 0.88, 0.12),
                control_bg_active: Color::rgba(0.98, 0.94, 0.88, 0.18),
                backdrop_style: 2,
                rounding_window: 14.0,
                rounding_card: 10.0,
                rounding_control: 7.0,
                item_spacing: 9.0,
                window_padding: Padding::all(16.0),
                font_size: 15.0,
                heading_size: 18.0,
                title_size: 15.0,
                caption_size: 13.0,
            },
            ThemePreset::Sage => Self {
                preset,
                glass_enabled: true,
                background: Color::hex(0x131715),
                surface_solid: Color::hex(0x1B201E),
                panel_solid: Color::hex(0x232A27),
                popup_solid: Color::hex(0x1E2421),
                border_solid: Color::rgba(0.90, 0.96, 0.92, 0.10),
                accent: Color::hex(0x88B39C),
                accent_text: Color::hex(0x101412),
                success: Color::hex(0x52B788),
                warning: Color::hex(0xC9A24B),
                danger: Color::hex(0xC95959),
                text_primary: Color::rgba(0.93, 0.96, 0.94, 0.96),
                text_secondary: Color::rgba(0.68, 0.74, 0.71, 0.84),
                text_muted: Color::rgba(0.49, 0.56, 0.52, 0.74),
                surface_glass: GlassMaterial {
                    frost: 0.68,
                    refraction: 22.0,
                    chromatic_aberration: 0.12,
                    specular: 0.52,
                    fresnel: 0.45,
                    vibrancy: 1.04,
                    bevel_width: 24.0,
                    shadow_alpha: 0.42,
                    shadow_offset_y: 10.0,
                    shadow_spread: 24.0,
                    tint: Color::rgba(0.11, 0.135, 0.12, 0.58),
                    border_color: Color::rgba(0.88, 0.96, 0.92, 0.15),
                },
                panel_glass: GlassMaterial {
                    frost: 0.54,
                    refraction: 14.0,
                    chromatic_aberration: 0.08,
                    specular: 0.38,
                    fresnel: 0.35,
                    vibrancy: 1.02,
                    bevel_width: 16.0,
                    shadow_alpha: 0.20,
                    shadow_offset_y: 3.0,
                    shadow_spread: 10.0,
                    tint: Color::rgba(0.16, 0.20, 0.18, 0.46),
                    border_color: Color::rgba(0.88, 0.96, 0.92, 0.11),
                },
                control_glass: GlassMaterial {
                    frost: 0.42,
                    refraction: 10.0,
                    chromatic_aberration: 0.05,
                    specular: 0.44,
                    fresnel: 0.36,
                    vibrancy: 1.02,
                    bevel_width: 12.0,
                    shadow_alpha: 0.16,
                    shadow_offset_y: 2.0,
                    shadow_spread: 6.0,
                    tint: Color::rgba(0.22, 0.27, 0.24, 0.56),
                    border_color: Color::rgba(0.88, 0.96, 0.92, 0.14),
                },
                popup_glass: GlassMaterial {
                    frost: 0.76,
                    refraction: 24.0,
                    chromatic_aberration: 0.14,
                    specular: 0.58,
                    fresnel: 0.50,
                    vibrancy: 1.05,
                    bevel_width: 24.0,
                    shadow_alpha: 0.50,
                    shadow_offset_y: 14.0,
                    shadow_spread: 32.0,
                    tint: Color::rgba(0.12, 0.145, 0.13, 0.66),
                    border_color: Color::rgba(0.88, 0.96, 0.92, 0.18),
                },
                control_bg: Color::rgba(0.90, 0.96, 0.92, 0.06),
                control_bg_hover: Color::rgba(0.90, 0.96, 0.92, 0.12),
                control_bg_active: Color::rgba(0.90, 0.96, 0.92, 0.18),
                backdrop_style: 3,
                rounding_window: 14.0,
                rounding_card: 10.0,
                rounding_control: 7.0,
                item_spacing: 9.0,
                window_padding: Padding::all(16.0),
                font_size: 15.0,
                heading_size: 18.0,
                title_size: 15.0,
                caption_size: 13.0,
            },
            ThemePreset::Obsidian => {
                let mut t = Self::from_preset(ThemePreset::Graphite);
                t.preset = ThemePreset::Obsidian;
                t.background = Color::hex(0x070809);
                t.surface_solid = Color::hex(0x0E1012);
                t.panel_solid = Color::hex(0x14171A);
                t.popup_solid = Color::hex(0x111316);
                t.accent = Color::hex(0xF4F4F5);
                t.accent_text = Color::hex(0x070809);
                t.surface_glass.tint = Color::rgba(0.04, 0.045, 0.055, 0.62);
                t.panel_glass.tint = Color::rgba(0.08, 0.09, 0.10, 0.52);
                t
            }
            ThemePreset::Slate => {
                let mut t = Self::from_preset(ThemePreset::Graphite);
                t.preset = ThemePreset::Slate;
                t.background = Color::hex(0x13161B);
                t.surface_solid = Color::hex(0x1B1F26);
                t.panel_solid = Color::hex(0x232831);
                t.popup_solid = Color::hex(0x1F242C);
                t.accent = Color::hex(0xCBD5E1);
                t.accent_text = Color::hex(0x0F172A);
                t.surface_glass.tint = Color::rgba(0.09, 0.11, 0.14, 0.56);
                t.panel_glass.tint = Color::rgba(0.14, 0.17, 0.21, 0.48);
                t
            }
            ThemePreset::Sand => {
                let mut t = Self::from_preset(ThemePreset::Paper);
                t.preset = ThemePreset::Sand;
                t.background = Color::hex(0xECE6DB);
                t.surface_solid = Color::hex(0xF7F2E8);
                t.panel_solid = Color::hex(0xEDE7DC);
                t.popup_solid = Color::hex(0xFBF8F1);
                t.accent = Color::hex(0x3B3026);
                t.accent_text = Color::hex(0xFBF8F1);
                t.surface_glass.tint = Color::rgba(0.96, 0.94, 0.90, 0.62);
                t
            }
            ThemePreset::Nordic => {
                let mut t = Self::from_preset(ThemePreset::Slate);
                t.preset = ThemePreset::Nordic;
                t.background = Color::hex(0x161A20);
                t.surface_solid = Color::hex(0x1E242C);
                t.panel_solid = Color::hex(0x262E38);
                t.popup_solid = Color::hex(0x222933);
                t.accent = Color::hex(0x88C0D0);
                t.accent_text = Color::hex(0x11151C);
                t.surface_glass.tint = Color::rgba(0.11, 0.14, 0.17, 0.56);
                t
            }
        }
    }
}
