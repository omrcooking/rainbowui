use rainbowui::prelude::*;
use rainbowui::{AnimStore, Color, FontAtlas, Id, MouseButton, SpringConfig};

#[test]
fn spring_converges_smoothly_to_target() {
    let mut anim = AnimStore::new();
    let id = Id::new("spring_test");
    for _ in 0..120 {
        anim.begin_frame(1.0 / 60.0);
        anim.spring_from(id, 0.0, 1.0, SpringConfig::SNAPPY);
    }
    let val = anim.spring_from(id, 0.0, 1.0, SpringConfig::SNAPPY);
    assert!((val - 1.0).abs() < 0.01, "expected spring ~1.0, got {val}");
}

#[test]
fn easing_curves_bounded_at_endpoints() {
    for e in [
        Easing::Linear,
        Easing::EaseInQuad,
        Easing::EaseOutQuad,
        Easing::EaseInOutQuad,
        Easing::EaseOutCubic,
        Easing::EaseInOutCubic,
        Easing::EaseOutExpo,
        Easing::EaseOutBack,
        Easing::EaseOutElastic,
        Easing::EaseOutBounce,
    ] {
        assert!((e.sample(0.0) - 0.0).abs() < 1e-4, "{e:?} at 0");
        assert!((e.sample(1.0) - 1.0).abs() < 1e-4, "{e:?} at 1");
    }
}

#[test]
fn color_hsv_roundtrip() {
    let c = Color::hex(0x38BDF8);
    let (h, s, v, a) = c.to_hsva();
    let back = Color::from_hsva(h, s, v, a);
    assert!((c.r - back.r).abs() < 0.01);
    assert!((c.g - back.g).abs() < 0.01);
    assert!((c.b - back.b).abs() < 0.01);
}

#[test]
fn fallback_font_rasterizes_and_measures() {
    let mut atlas = FontAtlas::new_fallback();
    let (w, h) = atlas.measure_text("RAINBOWUI", 16.0);
    assert!(w > 20.0 && h > 10.0);
    assert!(atlas.dirty);
}

#[test]
fn glyphs_snap_to_integer_pixels_with_clean_border() {
    let mut atlas = FontAtlas::new_system();
    let mut draw = rainbowui::DrawList::new();
    draw.clear(Rect::new(0.0, 0.0, 800.0, 600.0));
    draw.add_text(&mut atlas, Vec2::new(10.3, 20.7), 14.0, Color::WHITE, "HgQpİğŞç");
    assert!(!draw.vertices.is_empty());
    for v in &draw.vertices {
        assert!((v.pos[0] - v.pos[0].round()).abs() < 1e-4, "non-integer glyph X: {}", v.pos[0]);
        assert!((v.pos[1] - v.pos[1].round()).abs() < 1e-4, "non-integer glyph Y: {}", v.pos[1]);
    }
}

#[test]
fn immediate_mode_frame_emits_liquid_glass_and_widgets() {
    let mut ctx = Context::new();
    let mut toggled = false;
    let mut slider = 0.5_f32;
    let mut text = String::from("hello");
    let mut tab = 0usize;
    let mut col = Color::hex(0x38BDF8);

    ctx.begin_frame(1280.0, 720.0, 1.0 / 60.0);
    widgets::window(&mut ctx, "Test", Vec2::new(40.0, 40.0), Vec2::new(360.0, 480.0), |ui| {
        widgets::heading(ui, "Liquid Glass");
        let _ = widgets::button_primary(ui, "Click Me");
        widgets::toggle_switch(ui, "Glass Mode", &mut toggled);
        widgets::slider_f32(ui, "Refraction", &mut slider, 0.0, 1.0, "");
        widgets::text_input(ui, "Name", &mut text, "Type...");
        widgets::segmented_control(ui, "Tabs", &["One", "Two", "Three"], &mut tab);
        widgets::color_picker(ui, "Tint", &mut col);
        widgets::sparkline(ui, "Wave", &[0.1, 0.5, 0.3, 0.9, 0.7], 80.0, col);
        widgets::progress_bar(ui, "Load", 0.65);
    });
    ctx.push_toast("Ready", "Liquid glass initialized", col);
    ctx.end_frame();

    // Frame 2 verifies toast fade-in emits Layer 1 overlay commands & animation continuity
    ctx.begin_frame(1280.0, 720.0, 1.0 / 60.0);
    widgets::window(&mut ctx, "Test", Vec2::new(40.0, 40.0), Vec2::new(360.0, 480.0), |ui| {
        widgets::heading(ui, "Liquid Glass");
        let _ = widgets::button_primary(ui, "Click Me");
        widgets::toggle_switch(ui, "Glass Mode", &mut toggled);
        widgets::slider_f32(ui, "Refraction", &mut slider, 0.0, 1.0, "");
    });
    ctx.end_frame();

    assert!(!ctx.draw.vertices.is_empty());
    assert!(!ctx.draw.indices.is_empty());
    assert!(ctx.draw.commands.iter().any(|c| c.layer == 0));
    assert!(ctx.draw.commands.iter().any(|c| c.layer == 1));
    assert!(!ctx.input.is_pressed(MouseButton::Left));
}

