//! Windows DirectX 12 rendering backend powered by `siftx12`.
//!
//! Render graph per frame:
//! 1. Animated high-contrast backdrop -> `scene_rt` (full-res)
//! 2. Dual-pass separable Gaussian blur: `scene_rt` -> `blur_temp_rt` -> `blur_rt` (half-res)
//! 3. Blit `scene_rt` + render Layer 0 UI (real optical Liquid Glass!) -> `layer0_rt`
//! 4. Dual-pass blur of `layer0_rt` -> `blur_temp_rt` -> `blur_rt` (so modals/dropdowns/toasts
//!    genuinely refract live UI widgets behind them!)
//! 5. Blit `layer0_rt` + render Layer 1 overlay UI -> swapchain back buffer -> Present!

use std::mem::size_of;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use siftx12::{
    Buffer, BufferDesc, ClearColor, CommandAllocator, CommandList, CommandListType, CommandQueue,
    DescriptorHeap, DescriptorHeapType, Device, DxgiFactory, FeatureLevel, Fence, HeapType,
    PixelFormat, PrimitiveTopology, ResourceState, ScissorRect, ShaderStage, SwapChain,
    SwapChainDesc, Texture2D, Texture2DDesc, Viewport, align_up_checked, compile_hlsl,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::Win32::Graphics::Direct3D12::{
    D3D_ROOT_SIGNATURE_VERSION_1_0, D3D12_BLEND_DESC, D3D12_BLEND_INV_SRC_ALPHA, D3D12_BLEND_ONE,
    D3D12_BLEND_OP_ADD, D3D12_BLEND_SRC_ALPHA, D3D12_BLEND_ZERO, D3D12_COLOR_WRITE_ENABLE_ALL,
    D3D12_COMPARISON_FUNC_ALWAYS, D3D12_CONSERVATIVE_RASTERIZATION_MODE_OFF, D3D12_CULL_MODE_NONE,
    D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, D3D12_DEPTH_STENCIL_DESC, D3D12_DESCRIPTOR_RANGE,
    D3D12_DESCRIPTOR_RANGE_TYPE_SRV, D3D12_FILL_MODE_SOLID, D3D12_FILTER_MIN_MAG_MIP_LINEAR,
    D3D12_FILTER_MIN_MAG_MIP_POINT,
    D3D12_GRAPHICS_PIPELINE_STATE_DESC, D3D12_INDEX_BUFFER_STRIP_CUT_VALUE_DISABLED,
    D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, D3D12_INPUT_ELEMENT_DESC, D3D12_INPUT_LAYOUT_DESC,
    D3D12_LOGIC_OP_NOOP, D3D12_PIPELINE_STATE_FLAG_NONE, D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, D3D12_RASTERIZER_DESC, D3D12_RENDER_TARGET_BLEND_DESC,
    D3D12_ROOT_CONSTANTS, D3D12_ROOT_DESCRIPTOR_TABLE, D3D12_ROOT_PARAMETER,
    D3D12_ROOT_PARAMETER_0, D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
    D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, D3D12_ROOT_SIGNATURE_DESC,
    D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT, D3D12_SHADER_BYTECODE,
    D3D12_SHADER_RESOURCE_VIEW_DESC, D3D12_SHADER_RESOURCE_VIEW_DESC_0,
    D3D12_SHADER_VISIBILITY_ALL, D3D12_SHADER_VISIBILITY_PIXEL, D3D12_SRV_DIMENSION_TEXTURE2D,
    D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK, D3D12_STATIC_SAMPLER_DESC,
    D3D12_SUBRESOURCE_FOOTPRINT, D3D12_TEX2D_SRV, D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
    D3D12_TEXTURE_COPY_LOCATION, D3D12_TEXTURE_COPY_LOCATION_0,
    D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12SerializeRootSignature, ID3D12PipelineState, ID3D12Resource, ID3D12RootSignature,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};
use windows::core::PCSTR;

use crate::backend::{BackendError, BackendInfo, BackendKind, GraphicsBackend};
use crate::context::Context;
use crate::draw::UiVertex;
use crate::font::ATLAS_SIZE;
use crate::media::MEDIA_ATLAS_SIZE;

use shaders::{BACKDROP_HLSL, BLUR_HLSL, UI_HLSL};

pub mod shaders;

const BUFFER_COUNT: u32 = 2;
const MAX_VERTS: usize = 16_384;
const MAX_INDICES: usize = 49_152;

// SRV descriptor heap indices
const SRV_FONT: u32 = 0;
const SRV_SCENE: u32 = 1;
const SRV_BLUR_TEMP: u32 = 2;
const SRV_BLUR: u32 = 3;
const SRV_LAYER0: u32 = 4;
const SRV_MEDIA: u32 = 5;

// RTV descriptor heap indices
const RTV_BACKBUFFER_0: u32 = 0;
const RTV_SCENE: u32 = 2;
const RTV_BLUR_TEMP: u32 = 3;
const RTV_BLUR: u32 = 4;
const RTV_LAYER0: u32 = 5;

fn map_err(e: impl std::fmt::Display) -> BackendError {
    BackendError::Render(e.to_string())
}

fn init_err(e: impl std::fmt::Display) -> BackendError {
    BackendError::Init(e.to_string())
}

/// DirectX 12 renderer built on `siftx12` with multi-pass Liquid Glass refraction.
pub struct Dx12Backend {
    info: BackendInfo,
    device: Device,
    queue: CommandQueue,
    allocator: CommandAllocator,
    cmd_list: CommandList,
    fence: Fence,
    swapchain: SwapChain,
    back_buffers: Vec<ID3D12Resource>,
    rtv_heap: DescriptorHeap,
    srv_heap: DescriptorHeap,
    root_sig: ID3D12RootSignature,
    pso_backdrop: ID3D12PipelineState,
    pso_blit: ID3D12PipelineState,
    pso_blur: ID3D12PipelineState,
    pso_ui: ID3D12PipelineState,
    scene_rt: Texture2D,
    layer0_rt: Texture2D,
    blur_temp_rt: Texture2D,
    blur_rt: Texture2D,
    font_tex: Texture2D,
    font_in_srv_state: bool,
    font_upload_buf: Buffer,
    media_tex: Texture2D,
    media_in_srv_state: bool,
    media_upload_buf: Buffer,
    vertex_buf: Buffer,
    index_buf: Buffer,
    width: u32,
    height: u32,
}

impl Dx12Backend {
    /// Creates a new `siftx12` DX12 backend attached to any `winit` / `raw-window-handle` window.
    pub fn new<W: HasWindowHandle>(window: &W, width: u32, height: u32) -> Result<Self, BackendError> {
        let width = width.max(1);
        let height = height.max(1);

        let handle = window.window_handle().map_err(init_err)?;
        let hwnd = match handle.as_raw() {
            RawWindowHandle::Win32(h) => HWND(h.hwnd.get() as *mut _),
            _ => {
                return Err(BackendError::UnsupportedPlatform(
                    "DX12 backend requires a Win32 HWND",
                ));
            }
        };

        let factory = DxgiFactory::new(cfg!(debug_assertions)).map_err(init_err)?;
        let adapter = factory.best_hardware_or_warp_adapter().map_err(init_err)?;
        let ad_info = adapter.info().clone();
        let device = Device::new(&adapter, FeatureLevel::D3D12_0).map_err(init_err)?;

        let queue = device
            .create_command_queue(CommandListType::Direct)
            .map_err(init_err)?;
        let allocator = device
            .create_command_allocator(CommandListType::Direct)
            .map_err(init_err)?;
        let cmd_list = device
            .create_command_list(CommandListType::Direct, &allocator)
            .map_err(init_err)?;
        let fence = device.create_fence(0).map_err(init_err)?;

        let sc_desc = SwapChainDesc::new(width, height, BUFFER_COUNT).map_err(init_err)?;
        // SAFETY: `hwnd` is a valid live window handle provided by the caller; `window` outlives backend.
        let swapchain =
            unsafe { SwapChain::new_for_hwnd(&factory, &queue, hwnd, &sc_desc) }.map_err(init_err)?;

        let rtv_heap = device
            .create_descriptor_heap(DescriptorHeapType::Rtv, 8, false)
            .map_err(init_err)?;
        let srv_heap = device
            .create_descriptor_heap(DescriptorHeapType::CbvSrvUav, 8, true)
            .map_err(init_err)?;

        let root_sig = build_root_signature(&device)?;

        // Compile HLSL shaders via siftx12!
        let backdrop_vs = compile_hlsl(BACKDROP_HLSL, "vs_main", ShaderStage::Vertex, false).map_err(init_err)?;
        let backdrop_ps = compile_hlsl(BACKDROP_HLSL, "ps_main", ShaderStage::Pixel, false).map_err(init_err)?;
        let blur_vs = compile_hlsl(BLUR_HLSL, "vs_main", ShaderStage::Vertex, false).map_err(init_err)?;
        let blit_ps = compile_hlsl(BLUR_HLSL, "ps_blit", ShaderStage::Pixel, false).map_err(init_err)?;
        let blur_ps = compile_hlsl(BLUR_HLSL, "ps_blur", ShaderStage::Pixel, false).map_err(init_err)?;
        let ui_vs = compile_hlsl(UI_HLSL, "vs_main", ShaderStage::Vertex, false).map_err(init_err)?;
        let ui_ps = compile_hlsl(UI_HLSL, "ps_main", ShaderStage::Pixel, false).map_err(init_err)?;

        let pso_backdrop = create_pso(&device, &root_sig, backdrop_vs.as_bytes(), backdrop_ps.as_bytes(), false, false)?;
        let pso_blit = create_pso(&device, &root_sig, blur_vs.as_bytes(), blit_ps.as_bytes(), false, false)?;
        let pso_blur = create_pso(&device, &root_sig, blur_vs.as_bytes(), blur_ps.as_bytes(), false, false)?;
        let pso_ui = create_pso(&device, &root_sig, ui_vs.as_bytes(), ui_ps.as_bytes(), true, true)?;

        // Font atlas texture & upload staging buffer
        let font_desc = Texture2DDesc::new(ATLAS_SIZE, ATLAS_SIZE, PixelFormat::R8G8B8A8Unorm)
            .map_err(init_err)?
            .with_initial_state(ResourceState::CopyDest);
        let font_tex = device.create_texture_2d(&font_desc).map_err(init_err)?;
        let font_upload_size = font_desc.copy_buffer_size().map_err(init_err)?;
        let font_upload_buf = device
            .create_buffer(&BufferDesc::new(font_upload_size, HeapType::Upload).map_err(init_err)?)
            .map_err(init_err)?;
        create_texture_srv(&device, font_tex.raw(), &srv_heap, SRV_FONT)?;

        // Unified Media Atlas texture (SVG icons, PNG/JPEG/WebP images, live Video frames)
        let media_desc =
            Texture2DDesc::new(MEDIA_ATLAS_SIZE, MEDIA_ATLAS_SIZE, PixelFormat::R8G8B8A8Unorm)
                .map_err(init_err)?
                .with_initial_state(ResourceState::CopyDest);
        let media_tex = device.create_texture_2d(&media_desc).map_err(init_err)?;
        let media_upload_size = media_desc.copy_buffer_size().map_err(init_err)?;
        let media_upload_buf = device
            .create_buffer(&BufferDesc::new(media_upload_size, HeapType::Upload).map_err(init_err)?)
            .map_err(init_err)?;
        create_texture_srv(&device, media_tex.raw(), &srv_heap, SRV_MEDIA)?;

        // Dynamic vertex & index buffers
        let vb_bytes = (MAX_VERTS * size_of::<UiVertex>()) as u64;
        let ib_bytes = (MAX_INDICES * size_of::<u32>()) as u64;
        let vertex_buf = device
            .create_buffer(&BufferDesc::new(vb_bytes, HeapType::Upload).map_err(init_err)?)
            .map_err(init_err)?;
        let index_buf = device
            .create_buffer(&BufferDesc::new(ib_bytes, HeapType::Upload).map_err(init_err)?)
            .map_err(init_err)?;

        let (scene_rt, layer0_rt, blur_temp_rt, blur_rt) =
            create_render_targets(&device, &rtv_heap, &srv_heap, width, height)?;

        let mut back_buffers = Vec::with_capacity(BUFFER_COUNT as usize);
        for i in 0..BUFFER_COUNT {
            let bb = swapchain.back_buffer(i).map_err(init_err)?;
            let rtv = rtv_heap.cpu_handle(RTV_BACKBUFFER_0 + i).map_err(init_err)?;
            device
                .create_render_target_view_raw(&bb, rtv)
                .map_err(init_err)?;
            back_buffers.push(bb);
        }

        let info = BackendInfo {
            kind: BackendKind::DirectX12,
            adapter_name: ad_info.description,
            is_software: ad_info.is_software,
        };

        Ok(Self {
            info,
            device,
            queue,
            allocator,
            cmd_list,
            fence,
            swapchain,
            back_buffers,
            rtv_heap,
            srv_heap,
            root_sig,
            pso_backdrop,
            pso_blit,
            pso_blur,
            pso_ui,
            scene_rt,
            layer0_rt,
            blur_temp_rt,
            blur_rt,
            font_tex,
            font_in_srv_state: false,
            font_upload_buf,
            media_tex,
            media_in_srv_state: false,
            media_upload_buf,
            vertex_buf,
            index_buf,
            width,
            height,
        })
    }

    fn upload_dirty_subrect_inline(
        raw_cmd: &windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList,
        rec: &mut siftx12::CommandRecorder<'_>,
        tex: &Texture2D,
        upload_buf: &mut Buffer,
        in_srv_state: &mut bool,
        src_pixels: &[u8],
        atlas_w: u32,
        region: (u32, u32, u32, u32),
    ) -> Result<(), BackendError> {
        let (rx, ry, rw, rh) = region;
        if rw == 0 || rh == 0 {
            return Ok(());
        }
        let row_bytes = (rw * 4) as usize;
        let pitch = align_up_checked(row_bytes as u64, 256).map_err(map_err)? as usize;
        let atlas_row_bytes = (atlas_w * 4) as usize;
        {
            let mut mapped = upload_buf.map_write().map_err(map_err)?;
            for y in 0..rh as usize {
                let src_off = (ry as usize + y) * atlas_row_bytes + (rx as usize) * 4;
                let dst_off = y * pitch;
                mapped[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&src_pixels[src_off..src_off + row_bytes]);
            }
        }

        if *in_srv_state {
            rec.texture_barrier(
                tex,
                ResourceState::PixelShaderResource,
                ResourceState::CopyDest,
            )
            .map_err(map_err)?;
        }

        let dst_loc = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(tex.raw().clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        };
        let src_loc = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(upload_buf.raw().clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        Width: rw,
                        Height: rh,
                        Depth: 1,
                        RowPitch: pitch as u32,
                    },
                },
            },
        };
        // SAFETY: `raw_cmd` is open; dst/src are valid resources and pitch is 256-byte aligned.
        unsafe {
            raw_cmd.CopyTextureRegion(
                &raw const dst_loc,
                rx,
                ry,
                0,
                &raw const src_loc,
                None,
            );
        }
        let _ = std::mem::ManuallyDrop::into_inner(dst_loc.pResource);
        let _ = std::mem::ManuallyDrop::into_inner(src_loc.pResource);

        rec.texture_barrier(
            tex,
            ResourceState::CopyDest,
            ResourceState::PixelShaderResource,
        )
        .map_err(map_err)?;
        *in_srv_state = true;
        Ok(())
    }
}

