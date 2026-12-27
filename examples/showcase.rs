//! Interactive `rainbowui` showcase with toggleable Liquid Glass morphism,
//! clean neutral matte themes, zero AI-slop gradients, and all immediate-mode widgets.

use rainbowui::prelude::*;

struct DemoState {
    theme_idx: usize,
    tab_idx: usize,
    glass_enabled: bool,
    glass_frost: f32,
    glass_refraction: f32,
    glass_chroma: f32,
    glass_specular: f32,
    auto_telemetry: bool,
    checkbox_a: bool,
    checkbox_b: bool,
    radio_mode: usize,
    dropdown_idx: usize,
    username: String,
    password: String,
    accent_color: Color,
    use_custom_accent: bool,
    range_lo: f32,
    range_hi: f32,
    drag_val: f32,
    progress: f32,
    modal_open: bool,
    spark_data: Vec<f32>,
    bars: Vec<f32>,
    tick: f32,
    video: VideoPlayer,
    sample_png_bytes: Vec<u8>,
    png_version: u64,
    png_label: String,
    page: usize,
    step: usize,
    rating: usize,
    qty: i32,
    chip_a: bool,
    chip_b: bool,
    chip_c: bool,
    selected_row: Option<usize>,
    accordion_open: Option<usize>,
    tags: Vec<String>,
    show_alert: bool,
    cmd_open: bool,
    cmd_query: String,
    cal_day: u32,
    otp: String,
    faders: [f32; 4],
    heatmap: Vec<f32>,
    search_query: String,
    list_sel: usize,
    ui_margin: f32,
    knob_gain: f32,
    xy_val: Vec2,
    filter_idx: usize,
    win_radius: f32,
    card_radius: f32,
    ctrl_radius: f32,
    app_radius: f32,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            theme_idx: 0,
            tab_idx: 0,
            glass_enabled: true,
            glass_frost: 0.68,
            glass_refraction: 22.0,
            glass_chroma: 0.12,
            glass_specular: 0.55,
            auto_telemetry: true,
            checkbox_a: true,
            checkbox_b: false,
            radio_mode: 1,
            dropdown_idx: 0,
            username: String::from("rainbow_dev"),
            password: String::from("secret123"),
            accent_color: Color::hex(0xE4E4E7),
            use_custom_accent: false,
            range_lo: 24.0,
            range_hi: 78.0,
            drag_val: 42.5,
            progress: 0.72,
            modal_open: false,
            spark_data: (0..40).map(|i| 0.5 + 0.30 * (i as f32 * 0.25).sin()).collect(),
            bars: vec![0.45, 0.72, 0.58, 0.92, 0.66, 0.84, 0.52, 0.76],
            tick: 0.0,
            video: VideoPlayer::from_video_file("assets/sample.mp4", 384)
                .unwrap_or_else(|| VideoPlayer::demo_clip("studio_demo", 384, 216)),
            sample_png_bytes: include_bytes!("../assets/sample.png").to_vec(),
            png_version: 1,
            png_label: String::from("assets/sample.png"),
            page: 0,
            step: 1,
            rating: 4,
            qty: 3,
            chip_a: true,
            chip_b: false,
            chip_c: true,
            selected_row: Some(1),
            accordion_open: Some(0),
            tags: vec![String::from("rust"), String::from("dx12"), String::from("siftx12")],
            show_alert: true,
            cmd_open: false,
            cmd_query: String::new(),
            cal_day: 27,
            otp: String::from("42"),
            faders: [0.35, 0.72, 0.58, 0.85],
            heatmap: (0..49)
                .map(|i| (i * 37 % 100) as f32 / 100.0)
                .collect(),
            search_query: String::new(),
            list_sel: 0,
            ui_margin: 8.0,
            knob_gain: 0.65,
            xy_val: Vec2::new(0.42, 0.58),
            filter_idx: 0,
            win_radius: 14.0,
            card_radius: 10.0,
            ctrl_radius: 7.0,
            app_radius: 12.0,
        }
    }
}