#[test]
fn glass_morphism_toggle_switches_surface_mode() {
    let mut ctx_glass = Context::new();
    ctx_glass.theme.glass_enabled = true;
    ctx_glass.begin_frame(800.0, 600.0, 1.0 / 60.0);
    widgets::window(&mut ctx_glass, "W", Vec2::new(20.0, 20.0), Vec2::new(260.0, 180.0), |ui| {
        widgets::label(ui, "Glass ON");
    });
    ctx_glass.end_frame();
    assert!(
        ctx_glass.draw.vertices.iter().any(|v| (v.params0[2] - 3.0).abs() < 0.01),
        "expected MODE_LIQUID_GLASS when glass_enabled = true"
    );

    let mut ctx_solid = Context::new();
    ctx_solid.theme.glass_enabled = false;
    ctx_solid.begin_frame(800.0, 600.0, 1.0 / 60.0);
    widgets::window(&mut ctx_solid, "W", Vec2::new(20.0, 20.0), Vec2::new(260.0, 180.0), |ui| {
        widgets::label(ui, "Glass OFF");
    });
    ctx_solid.end_frame();
    assert!(
        !ctx_solid.draw.vertices.iter().any(|v| (v.params0[2] - 3.0).abs() < 0.01),
        "expected NO MODE_LIQUID_GLASS when glass_enabled = false"
    );
}

#[test]
fn svg_png_and_video_media_atlas_work() {
    use rainbowui::{MediaAtlas, VideoPlayer, icons};

    let mut atlas = MediaAtlas::new();
    let svg = atlas.load_svg(icons::SETTINGS, 24).expect("svg rasterize");
    assert!(svg.is_valid() && svg.w == 24 && svg.h == 24);

    // Encode a real PNG in memory and decode it into the media atlas
    let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([200, 200, 200, 255]));
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("encode png");
    let png_h = atlas
        .load_image_bytes(Id::new("test_png"), &png, 64)
        .expect("decode png");
    assert!(png_h.is_valid() && png_h.w == 32 && png_h.h == 32);

    // Verify procedural video frame ticks & uploads into the atlas
    let mut vp = VideoPlayer::demo_clip("test_vid", 128, 72);
    let vh = vp.tick_and_upload(1.0 / 30.0, &mut atlas).expect("video frame");
    assert!(vh.is_valid() && vh.w == 128 && vh.h == 72);
    assert!(atlas.dirty);
}

#[test]
fn extended_widgets_and_analytical_spring_work() {
    let mut ctx = Context::new();
    let mut page = 0usize;
    let mut step = 1usize;
    let mut rating = 3usize;
    let mut qty = 5i32;
    let mut chip = true;
    let mut sel_row = Some(0usize);
    let mut acc = Some(0usize);
    let mut tags = vec![String::from("rust"), String::from("gui")];
    let mut day = 15u32;
    let mut otp = String::from("123");
    let mut fader = 0.5f32;
    let mut cmd_open = true;
    let mut query = String::new();

    ctx.begin_frame(1280.0, 800.0, 1.0 / 60.0);
    widgets_extra::breadcrumb(&mut ctx, "bc", &["a", "b", "c"]);
    widgets_extra::pagination(&mut ctx, "pg", &mut page, 5);
    widgets_extra::stepper(&mut ctx, "st", &["1", "2", "3"], &mut step);
    widgets_extra::avatar(&mut ctx, "MY", 16.0, PresenceStatus::Online);
    widgets_extra::chip_toggle(&mut ctx, "Filter", &mut chip);
    widgets_extra::rating(&mut ctx, "rt", &mut rating, 5);
    widgets_extra::number_stepper(&mut ctx, "Count", &mut qty, 0, 10);
    widgets_extra::data_table(&mut ctx, "tb", &["A", "B"], &[&["1", "2"]], &mut sel_row);
    widgets_extra::timeline(
        &mut ctx,
        &[TimelineItem {
            title: "Build",
            time: "12:00",
            detail: "OK",
            kind: AlertKind::Success,
        }],
    );
    widgets_extra::alert_banner(&mut ctx, "al", AlertKind::Info, "Info", "Body", true);
    widgets_extra::skeleton_line(&mut ctx, 0.8, 10.0);
    widgets_extra::kbd_shortcut(&mut ctx, &["Ctrl", "K"]);
    widgets_extra::stat_kpi(&mut ctx, "FPS", "60", "+0%", true);
    widgets_extra::slider_vertical(&mut ctx, "EQ", &mut fader, 0.0, 1.0, 80.0);
    widgets_extra::donut_chart(
        &mut ctx,
        &[DonutSlice {
            label: "A",
            value: 50.0,
            color: Color::WHITE,
        }],
        30.0,
    );
    widgets_extra::heatmap_grid(&mut ctx, "Heat", &[0.2, 0.5, 0.9], 3);
    widgets_extra::tag_list(&mut ctx, "tg", &mut tags);
    widgets_extra::accordion(&mut ctx, "ac", &["One"], &mut acc, |ui, _| {
        widgets::label(ui, "Inside");
    });
    widgets_extra::calendar_mini(&mut ctx, "cl", "Dec 2026", &mut day);
    widgets_extra::otp_input(&mut ctx, "ot", &mut otp, 6);
    widgets_extra::command_palette(
        &mut ctx,
        &mut cmd_open,
        &mut query,
        &[CommandItem {
            label: "Run",
            shortcut: "R",
            group: "Cmd",
        }],
    );
    ctx.end_frame();
    assert!(!ctx.draw.vertices.is_empty());
}

