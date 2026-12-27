//! Cross-platform Vulkan 1.0–1.3 backend powered by `siftvulkan` (Windows & Linux).
//!
//! - **Windows**: Creates a real Win32 `VkSurfaceKHR` (`VK_KHR_win32_surface`), `Swapchain`,
//!   `RenderPass`, `ImageView`s, `Framebuffer`s, `CommandPool`, `CommandBuffer`s, `Semaphore`s,
//!   and `Fence` via `siftvulkan` and presents live GPU frames to the window!
//! - **Linux**: Initializes the full `siftvulkan` device, queue, command pool, staging buffers,
//!   offscreen render targets, and SPIR-V validation pipeline (awaiting X11/Wayland surface
//!   helpers upstream in `siftvulkan`).

use siftvulkan::{
    Buffer, BufferDesc, CommandPool, CommandPoolCreateFlags, Device, DeviceDesc, Entry, Fence,
    Format, Image, ImageDesc, ImageUsageFlags, Instance, InstanceDesc, QueueFlags, ShaderModule,
    SpirvCode,
};

#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)]
use siftvulkan::{
    AttachmentDesc, ClearValue, CommandBuffer, CommandBufferUsageFlags, CompositeAlphaFlags,
    Extent2D, Framebuffer, ImageView, ImageViewDesc, PipelineStageFlags, PresentMode, Queue,
    Rect2D, RenderPass, RenderPassDesc, Semaphore, SubmitInfo, Surface, SurfaceTransformFlags,
    Swapchain, SwapchainDesc,
};

use crate::backend::{BackendError, BackendInfo, BackendKind, GraphicsBackend};
use crate::context::Context;
use crate::draw::UiVertex;

pub mod shaders;

const MAX_VERTS: usize = 16_384;
const MAX_INDICES: usize = 49_152;

fn init_err(e: impl std::fmt::Display) -> BackendError {
    BackendError::Init(e.to_string())
}

fn render_err(e: impl std::fmt::Display) -> BackendError {
    BackendError::Render(e.to_string())
}

#[cfg(windows)]
struct PresentState {
    surface: Surface,
    swapchain: Option<Swapchain>,
    render_pass: RenderPass,
    _image_views: Vec<ImageView>,
    framebuffers: Vec<Framebuffer>,
    cmd_bufs: Vec<CommandBuffer>,
    queue: Queue,
    img_available: Semaphore,
    render_done: Semaphore,
    format: Format,
}

/// Cross-platform Vulkan backend built on `siftvulkan`.
pub struct VulkanBackend {
    info: BackendInfo,
    _entry: Entry,
    _instance: Instance,
    device: Device,
    command_pool: CommandPool,
    fence: Fence,
    vertex_buf: Buffer,
    index_buf: Buffer,
    _scene_img: Image,
    _blur_img: Image,
    #[cfg(windows)]
    present: Option<PresentState>,
    width: u32,
    height: u32,
}

impl VulkanBackend {
    /// Initializes a headless/offscreen `siftvulkan` backend (Linux default).
    pub fn new(width: u32, height: u32) -> Result<Self, BackendError> {
        let width = width.max(1);
        let height = height.max(1);

        let entry = Entry::load().map_err(init_err)?;
        let instance = Instance::new(&entry, &InstanceDesc::new("rainbowui")).map_err(init_err)?;
        let physical = instance.select_best_physical_device().map_err(init_err)?;
        let p_info = physical.info();
        let qf = physical
            .find_queue_family(QueueFlags::GRAPHICS)
            .ok_or_else(|| init_err("no Vulkan graphics queue family found"))?;
        let device = Device::new(&physical, &DeviceDesc::single_queue(qf)).map_err(init_err)?;

        let command_pool = CommandPool::new(
            &device,
            qf,
            CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
        )
        .map_err(init_err)?;
        let fence = Fence::new(&device, false).map_err(init_err)?;

        let vb_bytes = (MAX_VERTS * std::mem::size_of::<UiVertex>()) as u64;
        let ib_bytes = (MAX_INDICES * std::mem::size_of::<u32>()) as u64;
        let vertex_buf = Buffer::new(&device, &BufferDesc::staging(vb_bytes)).map_err(init_err)?;
        let index_buf = Buffer::new(&device, &BufferDesc::staging(ib_bytes)).map_err(init_err)?;

        let scene_img = create_offscreen(&device, width, height)?;
        let blur_img = create_offscreen(&device, (width / 2).max(1), (height / 2).max(1))?;

        let info = BackendInfo {
            kind: BackendKind::Vulkan,
            adapter_name: p_info.name.clone(),
            is_software: false,
        };

        Ok(Self {
            info,
            _entry: entry,
            _instance: instance,
            device,
            command_pool,
            fence,
            vertex_buf,
            index_buf,
            _scene_img: scene_img,
            _blur_img: blur_img,
            #[cfg(windows)]
            present: None,
            width,
            height,
        })
    }