fn main() {
    let mut state = DemoState::default();
    let args: Vec<String> = std::env::args().collect();
    let backend = if args.windows(2).any(|w| w[0] == "--backend" && w[1].eq_ignore_ascii_case("vulkan")) {
        rainbowui::PreferredBackend::Vulkan
    } else if args.windows(2).any(|w| w[0] == "--backend" && w[1].eq_ignore_ascii_case("dx12")) {
        rainbowui::PreferredBackend::DirectX12
    } else {
        rainbowui::PreferredBackend::Auto
    };

    let cfg = AppConfig {
        title: String::from("rainbowui"),
        width: 1320,
        height: 820,
        custom_title_bar: true,
        title_bar_height: 38.0,
        window_corner_radius: 12.0,
        backend,
    };

    let res = rainbowui::run(cfg, move |ctx| {
        // Live drag-and-drop loader for real PNG/JPG/WebP images & MP4/MKV/WebM/GIF videos!
        if !ctx.dropped_files.is_empty() {
            let dropped = ctx.dropped_files.clone();
            for path in dropped {
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("file")
                    .to_string();
                match ext.as_str() {
                    "png" | "jpg" | "jpeg" | "webp" | "bmp" => {
                        if let Ok(bytes) = std::fs::read(&path) {
                            state.sample_png_bytes = bytes;
                            state.png_version += 1;
                            state.png_label = name.clone();
                            state.tab_idx = 1;
                            ctx.push_toast("Image Loaded", name, ctx.theme.success);
                        }
                    }
                    "gif" => {
                        if let Some(vp) = VideoPlayer::from_gif_file(&path, 384) {
                            state.video = vp;
                            state.tab_idx = 1;
                            ctx.push_toast("GIF Loaded", name, ctx.theme.success);
                        }
                    }
                    "mp4" | "mkv" | "webm" | "mov" | "avi" => {
                        if let Some(vp) = VideoPlayer::from_video_file(&path, 384) {
                            state.video = vp;
                            state.tab_idx = 1;
                            ctx.push_toast("Video Loaded", name, ctx.theme.success);
                        } else {
                            ctx.push_toast("Video Error", "ffmpeg could not decode file", ctx.theme.danger);
                        }
                    }
                    _ => {}
                }
            }
        }

        if state.auto_telemetry {
            // Update bars & progress continuously every frame for silky native-Hz motion!
            let t = ctx.anim.time as f32;
            for (i, b) in state.bars.iter_mut().enumerate() {
                *b = 0.22 + 0.72 * (0.5 + 0.5 * (t * (1.2 + i as f32 * 0.23) + i as f32).sin());
            }
            state.progress = 0.5 + 0.45 * (t * 0.45).sin();
            state.tick += ctx.anim.dt;
            if state.tick > 0.033 {
                state.tick = 0.0;
                let next = 0.5 + 0.24 * (t * 2.2).sin() + 0.14 * (t * 4.7).cos();
                state.spark_data.remove(0);
                state.spark_data.push(next.clamp(0.05, 0.98));
            }
        }

        let preset = match state.theme_idx {
            0 => ThemePreset::Graphite,
            1 => ThemePreset::Paper,
            2 => ThemePreset::Stone,
            _ => ThemePreset::Sage,
        };
        let mut theme = Theme::from_preset(preset);
        theme.glass_enabled = state.glass_enabled;
        if state.use_custom_accent {
            theme.accent = state.accent_color;
            let luma = 0.2126 * state.accent_color.r
                + 0.7152 * state.accent_color.g
                + 0.0722 * state.accent_color.b;
            theme.accent_text = if luma > 0.55 {
                Color::hex(0x111214)
            } else {
                Color::hex(0xFAFAFA)
            };
        }
        theme.surface_glass.frost = state.glass_frost;
        theme.surface_glass.refraction = state.glass_refraction;
        theme.surface_glass.chromatic_aberration = state.glass_chroma;
        theme.surface_glass.specular = state.glass_specular;
        theme.popup_glass.refraction = state.glass_refraction * 1.1;
        theme.popup_glass.chromatic_aberration = state.glass_chroma * 1.1;
        theme.rounding_window = state.win_radius;
        theme.rounding_card = state.card_radius;
        theme.rounding_control = state.ctrl_radius;
        ctx.theme = theme;
        ctx.app_window_radius = Some(state.app_radius);

        // Feed live status right into the integrated custom title bar (no duplicate floating bar!)
        let glass_tag = if state.glass_enabled { "Glass ON" } else { "Matte Solid" };
        ctx.title_bar_status = format!(
            "{}  ·  {}  ·  {:.0} FPS",
            rainbowui::default_backend_kind().name(),
            glass_tag,
            ctx.fps_smoothed,
        );

        let top_y = ctx.title_bar_height + 24.0;

        // ---------------------------------------------------------------------
        // WINDOW 1: Surface & Theme Controls
        // ---------------------------------------------------------------------
        widgets::window(
            ctx,
            "Appearance",
            Vec2::new(32.0, top_y),
            Vec2::new(364.0, 680.0),
            |ui| {
                widgets::heading(ui, "Surface Mode");
                if widgets::toggle_switch(ui, "Glass Morphism", &mut state.glass_enabled) {
                    let msg = if state.glass_enabled {
                        "Real refraction & blur enabled"
                    } else {
                        "Solid matte surfaces enabled (blur passes skipped)"
                    };
                    let col = ui.theme.text_secondary;
                    ui.push_toast("Surface Updated", msg, col);
                }

                ui.space(4.0);
                if widgets::segmented_control(
                    ui,
                    "ThemePreset",
                    &["Graphite", "Paper", "Stone", "Sage"],
                    &mut state.theme_idx,
                ) {
                    let names = ["Graphite", "Paper", "Stone", "Sage"];
                    let col = ui.theme.text_secondary;
                    ui.push_toast("Theme", names[state.theme_idx], col);
                }

                widgets::separator(ui);
                if state.glass_enabled {
                    widgets::label_secondary(ui, "Optical Glass Settings");
                    widgets::slider_f32(ui, "Frost", &mut state.glass_frost, 0.0, 1.0, "");
                    widgets::slider_f32(ui, "Refraction", &mut state.glass_refraction, 0.0, 56.0, " px");
                    widgets::slider_f32(ui, "Edge Dispersion", &mut state.glass_chroma, 0.0, 1.5, "");
                    widgets::slider_f32(ui, "Specular Rim", &mut state.glass_specular, 0.0, 1.4, "");
                } else {
                    widgets::caption(ui, "Glass morphism is off. Surfaces are opaque matte with 1px borders.");
                }

                widgets::separator(ui);
                widgets::label_secondary(ui, "Corner Radius");
                widgets::slider_f32(ui, "App Window Radius", &mut state.app_radius, 0.0, 36.0, " px");
                widgets::slider_f32(ui, "Window Radius", &mut state.win_radius, 0.0, 32.0, " px");
                widgets::slider_f32(ui, "Card Radius", &mut state.card_radius, 0.0, 22.0, " px");
                widgets::slider_f32(ui, "Control Radius", &mut state.ctrl_radius, 0.0, 16.0, " px");

                widgets::separator(ui);
                widgets::toggle_switch(ui, "Live Telemetry", &mut state.auto_telemetry);
                widgets::toggle_switch(ui, "Custom Accent", &mut state.use_custom_accent);
                if state.use_custom_accent {
                    widgets::color_picker(ui, "Accent (HSV)", &mut state.accent_color);
                }
            },
        );

        // ---------------------------------------------------------------------
        // WINDOW 2: All ImGui-Style Interactive Widgets
        // ---------------------------------------------------------------------
        widgets::window(
            ctx,
            "Controls",
            Vec2::new(422.0, top_y),
            Vec2::new(418.0, 680.0),
            |ui| {
                widgets::segmented_control(
                    ui,
                    "StudioTabs",
                    &["Widgets", "Media", "Data", "More", "Pro"],
                    &mut state.tab_idx,
                );
                ui.space(4.0);

                match state.tab_idx {
                    0 => {
                        widgets::card(ui, "btn_card", |ui| {
                            widgets::label(ui, "Buttons");
                            ui.begin_row(8.0);
                            if widgets::button_primary(ui, "Primary") {
                                let c = ui.theme.text_primary;
                                ui.push_toast("Action", "Primary button clicked", c);
                            }
                            if widgets::button_styled(ui, "Secondary", ButtonVariant::Secondary, 0.0).clicked {
                                let c = ui.theme.text_secondary;
                                ui.push_toast("Action", "Secondary button clicked", c);
                            }
                            if widgets::button_styled(ui, "Modal", ButtonVariant::Glass, 0.0).clicked {
                                state.modal_open = true;
                            }
                            ui.end_row();
                            ui.begin_row(8.0);
                            if widgets::button_styled(ui, "Success", ButtonVariant::Success, 0.0).clicked {
                                ui.push_toast("Status", "Saved cleanly", ui.theme.success);
                            }
                            if widgets::button_styled(ui, "Danger", ButtonVariant::Danger, 0.0).clicked {
                                ui.push_toast("Warning", "Delete requested", ui.theme.danger);
                            }
                            let _ = widgets::button_styled(ui, "Ghost", ButtonVariant::Ghost, 0.0);
                            ui.end_row();
                        });

                        widgets::card(ui, "sel_card", |ui| {
                            widgets::checkbox(ui, "Hardware V-Sync", &mut state.checkbox_a);
                            widgets::checkbox(ui, "Compact Spacing", &mut state.checkbox_b);
                            widgets::separator(ui);
                            if widgets::radio_button(ui, "Performance", state.radio_mode == 0) {
                                state.radio_mode = 0;
                            }
                            if widgets::radio_button(ui, "Balanced", state.radio_mode == 1) {
                                state.radio_mode = 1;
                            }
                            if widgets::radio_button(ui, "High Quality", state.radio_mode == 2) {
                                state.radio_mode = 2;
                            }
                        });

                        widgets::text_input(ui, "Username", &mut state.username, "Enter username...");
                        widgets::password_input(ui, "Password", &mut state.password, "Enter password...");
                        widgets::range_slider(ui, "Range", &mut state.range_lo, &mut state.range_hi, 0.0, 100.0);
                        widgets::drag_value(ui, "Value", &mut state.drag_val, 0.25);

                        widgets::combo_box(
                            ui,
                            "Graphics Backend",
                            &[
                                "Windows DX12 (siftx12)",
                                "Linux Vulkan (siftvulkan)",
                                "macOS Metal (unsupported)",
                            ],
                            &mut state.dropdown_idx,
                        );
                    }
                    1 => {
                        widgets::card(ui, "svg_card", |ui| {
                            widgets::label(ui, "SVG Vector Icons (resvg)");
                            ui.begin_row(8.0);
                            if widgets::icon_button(ui, "ic_set", icons::SETTINGS, 34.0, 18.0, "Settings") {
                                let c = ui.theme.text_primary;
                                ui.push_toast("SVG Icon", "Settings icon clicked", c);
                            }
                            if widgets::icon_button(ui, "ic_srch", icons::SEARCH, 34.0, 18.0, "Search") {
                                let c = ui.theme.text_primary;
                                ui.push_toast("SVG Icon", "Search icon clicked", c);
                            }
                            let _ = widgets::icon_button(ui, "ic_img", icons::IMAGE, 34.0, 18.0, "Image");
                            let _ = widgets::icon_button(ui, "ic_vid", icons::VIDEO, 34.0, 18.0, "Video");
                            let _ = widgets::icon_button(ui, "ic_lay", icons::LAYERS, 34.0, 18.0, "Layers");
                            let _ = widgets::icon_button(ui, "ic_fol", icons::FOLDER, 34.0, 18.0, "Folder");
                            let _ = widgets::icon_button(ui, "ic_ref", icons::REFRESH, 34.0, 18.0, "Refresh");
                            let _ = widgets::icon_button(ui, "ic_sun", icons::SUN, 34.0, 18.0, "Light");
                            let _ = widgets::icon_button(ui, "ic_moon", icons::MOON, 34.0, 18.0, "Dark");
                            ui.end_row();
                        });

                        widgets::card(ui, "png_card", |ui| {
                            let hdr = format!("PNG Image ({})", state.png_label);
                            widgets::label(ui, &hdr);
                            let png_id = rainbowui::Id::new("sample_png").with_index(state.png_version as usize);
                            if let Some(h) = ui.media.load_image_bytes(png_id, &state.sample_png_bytes, 512) {
                                let w = ui.layout().available_width();
                                widgets::image_view(ui, h, Vec2::new(w, w * 9.0 / 16.0), 8.0);
                            }
                            widgets::caption(ui, "Drag & drop any PNG, JPG, WebP, GIF, or MP4 onto this window.");
                        });

                        let vid_hdr = if state.video.is_real_video() {
                            format!("Real Video Player ({})", state.video.title)
                        } else {
                            String::from("Video Player (Demo Fallback)")
                        };
                        widgets::label(ui, &vid_hdr);
                        widgets::video_player(ui, &mut state.video, 178.0);
                    }
                    2 => {
                        if state.show_alert {
                            if widgets_extra::alert_banner(
                                ui,
                                "info_banner",
                                AlertKind::Info,
                                "Analytical Springs Active",
                                "Exact closed-form damped motion with ~0.3% CPU usage.",
                                true,
                            ) {
                                state.show_alert = false;
                            }
                        }
                        let _ = widgets_extra::breadcrumb(ui, "bc", &["rainbowui", "src", "widgets"]);
                        widgets_extra::stepper(ui, "stp", &["Init", "Build", "Test", "Ship"], &mut state.step);

                        let headers = ["Module", "Type", "State"];
                        let rows: &[&[&str]] = &[
                            &["dx12", "siftx12", "Active"],
                            &["vulkan", "siftvulkan", "Ready"],
                            &["metal", "Stub", "Planned"],
                        ];
                        let _ = widgets_extra::data_table(ui, "tbl", &headers, rows, &mut state.selected_row);

                        ui.space(4.0);
                        widgets_extra::donut_chart(
                            ui,
                            &[
                                DonutSlice { label: "UI", value: 42.0, color: ui.theme.accent },
                                DonutSlice { label: "Media", value: 28.0, color: ui.theme.success },
                                DonutSlice { label: "Blur", value: 18.0, color: ui.theme.warning },
                                DonutSlice { label: "Other", value: 12.0, color: ui.theme.text_muted },
                            ],
                            38.0,
                        );
                        widgets_extra::heatmap_grid(ui, "Activity Matrix", &state.heatmap, 14);
                        widgets_extra::pagination(ui, "pg", &mut state.page, 5);
                    }
                    3 => {
                        ui.begin_row(10.0);
                        widgets_extra::avatar(ui, "MY", 18.0, PresenceStatus::Online);
                        widgets_extra::avatar(ui, "DX", 18.0, PresenceStatus::Away);
                        widgets_extra::avatar(ui, "VK", 18.0, PresenceStatus::Busy);
                        widgets_extra::kbd_shortcut(ui, &["Ctrl", "K"]);
                        if widgets::button_styled(ui, "Palette", ButtonVariant::Secondary, 90.0).clicked {
                            state.cmd_open = true;
                        }
                        ui.end_row();

                        ui.begin_row(6.0);
                        widgets_extra::chip_toggle(ui, "Matte", &mut state.chip_a);
                        widgets_extra::chip_toggle(ui, "Glass", &mut state.chip_b);
                        widgets_extra::chip_toggle(ui, "VSync", &mut state.chip_c);
                        ui.end_row();

                        widgets_extra::rating(ui, "rt", &mut state.rating, 5);
                        widgets_extra::number_stepper(ui, "Threads", &mut state.qty, 1, 32);
                        widgets_extra::tag_list(ui, "tags", &mut state.tags);
                        widgets_extra::otp_input(ui, "otp", &mut state.otp, 6);

                        ui.begin_row(8.0);
                        widgets_extra::slider_vertical(ui, "LOW", &mut state.faders[0], 0.0, 1.0, 86.0);
                        widgets_extra::slider_vertical(ui, "MID", &mut state.faders[1], 0.0, 1.0, 86.0);
                        widgets_extra::slider_vertical(ui, "HI", &mut state.faders[2], 0.0, 1.0, 86.0);
                        widgets_extra::slider_vertical(ui, "GAIN", &mut state.faders[3], 0.0, 1.0, 86.0);
                        ui.end_row();

                        widgets_extra::accordion(
                            ui,
                            "acc",
                            &["Timeline", "Calendar", "Empty State"],
                            &mut state.accordion_open,
                            |ui, idx| match idx {
                                0 => {
                                    let items = [
                                        TimelineItem { title: "Shader Pass", time: "14:02", detail: "HLSL compiled cleanly", kind: AlertKind::Success },
                                        TimelineItem { title: "Font Fix", time: "14:46", detail: "Semibold + point sampler", kind: AlertKind::Info },
                                    ];
                                    widgets_extra::timeline(ui, &items);
                                }
                                1 => {
                                    widgets_extra::calendar_mini(ui, "cal", "December 2026", &mut state.cal_day);
                                }
                                _ => {
                                    let _ = widgets_extra::empty_state(ui, icons::FOLDER, "No items", "Add a file to begin", "Browse");
                                }
                            },
                        );
                    }
                    _ => {
                        let catalog = [
                            "search_box", "list_virtual (100k+)", "list_selectable",
                            "list_multi_select", "list_reorderable", "list_grouped",
                            "tree_node", "margin_box", "styled_box", "split_pane_h",
                            "knob_rotary", "xy_pad", "slider_log", "textarea",
                            "log_viewer", "perf_hud", "bullet_chart", "stacked_bar",
                            "line_chart_multi", "metric_delta", "property_grid", "status_bar",
                        ];
                        let matches: Vec<&str> = catalog
                            .iter()
                            .copied()
                            .filter(|s| state.search_query.is_empty() || fuzzy_score(&state.search_query, s).is_some())
                            .collect();
                        let _ = widgets_pro::search_box_with_filters(
                            ui,
                            "pro_search",
                            &mut state.search_query,
                            "Search widgets, lists, margins...",
                            &["All", "Search", "Lists", "Layout"],
                            &mut state.filter_idx,
                            Some(matches.len()),
                        );
                        widgets::slider_f32(ui, "Margin", &mut state.ui_margin, 0.0, 24.0, " px");
                        widgets_pro::margin_box(ui, Margin::xy(state.ui_margin, 4.0), |ui| {
                            if matches.is_empty() {
                                if widgets_pro::empty_search_state(ui, &state.search_query, "Clear search") {
                                    state.search_query.clear();
                                }
                            } else {
                                let _ = widgets_pro::list_view(ui, "pro_list", &matches, 150.0, &mut state.list_sel, "");
                            }
                        });
                        widgets_pro::divider_labeled(ui, "Studio Controls");
                        widgets_pro::columns_2(
                            ui,
                            10.0,
                            |ui| {
                                widgets_pro::knob_rotary(ui, "Gain", &mut state.knob_gain, 0.0, 1.0, 26.0);
                            },
                            |ui| {
                                widgets_pro::xy_pad(ui, "Focus", &mut state.xy_val, 80.0);
                            },
                        );
                        widgets_pro::perf_hud(ui);
                    }
                }
            },
        );

        // ---------------------------------------------------------------------
        // WINDOW 3: Telemetry & Dialog
        // ---------------------------------------------------------------------
        widgets::window(
            ctx,
            "Telemetry",
            Vec2::new(866.0, top_y),
            Vec2::new(414.0, 520.0),
            |ui| {
                widgets::sparkline(ui, "Frame Time", &state.spark_data, 116.0, ui.theme.accent);
                widgets_extra::stat_kpi(ui, "Frame Budget", "16.6 ms", "60 FPS", true);
                widgets::bar_chart(ui, "Pass Load", &state.bars, 108.0);
                widgets::progress_bar(ui, "Pipeline Progress", state.progress);
                ui.space(4.0);
                widgets_extra::skeleton_line(ui, 0.92, 10.0);
                widgets_extra::skeleton_line(ui, 0.65, 10.0);

                ui.space(8.0);
                ui.begin_row(18.0);
                widgets::ring_gauge(ui, "Frost", state.glass_frost, 34.0);
                widgets::ring_gauge(ui, "Progress", state.progress, 34.0);
                widgets::spinner(ui, 24.0);
                ui.end_row();

                widgets::separator(ui);
                if widgets::button_primary(ui, "Open Dialog") {
                    state.modal_open = true;
                }
                if widgets::button(ui, "Show Notification") {
                    let c = ui.theme.text_secondary;
                    ui.push_toast("Notification", "Toast notification rendered cleanly.", c);
                }
            },
        );

        let mut close_modal = false;
        widgets::modal(
            ctx,
            "Dialog",
            &mut state.modal_open,
            Vec2::new(430.0, 240.0),
            |ui| {
                widgets::label(ui, "Surface Toggleable Modal");
                let c = ui.theme.text_secondary;
                widgets::label_wrapped(
                    ui,
                    "Toggle Glass Morphism in Appearance to switch between real optical refraction and flat matte opaque rendering.",
                    c,
                );
                ui.space(18.0);
                if widgets::button_primary(ui, "Close") {
                    close_modal = true;
                }
            },
        );
        if close_modal {
            state.modal_open = false;
        }

        // Command Palette overlay (`More -> Palette`)
        let cmds = [
            CommandItem { label: "Toggle Glass Morphism", shortcut: "G", group: "View" },
            CommandItem { label: "Switch to Graphite Theme", shortcut: "1", group: "Theme" },
            CommandItem { label: "Switch to Paper Theme", shortcut: "2", group: "Theme" },
            CommandItem { label: "Switch to Stone Theme", shortcut: "3", group: "Theme" },
            CommandItem { label: "Switch to Sage Theme", shortcut: "4", group: "Theme" },
            CommandItem { label: "Open Dialog Modal", shortcut: "M", group: "Action" },
        ];
        if let Some(chosen) = widgets_extra::command_palette(ctx, &mut state.cmd_open, &mut state.cmd_query, &cmds) {
            match chosen {
                0 => state.glass_enabled = !state.glass_enabled,
                1 => state.theme_idx = 0,
                2 => state.theme_idx = 1,
                3 => state.theme_idx = 2,
                4 => state.theme_idx = 3,
                5 => state.modal_open = true,
                _ => {}
            }
        }
    });

    if let Err(err) = res {
        eprintln!("[rainbowui] Fatal error: {err}");
    }
}