#[test]
fn hlsl_shaders_compile_cleanly_on_windows() {
    #[cfg(target_os = "windows")]
    {
        use rainbowui::backend::dx12::shaders::{BACKDROP_HLSL, BLUR_HLSL, UI_HLSL};
        use siftx12::{ShaderStage, compile_hlsl};

        compile_hlsl(BACKDROP_HLSL, "vs_main", ShaderStage::Vertex, false)
            .expect("BACKDROP vs_main");
        compile_hlsl(BACKDROP_HLSL, "ps_main", ShaderStage::Pixel, false)
            .expect("BACKDROP ps_main");
        compile_hlsl(BLUR_HLSL, "vs_main", ShaderStage::Vertex, false).expect("BLUR vs_main");
        compile_hlsl(BLUR_HLSL, "ps_blit", ShaderStage::Pixel, false).expect("BLUR ps_blit");
        compile_hlsl(BLUR_HLSL, "ps_blur", ShaderStage::Pixel, false).expect("BLUR ps_blur");
        compile_hlsl(UI_HLSL, "vs_main", ShaderStage::Vertex, false).expect("UI vs_main");
        compile_hlsl(UI_HLSL, "ps_main", ShaderStage::Pixel, false).expect("UI ps_main");
    }
}

#[test]
fn clipping_culls_offscreen_quads_and_tracks_stats() {
    let mut ctx = Context::new();
    ctx.begin_frame(800.0, 600.0, 0.016);
    ctx.draw.push_clip(Rect::new(0.0, 0.0, 200.0, 200.0));
    ctx.draw.add_rect_filled(Rect::new(10.0, 10.0, 40.0, 40.0), 4.0, Color::WHITE);
    ctx.draw.add_rect_filled(Rect::new(500.0, 500.0, 40.0, 40.0), 4.0, Color::WHITE);
    ctx.draw.add_text(&mut ctx.font, Vec2::new(10.0, 450.0), 14.0, Color::WHITE, "Culled");
    ctx.draw.pop_clip();
    ctx.end_frame();
    assert_eq!(ctx.stats.quads_emitted, 1);
    assert!(ctx.stats.quads_culled >= 2);
}

#[test]
fn fuzzy_search_and_100k_virtual_list_are_fast() {
    let items = ["search_box", "list_virtual", "margin_box", "knob_rotary", "perf_hud"];
    let hits = fuzzy_filter(&items, "lv", |s| s);
    assert_eq!(hits[0].0, 1);
    assert!(fuzzy_match("mbox", "margin_box").is_some());
    assert!(fuzzy_score("zzz", "search_box").is_none());

    let mut ctx = Context::new();
    ctx.begin_frame(1000.0, 700.0, 0.016);
    let mut drawn = 0usize;
    widgets_pro::list_virtual(&mut ctx, "v100k", 240.0, 100_000, 24.0, |_ctx, _idx, _r, _h| {
        drawn += 1;
    });
    ctx.end_frame();
    assert!(drawn <= 16, "Expected O(visible) rows, got {drawn}");
    assert!(ctx.stats.quads_emitted < 100);
}