    /// Creates a windowed **Vulkan (`siftvulkan`)** backend bound to a Win32 `HWND` on Windows.
    #[cfg(windows)]
    pub fn new_for_window<W: HasWindowHandle>(
        window: &W,
        width: u32,
        height: u32,
    ) -> Result<Self, BackendError> {
        let width = width.max(1);
        let height = height.max(1);

        let handle = window.window_handle().map_err(init_err)?;
        let (hinstance, hwnd) = match handle.as_raw() {
            RawWindowHandle::Win32(h) => {
                let hinst = h
                    .hinstance
                    .map(|v| v.get() as *const std::ffi::c_void)
                    .unwrap_or(std::ptr::null());
                (hinst, h.hwnd.get() as *const std::ffi::c_void)
            }
            _ => {
                return Err(BackendError::UnsupportedPlatform(
                    "Windows Vulkan surface requires a Win32 HWND",
                ));
            }
        };

        let entry = Entry::load().map_err(init_err)?;
        let inst_desc = InstanceDesc::new("rainbowui")
            .with_extension("VK_KHR_surface")
            .with_extension("VK_KHR_win32_surface");
        let instance = Instance::new(&entry, &inst_desc).map_err(init_err)?;
        // SAFETY: `hinstance` and `hwnd` come from a live window handle outliving this backend.
        let surface = unsafe { Surface::from_win32(&instance, hinstance, hwnd) }.map_err(init_err)?;

        let physical = instance.select_best_physical_device().map_err(init_err)?;
        let p_info = physical.info();
        let qf = physical
            .find_queue_family(QueueFlags::GRAPHICS)
            .ok_or_else(|| init_err("no Vulkan graphics queue family found"))?;
        let supported = surface
            .is_queue_family_supported(&physical, qf)
            .map_err(init_err)?;
        if !supported {
            return Err(init_err("graphics queue family does not support Win32 presentation"));
        }

        let device =
            Device::new(&physical, &DeviceDesc::single_queue(qf).with_swapchain()).map_err(init_err)?;
        let queue = device.get_queue(qf, 0).map_err(init_err)?;

        let formats = surface.formats(&physical).map_err(init_err)?;
        let chosen = formats
            .iter()
            .copied()
            .find(|sf| matches!(sf.format, Format::B8G8R8A8Unorm | Format::R8G8B8A8Unorm))
            .or_else(|| formats.first().copied())
            .ok_or_else(|| init_err("no supported Vulkan surface format"))?;

        let caps = surface.capabilities(&physical).map_err(init_err)?;
        let min_images = caps.min_image_count.max(2);
        let sc_desc = SwapchainDesc {
            min_image_count: min_images,
            format: chosen.format,
            color_space: chosen.color_space,
            extent: Extent2D::new(width, height),
            image_usage: ImageUsageFlags::COLOR_ATTACHMENT,
            pre_transform: SurfaceTransformFlags::IDENTITY,
            composite_alpha: CompositeAlphaFlags::OPAQUE,
            present_mode: PresentMode::Fifo,
            clipped: true,
        };
        let swapchain = Swapchain::new(&device, &surface, &sc_desc).map_err(init_err)?;
        let render_pass =
            RenderPass::new(&device, &RenderPassDesc::single_color(AttachmentDesc::color_present(chosen.format)))
                .map_err(init_err)?;

        let mut command_pool = CommandPool::new(
            &device,
            qf,
            CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
        )
        .map_err(init_err)?;
        let (image_views, framebuffers) =
            build_swapchain_targets(&device, &swapchain, &render_pass, chosen.format, width, height)?;
        let cmd_bufs = command_pool
            .allocate_primaries(framebuffers.len() as u32)
            .map_err(init_err)?;
        let fence = Fence::new(&device, true).map_err(init_err)?;
        let img_available = Semaphore::new(&device).map_err(init_err)?;
        let render_done = Semaphore::new(&device).map_err(init_err)?;

        let vb_bytes = (MAX_VERTS * std::mem::size_of::<UiVertex>()) as u64;
        let ib_bytes = (MAX_INDICES * std::mem::size_of::<u32>()) as u64;
        let vertex_buf = Buffer::new(&device, &BufferDesc::staging(vb_bytes)).map_err(init_err)?;
        let index_buf = Buffer::new(&device, &BufferDesc::staging(ib_bytes)).map_err(init_err)?;
        let scene_img = create_offscreen(&device, width, height)?;
        let blur_img = create_offscreen(&device, (width / 2).max(1), (height / 2).max(1))?;

        let info = BackendInfo {
            kind: BackendKind::Vulkan,
            adapter_name: p_info.name.clone(),
            is_software: false,
        };

        Ok(Self {
            info,
            _entry: entry,
            _instance: instance,
            device,
            command_pool,
            fence,
            vertex_buf,
            index_buf,
            _scene_img: scene_img,
            _blur_img: blur_img,
            present: Some(PresentState {
                surface,
                swapchain: Some(swapchain),
                render_pass,
                _image_views: image_views,
                framebuffers,
                cmd_bufs,
                queue,
                img_available,
                render_done,
                format: chosen.format,
            }),
            width,
            height,
        })
    }