impl GraphicsBackend for Dx12Backend {
    fn info(&self) -> &BackendInfo {
        &self.info
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), BackendError> {
        if width == 0 || height == 0 || (width == self.width && height == self.height) {
            return Ok(());
        }
        self.fence.flush_queue(&self.queue).map_err(map_err)?;
        self.queue.wait_idle().map_err(map_err)?;
        self.queue.reclaim_completed();

        // Release ALL retained COM references to previous swapchain back buffers inside
        // `siftx12::CommandList` before calling `IDXGISwapChain3::ResizeBuffers`, otherwise
        // DXGI rejects the resize with DXGI_ERROR_INVALID_CALL.
        self.back_buffers.clear();
        {
            let rec = self.cmd_list.begin(&self.allocator).map_err(map_err)?;
            rec.finish().map_err(map_err)?;
        }
        self.allocator.reset().map_err(map_err)?;

        let resize_res = self.swapchain.resize_buffers(width, height);
        // Always re-acquire back buffers (even on error) so `self.back_buffers` is never empty.
        for i in 0..BUFFER_COUNT {
            if let Ok(bb) = self.swapchain.back_buffer(i) {
                if let Ok(rtv) = self.rtv_heap.cpu_handle(RTV_BACKBUFFER_0 + i) {
                    let _ = self.device.create_render_target_view_raw(&bb, rtv);
                }
                self.back_buffers.push(bb);
            }
        }
        resize_res.map_err(map_err)?;

        let (scene_rt, layer0_rt, blur_temp_rt, blur_rt) =
            create_render_targets(&self.device, &self.rtv_heap, &self.srv_heap, width, height)?;
        self.scene_rt = scene_rt;
        self.layer0_rt = layer0_rt;
        self.blur_temp_rt = blur_temp_rt;
        self.blur_rt = blur_rt;
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<(), BackendError> {
        if self.back_buffers.len() < BUFFER_COUNT as usize {
            return Ok(());
        }

        // Upload dynamic UI vertices & indices
        let v_count = ctx.draw.vertices.len().min(MAX_VERTS);
        let i_count = ctx.draw.indices.len().min(MAX_INDICES);
        if v_count > 0 {
            let v_bytes: &[u8] = bytemuck::cast_slice(&ctx.draw.vertices[..v_count]);
            self.vertex_buf.write_bytes(0, v_bytes).map_err(map_err)?;
        }
        if i_count > 0 {
            let i_bytes: &[u8] = bytemuck::cast_slice(&ctx.draw.indices[..i_count]);
            self.index_buf.write_bytes(0, i_bytes).map_err(map_err)?;
        }

        let bb_idx = self.swapchain.current_back_buffer_index();
        let half_w = (self.width / 2).max(1);
        let half_h = (self.height / 2).max(1);
        let full_vp = Viewport::new(0.0, 0.0, self.width as f32, self.height as f32, 0.0, 1.0)
            .map_err(map_err)?;
        let full_sc = ScissorRect::new(0, 0, self.width as i32, self.height as i32).map_err(map_err)?;
        let half_vp = Viewport::new(0.0, 0.0, half_w as f32, half_h as f32, 0.0, 1.0)
            .map_err(map_err)?;
        let half_sc = ScissorRect::new(0, 0, half_w as i32, half_h as i32).map_err(map_err)?;

        let time = ctx.anim.time as f32;
        let style = ctx.theme.backdrop_style as f32;
        let cur_x = ctx.input.mouse_pos.x;
        let cur_y = ctx.input.mouse_pos.y;
        let base_consts = [
            self.width as f32,
            self.height as f32,
            time,
            style,
            cur_x,
            cur_y,
            0.0,
            0.0,
        ];
        let blur_h_consts = [
            half_w as f32,
            half_h as f32,
            time,
            style,
            cur_x,
            cur_y,
            1.0 / half_w as f32,
            0.0,
        ];
        let blur_v_consts = [
            half_w as f32,
            half_h as f32,
            time,
            style,
            cur_x,
            cur_y,
            0.0,
            1.0 / half_h as f32,
        ];
        let blur_h2_consts = [
            half_w as f32,
            half_h as f32,
            time,
            style,
            cur_x,
            cur_y,
            1.9 / half_w as f32,
            0.0,
        ];
        let blur_v2_consts = [
            half_w as f32,
            half_h as f32,
            time,
            style,
            cur_x,
            cur_y,
            0.0,
            1.9 / half_h as f32,
        ];

    let clear = ClearColor::new(
        ctx.theme.background.r,
        ctx.theme.background.g,
        ctx.theme.background.b,
        1.0,
    )
    .map_err(map_err)?;
    let glass_enabled = ctx.theme.glass_enabled;

        let raw_cmd = self.cmd_list.raw().clone();
        let mut rec = self.cmd_list.begin(&self.allocator).map_err(map_err)?;

        // Inline dirty sub-rect uploads inside the SAME frame command list
        // (eliminates 2 full GPU pipeline flushes per frame & cuts memcpy by 50×!)
        if ctx.font.dirty {
            Self::upload_dirty_subrect_inline(
                &raw_cmd,
                &mut rec,
                &self.font_tex,
                &mut self.font_upload_buf,
                &mut self.font_in_srv_state,
                &ctx.font.pixels,
                ATLAS_SIZE,
                (0, 0, ATLAS_SIZE, ATLAS_SIZE),
            )?;
            ctx.font.dirty = false;
        } else if !self.font_in_srv_state {
            rec.texture_barrier(
                &self.font_tex,
                ResourceState::CopyDest,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            self.font_in_srv_state = true;
        }

        if let Some(dr) = ctx.media.dirty_rect {
            Self::upload_dirty_subrect_inline(
                &raw_cmd,
                &mut rec,
                &self.media_tex,
                &mut self.media_upload_buf,
                &mut self.media_in_srv_state,
                &ctx.media.pixels,
                MEDIA_ATLAS_SIZE,
                (dr.x, dr.y, dr.w, dr.h),
            )?;
            ctx.media.clear_dirty();
        } else if !self.media_in_srv_state {
            rec.texture_barrier(
                &self.media_tex,
                ResourceState::CopyDest,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            self.media_in_srv_state = true;
        }

        rec.set_descriptor_heaps(&[&self.srv_heap]).map_err(map_err)?;
        // SAFETY: `raw_cmd` is currently open for recording and `self.root_sig` is valid.
        unsafe {
            raw_cmd.SetGraphicsRootSignature(&self.root_sig);
        }

        // ---------------------------------------------------------------------
        // PASS 1: Render backdrop -> `scene_rt` (clean solid color when glass OFF,
        // minimal architectural studio backdrop when glass ON)
        // ---------------------------------------------------------------------
        let rtv_scene = self.rtv_heap.cpu_handle(RTV_SCENE).map_err(map_err)?;
        rec.set_render_targets(&[rtv_scene], None).map_err(map_err)?;
        rec.clear_render_target_view(rtv_scene, clear).map_err(map_err)?;
        rec.set_viewports(&[full_vp]);
        rec.set_scissor_rects(&[full_sc]);
        rec.set_primitive_topology(PrimitiveTopology::TriangleList);
        if glass_enabled {
            // SAFETY: valid graphics PSO.
            unsafe {
                raw_cmd.SetPipelineState(&self.pso_backdrop);
                let u32s: [u32; 8] = bytemuck::cast(base_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
        }

        // ---------------------------------------------------------------------
        // PASS 2: Dual-pass separable Gaussian blur (skipped when glass OFF!)
        // ---------------------------------------------------------------------
        rec.texture_barrier(
            &self.scene_rt,
            ResourceState::RenderTarget,
            ResourceState::PixelShaderResource,
        )
        .map_err(map_err)?;

        let rtv_bt = self.rtv_heap.cpu_handle(RTV_BLUR_TEMP).map_err(map_err)?;
        let rtv_blur = self.rtv_heap.cpu_handle(RTV_BLUR).map_err(map_err)?;
        if glass_enabled {
            rec.set_render_targets(&[rtv_bt], None).map_err(map_err)?;
            rec.set_viewports(&[half_vp]);
            rec.set_scissor_rects(&[half_sc]);
            // SAFETY: valid blur PSO & bound SRV heap.
            unsafe {
                raw_cmd.SetPipelineState(&self.pso_blur);
                let gpu = self.srv_heap.gpu_handle(SRV_SCENE).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_h_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }

            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            rec.set_render_targets(&[rtv_blur], None).map_err(map_err)?;
            // SAFETY: valid blur PSO & bound SRV heap.
            unsafe {
                let gpu = self.srv_heap.gpu_handle(SRV_BLUR_TEMP).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_v_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
            // Second ping-pong Gaussian pass (wider spread) for silky optical frost!
            rec.texture_barrier(
                &self.blur_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::PixelShaderResource,
                ResourceState::RenderTarget,
            )
            .map_err(map_err)?;
            rec.set_render_targets(&[rtv_bt], None).map_err(map_err)?;
            // SAFETY: valid blur PSO & bound SRV heap.
            unsafe {
                let gpu = self.srv_heap.gpu_handle(SRV_BLUR).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_h2_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            rec.texture_barrier(
                &self.blur_rt,
                ResourceState::PixelShaderResource,
                ResourceState::RenderTarget,
            )
            .map_err(map_err)?;
            rec.set_render_targets(&[rtv_blur], None).map_err(map_err)?;
            // SAFETY: valid blur PSO & bound SRV heap.
            unsafe {
                let gpu = self.srv_heap.gpu_handle(SRV_BLUR_TEMP).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_v2_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
        } else {
            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
        }
        rec.texture_barrier(
            &self.blur_rt,
            ResourceState::RenderTarget,
            ResourceState::PixelShaderResource,
        )
        .map_err(map_err)?;

        // ---------------------------------------------------------------------
        // PASS 3: Blit `scene_rt` + render Layer 0 UI -> `layer0_rt`
        // ---------------------------------------------------------------------
        let rtv_l0 = self.rtv_heap.cpu_handle(RTV_LAYER0).map_err(map_err)?;
        rec.set_render_targets(&[rtv_l0], None).map_err(map_err)?;
        rec.set_viewports(&[full_vp]);
        rec.set_scissor_rects(&[full_sc]);
        // SAFETY: blit `scene_rt` to `layer0_rt`.
        unsafe {
            raw_cmd.SetPipelineState(&self.pso_blit);
            let gpu = self.srv_heap.gpu_handle(SRV_SCENE).map_err(map_err)?;
            raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
            let u32s: [u32; 8] = bytemuck::cast(base_consts);
            raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
            raw_cmd.DrawInstanced(3, 1, 0, 0);
        }

        if i_count > 0 && v_count > 0 {
            rec.set_vertex_buffer(0, &self.vertex_buf, size_of::<UiVertex>() as u32)
                .map_err(map_err)?;
            rec.set_index_buffer(&self.index_buf, siftx12::IndexFormat::U32)
                .map_err(map_err)?;
            // SAFETY: bind UI PSO + font (t0) + sharp scene (t1) + blurred scene (t2)
            unsafe {
                raw_cmd.SetPipelineState(&self.pso_ui);
                let g_font = self.srv_heap.gpu_handle(SRV_FONT).map_err(map_err)?;
                let g_sharp = self.srv_heap.gpu_handle(SRV_SCENE).map_err(map_err)?;
                let g_blur = self.srv_heap.gpu_handle(SRV_BLUR).map_err(map_err)?;
                let g_media = self.srv_heap.gpu_handle(SRV_MEDIA).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, g_font.raw());
                raw_cmd.SetGraphicsRootDescriptorTable(2, g_sharp.raw());
                raw_cmd.SetGraphicsRootDescriptorTable(3, g_blur.raw());
                raw_cmd.SetGraphicsRootDescriptorTable(4, g_media.raw());
            }

            for cmd in &ctx.draw.commands {
                if cmd.layer != 0 || cmd.index_count == 0 {
                    continue;
                }
                let sc = clamp_scissor(cmd.clip_rect, self.width, self.height);
                if sc.right <= sc.left || sc.bottom <= sc.top {
                    continue;
                }
                rec.set_scissor_rects(&[sc]);
                // SAFETY: index range checked against `i_count`.
                let end = cmd.index_offset.saturating_add(cmd.index_count) as usize;
                if end <= i_count {
                    unsafe {
                        raw_cmd.DrawIndexedInstanced(cmd.index_count, 1, cmd.index_offset, 0, 0);
                    }
                }
            }
        }

        // ---------------------------------------------------------------------
        // PASS 4: Re-blur `layer0_rt` so floating popups/modals/toasts refract UI!
        // ---------------------------------------------------------------------
        rec.texture_barrier(
            &self.layer0_rt,
            ResourceState::RenderTarget,
            ResourceState::PixelShaderResource,
        )
        .map_err(map_err)?;
        rec.texture_barrier(
            &self.blur_temp_rt,
            ResourceState::PixelShaderResource,
            ResourceState::RenderTarget,
        )
        .map_err(map_err)?;
        rec.texture_barrier(
            &self.blur_rt,
            ResourceState::PixelShaderResource,
            ResourceState::RenderTarget,
        )
        .map_err(map_err)?;

        let has_layer1 = ctx.draw.commands.iter().any(|c| c.layer == 1 && c.index_count > 0);
        if glass_enabled && has_layer1 {
            rec.set_render_targets(&[rtv_bt], None).map_err(map_err)?;
            rec.set_viewports(&[half_vp]);
            rec.set_scissor_rects(&[half_sc]);
            // SAFETY: horizontal blur of `layer0_rt` -> `blur_temp_rt`
            unsafe {
                raw_cmd.SetPipelineState(&self.pso_blur);
                let gpu = self.srv_heap.gpu_handle(SRV_LAYER0).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_h_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            rec.set_render_targets(&[rtv_blur], None).map_err(map_err)?;
            // SAFETY: vertical blur of `blur_temp_rt` -> `blur_rt`
            unsafe {
                let gpu = self.srv_heap.gpu_handle(SRV_BLUR_TEMP).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_v_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
            // Second ping-pong Gaussian pass for silky Layer 1 dialog/dropdown frost!
            rec.texture_barrier(
                &self.blur_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::PixelShaderResource,
                ResourceState::RenderTarget,
            )
            .map_err(map_err)?;
            rec.set_render_targets(&[rtv_bt], None).map_err(map_err)?;
            // SAFETY: valid blur PSO & bound SRV heap.
            unsafe {
                let gpu = self.srv_heap.gpu_handle(SRV_BLUR).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_h2_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
            rec.texture_barrier(
                &self.blur_rt,
                ResourceState::PixelShaderResource,
                ResourceState::RenderTarget,
            )
            .map_err(map_err)?;
            rec.set_render_targets(&[rtv_blur], None).map_err(map_err)?;
            // SAFETY: valid blur PSO & bound SRV heap.
            unsafe {
                let gpu = self.srv_heap.gpu_handle(SRV_BLUR_TEMP).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
                let u32s: [u32; 8] = bytemuck::cast(blur_v2_consts);
                raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
                raw_cmd.DrawInstanced(3, 1, 0, 0);
            }
        } else {
            rec.texture_barrier(
                &self.blur_temp_rt,
                ResourceState::RenderTarget,
                ResourceState::PixelShaderResource,
            )
            .map_err(map_err)?;
        }
        rec.texture_barrier(
            &self.blur_rt,
            ResourceState::RenderTarget,
            ResourceState::PixelShaderResource,
        )
        .map_err(map_err)?;

        // ---------------------------------------------------------------------
        // PASS 5: Composite `layer0_rt` + Layer 1 overlay UI -> swapchain back buffer!
        // ---------------------------------------------------------------------
        let Some(bb) = self.back_buffers.get(bb_idx as usize) else {
            return Err(BackendError::Render(format!(
                "missing back buffer at index {bb_idx} (len={})",
                self.back_buffers.len()
            )));
        };
        rec.raw_resource_barrier(bb, ResourceState::Present, ResourceState::RenderTarget)
            .map_err(map_err)?;
        let rtv_bb = self
            .rtv_heap
            .cpu_handle(RTV_BACKBUFFER_0 + bb_idx)
            .map_err(map_err)?;
        rec.set_render_targets(&[rtv_bb], None).map_err(map_err)?;
        rec.set_viewports(&[full_vp]);
        rec.set_scissor_rects(&[full_sc]);
        // SAFETY: blit `layer0_rt` to swapchain back buffer.
        unsafe {
            raw_cmd.SetPipelineState(&self.pso_blit);
            let gpu = self.srv_heap.gpu_handle(SRV_LAYER0).map_err(map_err)?;
            raw_cmd.SetGraphicsRootDescriptorTable(1, gpu.raw());
            let u32s: [u32; 8] = bytemuck::cast(base_consts);
            raw_cmd.SetGraphicsRoot32BitConstants(0, 8, u32s.as_ptr().cast(), 0);
            raw_cmd.DrawInstanced(3, 1, 0, 0);
        }

        if i_count > 0 && v_count > 0 {
            // SAFETY: bind UI PSO + font (t0) + sharp layer0 (t1) + blurred layer0 (t2) + media (t3)
            unsafe {
                raw_cmd.SetPipelineState(&self.pso_ui);
                let g_font = self.srv_heap.gpu_handle(SRV_FONT).map_err(map_err)?;
                let g_sharp = self.srv_heap.gpu_handle(SRV_LAYER0).map_err(map_err)?;
                let g_blur = self.srv_heap.gpu_handle(SRV_BLUR).map_err(map_err)?;
                let g_media = self.srv_heap.gpu_handle(SRV_MEDIA).map_err(map_err)?;
                raw_cmd.SetGraphicsRootDescriptorTable(1, g_font.raw());
                raw_cmd.SetGraphicsRootDescriptorTable(2, g_sharp.raw());
                raw_cmd.SetGraphicsRootDescriptorTable(3, g_blur.raw());
                raw_cmd.SetGraphicsRootDescriptorTable(4, g_media.raw());
            }

            for cmd in &ctx.draw.commands {
                if cmd.layer != 1 || cmd.index_count == 0 {
                    continue;
                }
                let sc = clamp_scissor(cmd.clip_rect, self.width, self.height);
                if sc.right <= sc.left || sc.bottom <= sc.top {
                    continue;
                }
                rec.set_scissor_rects(&[sc]);
                let end = cmd.index_offset.saturating_add(cmd.index_count) as usize;
                if end <= i_count {
                    unsafe {
                        raw_cmd.DrawIndexedInstanced(cmd.index_count, 1, cmd.index_offset, 0, 0);
                    }
                }
            }
        }

        // Restore offscreen targets to RenderTarget for clean next frame
        rec.texture_barrier(
            &self.scene_rt,
            ResourceState::PixelShaderResource,
            ResourceState::RenderTarget,
        )
        .map_err(map_err)?;
        rec.texture_barrier(
            &self.layer0_rt,
            ResourceState::PixelShaderResource,
            ResourceState::RenderTarget,
        )
        .map_err(map_err)?;
        rec.texture_barrier(
            &self.blur_temp_rt,
            ResourceState::PixelShaderResource,
            ResourceState::RenderTarget,
        )
        .map_err(map_err)?;
        rec.texture_barrier(
            &self.blur_rt,
            ResourceState::PixelShaderResource,
            ResourceState::RenderTarget,
        )
        .map_err(map_err)?;
        rec.raw_resource_barrier(bb, ResourceState::RenderTarget, ResourceState::Present)
            .map_err(map_err)?;

        rec.finish().map_err(map_err)?;
        self.queue.execute(&[&self.cmd_list]).map_err(map_err)?;
        self.swapchain.present(1).map_err(map_err)?;
        self.fence.flush_queue(&self.queue).map_err(map_err)?;
        self.allocator.reset().map_err(map_err)?;
        Ok(())
    }
}

fn clamp_scissor(r: crate::math::Rect, w: u32, h: u32) -> ScissorRect {
    let l = r.x.floor().clamp(0.0, w as f32) as i32;
    let t = r.y.floor().clamp(0.0, h as f32) as i32;
    let rr = r.right().ceil().clamp(l as f32, w as f32) as i32;
    let bb = r.bottom().ceil().clamp(t as f32, h as f32) as i32;
    ScissorRect::new(l, t, rr, bb).unwrap_or(ScissorRect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    })
}

fn create_render_targets(
    device: &Device,
    rtv_heap: &DescriptorHeap,
    srv_heap: &DescriptorHeap,
    width: u32,
    height: u32,
) -> Result<(Texture2D, Texture2D, Texture2D, Texture2D), BackendError> {
    let clear = ClearColor::new(0.02, 0.03, 0.06, 1.0).map_err(init_err)?;
    let half_w = (width / 2).max(1);
    let half_h = (height / 2).max(1);

    let mk = |w: u32, h: u32, rtv_i: u32, srv_i: u32| -> Result<Texture2D, BackendError> {
        let desc = Texture2DDesc::new(w, h, PixelFormat::R8G8B8A8Unorm)
            .map_err(init_err)?
            .with_render_target(Some(clear))
            .map_err(init_err)?;
        let tex = device.create_texture_2d(&desc).map_err(init_err)?;
        let rtv = rtv_heap.cpu_handle(rtv_i).map_err(init_err)?;
        device
            .create_render_target_view(&tex, rtv)
            .map_err(init_err)?;
        create_texture_srv(device, tex.raw(), srv_heap, srv_i)?;
        Ok(tex)
    };

    let scene = mk(width, height, RTV_SCENE, SRV_SCENE)?;
    let layer0 = mk(width, height, RTV_LAYER0, SRV_LAYER0)?;
    let blur_temp = mk(half_w, half_h, RTV_BLUR_TEMP, SRV_BLUR_TEMP)?;
    let blur = mk(half_w, half_h, RTV_BLUR, SRV_BLUR)?;
    Ok((scene, layer0, blur_temp, blur))
}

fn create_texture_srv(
    device: &Device,
    resource: &ID3D12Resource,
    srv_heap: &DescriptorHeap,
    slot: u32,
) -> Result<(), BackendError> {
    let handle = srv_heap.cpu_handle(slot).map_err(init_err)?;
    let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV {
                MostDetailedMip: 0,
                MipLevels: 1,
                PlaneSlice: 0,
                ResourceMinLODClamp: 0.0,
            },
        },
    };
    // SAFETY: `resource` is a valid Texture2D and `handle` is bounds-checked in `srv_heap`.
    unsafe {
        device
            .raw()
            .CreateShaderResourceView(resource, Some(&raw const desc), handle.raw());
    }
    Ok(())
}

fn build_root_signature(device: &Device) -> Result<ID3D12RootSignature, BackendError> {
    let ranges = [
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 0,
        },
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 1,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 0,
        },
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 2,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 0,
        },
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 3,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 0,
        },
    ];

    let params = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 8,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &ranges[0],
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &ranges[1],
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &ranges[2],
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &ranges[3],
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];

    let samplers = [
        D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MipLODBias: 0.0,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D12_COMPARISON_FUNC_ALWAYS,
            BorderColor: D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK,
            MinLOD: 0.0,
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_POINT,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MipLODBias: 0.0,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D12_COMPARISON_FUNC_ALWAYS,
            BorderColor: D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK,
            MinLOD: 0.0,
            MaxLOD: f32::MAX,
            ShaderRegister: 1,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];

    let desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: params.len() as u32,
        pParameters: params.as_ptr(),
        NumStaticSamplers: samplers.len() as u32,
        pStaticSamplers: samplers.as_ptr(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT,
    };

    let mut blob: Option<ID3DBlob> = None;
    let mut err: Option<ID3DBlob> = None;
    // SAFETY: `params`, `ranges`, and `sampler` remain valid throughout serialization.
    let res = unsafe {
        D3D12SerializeRootSignature(
            &raw const desc,
            D3D_ROOT_SIGNATURE_VERSION_1_0,
            &raw mut blob,
            Some(&raw mut err),
        )
    };
    if let Err(e) = res {
        return Err(init_err(format!("D3D12SerializeRootSignature: {e}")));
    }
    let blob = blob.ok_or_else(|| init_err("null root signature blob"))?;
    // SAFETY: valid non-null blob returned by D3D12SerializeRootSignature.
    let bytes = unsafe {
        std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
    };
    // SAFETY: `device.raw()` is valid and `bytes` is valid root signature bytecode.
    unsafe { device.raw().CreateRootSignature(0, bytes) }.map_err(init_err)
}

fn create_pso(
    device: &Device,
    root_sig: &ID3D12RootSignature,
    vs: &[u8],
    ps: &[u8],
    with_input_layout: bool,
    alpha_blend: bool,
) -> Result<ID3D12PipelineState, BackendError> {
    let elements = [
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"POSITION".as_ptr().cast()),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 0,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"TEXCOORD".as_ptr().cast()),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 8,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"COLOR".as_ptr().cast()),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 16,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"TEXCOORD".as_ptr().cast()),
            SemanticIndex: 1,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 32,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"TEXCOORD".as_ptr().cast()),
            SemanticIndex: 2,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 40,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"TEXCOORD".as_ptr().cast()),
            SemanticIndex: 3,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 48,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"TEXCOORD".as_ptr().cast()),
            SemanticIndex: 4,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 64,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"TEXCOORD".as_ptr().cast()),
            SemanticIndex: 5,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 80,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(c"TEXCOORD".as_ptr().cast()),
            SemanticIndex: 6,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 96,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
    ];

    let write_mask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
    let rt_blend = if alpha_blend {
        D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            LogicOpEnable: false.into(),
            SrcBlend: D3D12_BLEND_SRC_ALPHA,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: write_mask,
        }
    } else {
        D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: false.into(),
            LogicOpEnable: false.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_ZERO,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_ZERO,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: write_mask,
        }
    };
    let mut blend = D3D12_BLEND_DESC::default();
    blend.RenderTarget[0] = rt_blend;

    let mut rtv_formats = [DXGI_FORMAT_UNKNOWN; 8];
    rtv_formats[0] = DXGI_FORMAT_R8G8B8A8_UNORM;

    let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
        pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
        VS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: vs.as_ptr().cast(),
            BytecodeLength: vs.len(),
        },
        PS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: ps.as_ptr().cast(),
            BytecodeLength: ps.len(),
        },
        BlendState: blend,
        SampleMask: u32::MAX,
        RasterizerState: D3D12_RASTERIZER_DESC {
            FillMode: D3D12_FILL_MODE_SOLID,
            CullMode: D3D12_CULL_MODE_NONE,
            FrontCounterClockwise: false.into(),
            DepthClipEnable: false.into(),
            ConservativeRaster: D3D12_CONSERVATIVE_RASTERIZATION_MODE_OFF,
            ..Default::default()
        },
        DepthStencilState: D3D12_DEPTH_STENCIL_DESC {
            DepthEnable: false.into(),
            StencilEnable: false.into(),
            ..Default::default()
        },
        InputLayout: if with_input_layout {
            D3D12_INPUT_LAYOUT_DESC {
                pInputElementDescs: elements.as_ptr(),
                NumElements: elements.len() as u32,
            }
        } else {
            D3D12_INPUT_LAYOUT_DESC {
                pInputElementDescs: std::ptr::null(),
                NumElements: 0,
            }
        },
        IBStripCutValue: D3D12_INDEX_BUFFER_STRIP_CUT_VALUE_DISABLED,
        PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
        NumRenderTargets: 1,
        RTVFormats: rtv_formats,
        DSVFormat: DXGI_FORMAT_UNKNOWN,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        NodeMask: 0,
        Flags: D3D12_PIPELINE_STATE_FLAG_NONE,
        ..Default::default()
    };

    // SAFETY: all slices and cloned root sig live across the call.
    let res = unsafe { device.raw().CreateGraphicsPipelineState(&raw const desc) };
    let _ = std::mem::ManuallyDrop::into_inner(desc.pRootSignature);
    res.map_err(init_err)
}