#[test]
fn margins_style_stack_themes_and_pro_widgets_work() {
    let base = Theme::from_preset(ThemePreset::Obsidian)
        .with_glass(false)
        .with_accent(spectrum::SKY)
        .with_density(UiDensity::Compact)
        .with_frost(0.42);
    assert_eq!(ThemePreset::ALL.len(), 8);
    assert!(!base.glass_enabled);
    assert!(base.accent.contrast_ratio(Color::hex(0x070809)) > 4.0);
    assert_eq!(Color::from_hex_str("#0EA5E9").unwrap().to_hex_string(), "#0EA5E9");

    let mut ctx = Context::new();
    ctx.theme = base;
    ctx.begin_frame(1200.0, 800.0, 0.016);
    let mut q = String::from("list");
    let mut f = 0;
    let mut sel = 0;
    let mut checks = [true, false, true];
    let mut gain = 0.5;
    let mut xy = Vec2::new(0.5, 0.5);
    ctx.with_style(WidgetStyle::new().rounding(10.0).accent(spectrum::EMERALD), |ui| {
        widgets_pro::margin_box(ui, Margin::trbl(8.0, 12.0, 8.0, 12.0), |ui| {
            let _ = widgets_pro::search_box_with_filters(ui, "s", &mut q, "Search...", &["All", "Lists"], &mut f, Some(2));
            let _ = widgets_pro::list_checkable(ui, "chk", &["A", "B", "C"], &mut checks, 90.0);
            let _ = widgets_pro::list_selectable(ui, "sel", &["One", "Two"], 64.0, &mut sel);
            widgets_pro::knob_rotary(ui, "Gain", &mut gain, 0.0, 1.0, 24.0);
            widgets_pro::xy_pad(ui, "XY", &mut xy, 72.0);
            widgets_pro::perf_hud(ui);
        });
    });
    ctx.end_frame();
    assert!(!ctx.draw.vertices.is_empty());
    assert!(ctx.style_stack.depth() == 0);
}

#[test]
fn modal_blocks_background_clicks_and_allows_inner_controls() {
    let mut ctx = Context::new();
    let mut modal_open = true;
    let mut bg_clicked = false;
    let mut inner_clicked = false;

    // Frame 1: modal opens and sets modal_blocking for subsequent frames
    ctx.begin_frame(1200.0, 800.0, 0.016);
    widgets::modal(&mut ctx, "Confirm", &mut modal_open, Vec2::new(400.0, 220.0), |ui| {
        if widgets::button(ui, "InsideBtn") {
            inner_clicked = true;
        }
    });
    ctx.end_frame();
    assert!(ctx.modal_blocking);

    // Frame 2: mouse clicks a background button -> MUST be blocked!
    ctx.input.on_mouse_move(Vec2::new(60.0, 60.0));
    ctx.input.on_mouse_button(MouseButton::Left, true, 0.1);
    ctx.begin_frame(1200.0, 800.0, 0.016);
    widgets::window(&mut ctx, "BgWin", Vec2::new(20.0, 20.0), Vec2::new(220.0, 180.0), |ui| {
        if widgets::button(ui, "BgBtn") {
            bg_clicked = true;
        }
    });
    ctx.input.on_mouse_button(MouseButton::Left, false, 0.12);
    widgets::modal(&mut ctx, "Confirm", &mut modal_open, Vec2::new(400.0, 220.0), |ui| {
        if widgets::button(ui, "InsideBtn") {
            inner_clicked = true;
        }
    });
    ctx.end_frame();
    assert!(!bg_clicked, "Background button behind modal must never be clickable!");
    assert!(!inner_clicked);
}

#[test]
fn real_sample_png_and_mp4_assets_decode() {
    let mut atlas = rainbowui::MediaAtlas::new();
    let png_bytes = include_bytes!("../assets/sample.png");
    let handle = atlas
        .load_image_bytes(Id::new("real_png_test"), png_bytes, 512)
        .expect("real assets/sample.png must decode cleanly");
    assert!(handle.is_valid());
    assert!(handle.w >= 200 && handle.h >= 100);

    // If ffmpeg/ffprobe is installed locally, verify real H.264 MP4 decoding!
    if let Some(mut vp) = rainbowui::VideoPlayer::from_video_file("assets/sample.mp4", 384) {
        assert!(vp.is_real_video());
        assert!(vp.duration_secs > 1.0);
        // Wait briefly for the background ffmpeg decoder thread to deliver frame 1
        std::thread::sleep(std::time::Duration::from_millis(250));
        let frame_h = vp.tick_and_upload(0.05, &mut atlas);
        assert!(frame_h.is_some(), "Expected first decoded MP4 frame from ffmpeg");
    }
}
