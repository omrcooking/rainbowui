<p align="left">
  <img src="logo.svg" width="56" height="56" alt="rainbowui logo" />
</p>

# rainbowui

Immediate-mode (ImGui-style) Rust UI engine with analytical spring animations, clean neutral matte themes, toggleable optical **Liquid Glass**, crisp Semibold typography, SVG/PNG/Video media atlas, borderless custom title bar, and a C-ABI DLL (`rainbowui.dll` / `librainbowui.so`).

## Graphics Backends

| Platform | Backend | Crate | Status |
|---|---|---|---|
| **Windows** | DirectX 12 (`Auto` / `--backend dx12`) | `siftx12` (`0.2.0`) | Full multi-pass UI, Liquid Glass, crisp Semibold text, Media Atlas |
| **Windows** | Vulkan (`--backend vulkan`) | `siftvulkan` (`0.1.0`) | Real Win32 `Surface`, `Swapchain`, `RenderPass`, `Framebuffer`, `CommandBuffer`, `Semaphore`/`Fence` |
| **Linux** | Vulkan (`Auto`) | `siftvulkan` (`0.1.0`) | Device/buffer/image/SPIR-V pipeline (X11/Wayland surface awaits upstream `siftvulkan`) |
| **macOS** | Metal | — | Not supported yet |

## Features

- **Toggleable Liquid Glass** (`Theme::glass_enabled`): Switch live between real multi-pass frosted refraction (SDF bevel normals, Snell UV offset, subtle Fresnel rim, skipped blur passes when off) and crisp opaque matte panels.
- **Clean Neutral Themes**: `Graphite`, `Paper`, `Stone`, `Sage` — zero neon gradients.
- **Razor-Sharp Semibold Typography**: Integer pixel-snapped glyph quads, dedicated `POINT` sampler (`s1`), optical stem-weight boost, true `fontdue` ascent/line-height metrics, and Turkish character support.
- **50+ Immediate-Mode Widgets**: Draggable/collapsible/resizable windows, cards, accordions, collapsing headers, scroll areas, buttons (6 variants), toggle switches, checkboxes, radio buttons, sliders, vertical EQ faders, range sliders, drag scrubbers, progress bars, spinners, ring gauges, text/password/OTP inputs, segmented tab bars, combo boxes, HSV color picker, sparklines, bar charts, donut charts, heatmap grid, KPI tiles, data table, timeline, breadcrumbs, pagination, stepper, chips, ratings, tags, calendar, command palette, tooltips, toasts, modals, and alert banners.
- **Unified GPU Media Atlas (`1024×1024`, dirty sub-rect upload)**:
  - **SVG icons** (`resvg` + 22 built-in Lucide-style icons)
  - **Raster images** (`image`: PNG, JPEG, WebP, GIF, BMP)
  - **Video Player** (animated GIF playback, live RGBA frame streaming via `push_frame`, built-in studio demo clip)
- **Borderless Custom Title Bar**: Drag, double-click maximize, 8-direction edge resizing, and animated minimize/maximize/close buttons.
- **Native DLL (`cdylib`) + `build.rs`**: Builds `target/release/rainbowui.dll` exporting clean C-ABI symbols (`rainbowui_version`, `rainbowui_backend_name`, `rainbowui_context_*`) and generates `rainbowui.h` / `rainbowui.def` in `OUT_DIR`.

## Run the Showcase

```bash
# Windows DX12 (default)
cargo run --example showcase --release

# Windows Vulkan (siftvulkan)
cargo run --example showcase --release -- --backend vulkan
```

## Build DLL

```bash
cargo build --release --lib
# Output: target/release/rainbowui.dll (Windows) / target/release/librainbowui.so (Linux)
```

## License

Dual-licensed under MIT OR Apache-2.0.