    /// Helper to validate and load compiled SPIR-V shader modules via `siftvulkan::SpirvCode`.
    pub fn load_spirv_module(&self, bytes: &[u8]) -> Result<ShaderModule, BackendError> {
        let code = SpirvCode::from_bytes(bytes).map_err(init_err)?;
        ShaderModule::new(&self.device, &code).map_err(init_err)
    }
}

fn create_offscreen(device: &Device, width: u32, height: u32) -> Result<Image, BackendError> {
    let desc = ImageDesc::texture_2d(
        width.max(1),
        height.max(1),
        Format::R8G8B8A8Unorm,
        ImageUsageFlags::COLOR_ATTACHMENT | ImageUsageFlags::SAMPLED,
    );
    Image::new(device, &desc).map_err(init_err)
}

#[cfg(windows)]
fn build_swapchain_targets(
    device: &Device,
    swapchain: &Swapchain,
    render_pass: &RenderPass,
    format: Format,
    width: u32,
    height: u32,
) -> Result<(Vec<ImageView>, Vec<Framebuffer>), BackendError> {
    let mut views = Vec::with_capacity(swapchain.images().len());
    let mut fbs = Vec::with_capacity(swapchain.images().len());
    for img in swapchain.images() {
        let view = img
            .create_view(&ImageViewDesc::color_2d(format))
            .map_err(init_err)?;
        let fb = Framebuffer::new(device, render_pass, &[&view], width, height, 1).map_err(init_err)?;
        views.push(view);
        fbs.push(fb);
    }
    Ok((views, fbs))
}

impl GraphicsBackend for VulkanBackend {
    fn info(&self) -> &BackendInfo {
        &self.info
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), BackendError> {
        if width == 0 || height == 0 || (width == self.width && height == self.height) {
            return Ok(());
        }
        let _ = self.device.wait_idle();
        self._scene_img = create_offscreen(&self.device, width, height)?;
        self._blur_img = create_offscreen(&self.device, (width / 2).max(1), (height / 2).max(1))?;

        #[cfg(windows)]
        if let Some(p) = self.present.as_mut() {
            let sc_desc = SwapchainDesc {
                min_image_count: p.framebuffers.len().max(2) as u32,
                format: p.format,
                color_space: siftvulkan::ColorSpace::SrgbNonlinear,
                extent: Extent2D::new(width, height),
                image_usage: ImageUsageFlags::COLOR_ATTACHMENT,
                pre_transform: SurfaceTransformFlags::IDENTITY,
                composite_alpha: CompositeAlphaFlags::OPAQUE,
                present_mode: PresentMode::Fifo,
                clipped: true,
            };
            p.framebuffers.clear();
            p._image_views.clear();
            // Drop the old swapchain BEFORE creating the new one on the same VkSurfaceKHR,
            // otherwise Vulkan rejects it with VK_ERROR_NATIVE_WINDOW_IN_USE_KHR.
            p.swapchain = None;
            let new_sc = Swapchain::new(&self.device, &p.surface, &sc_desc).map_err(render_err)?;
            let (views, fbs) =
                build_swapchain_targets(&self.device, &new_sc, &p.render_pass, p.format, width, height)?;
            p.swapchain = Some(new_sc);
            p._image_views = views;
            p.framebuffers = fbs;
            p.cmd_bufs = self
                .command_pool
                .allocate_primaries(p.framebuffers.len() as u32)
                .map_err(render_err)?;
        }

        self.width = width;
        self.height = height;
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<(), BackendError> {
        let v_count = ctx.draw.vertices.len().min(MAX_VERTS);
        let i_count = ctx.draw.indices.len().min(MAX_INDICES);
        if v_count > 0 {
            let v_bytes: &[u8] = bytemuck::cast_slice(&ctx.draw.vertices[..v_count]);
            self.vertex_buf.write_bytes(0, v_bytes).map_err(render_err)?;
        }
        if i_count > 0 {
            let i_bytes: &[u8] = bytemuck::cast_slice(&ctx.draw.indices[..i_count]);
            self.index_buf.write_bytes(0, i_bytes).map_err(render_err)?;
        }

        #[cfg(windows)]
        if let Some(p) = self.present.as_mut() {
            let _ = self.fence.wait(u64::MAX);
            let _ = self.fence.reset();
            let Some(swapchain) = p.swapchain.as_ref() else {
                return Ok(());
            };
            let acq = swapchain
                .acquire_next_image(u64::MAX, Some(&p.img_available), None)
                .map_err(render_err)?;
            let idx = acq.image_index as usize;
            if let (Some(cmd), Some(fb)) = (p.cmd_bufs.get_mut(idx), p.framebuffers.get(idx)) {
                cmd.reset().map_err(render_err)?;
                let mut rec = cmd
                    .begin(CommandBufferUsageFlags::ONE_TIME_SUBMIT)
                    .map_err(render_err)?;
                let clear = ClearValue::ColorFloat([
                    ctx.theme.background.r,
                    ctx.theme.background.g,
                    ctx.theme.background.b,
                    1.0,
                ]);
                rec.begin_render_pass(
                    &p.render_pass,
                    fb,
                    Rect2D::from_extent(self.width, self.height),
                    &[clear],
                )
                .map_err(render_err)?;
                rec.end_render_pass().map_err(render_err)?;
                rec.finish().map_err(render_err)?;

                let submit = SubmitInfo {
                    wait_semaphores: &[&p.img_available],
                    wait_stages: &[PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT],
                    command_buffers: &[cmd],
                    signal_semaphores: &[&p.render_done],
                };
                p.queue.submit(&submit, Some(&self.fence)).map_err(render_err)?;
                let _ = swapchain.present(&mut p.queue, acq.image_index, &[&p.render_done]);
            }
        }
        Ok(())
    }
}
