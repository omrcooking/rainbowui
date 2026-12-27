//! C-ABI foreign function interface exported in `rainbowui.dll` / `librainbowui.so`.

use std::ffi::c_char;

use crate::context::Context;

/// Opaque handle representing a heap-allocated [`Context`] across the C ABI boundary.
pub struct RainbowContext(Context);

/// Returns a static NUL-terminated UTF-8 version string.
#[unsafe(no_mangle)]
pub extern "C" fn rainbowui_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// Returns a static NUL-terminated UTF-8 description of the compiled platform backend(s).
#[unsafe(no_mangle)]
pub extern "C" fn rainbowui_backend_name() -> *const c_char {
    concat!(env!("RAINBOWUI_BUILD_BACKEND"), "\0").as_ptr().cast()
}

/// Allocates a new `rainbowui` immediate-mode context. Must be freed with [`rainbowui_context_free`].
#[unsafe(no_mangle)]
pub extern "C" fn rainbowui_context_new() -> *mut RainbowContext {
    Box::into_raw(Box::new(RainbowContext(Context::new())))
}

/// Frees a [`RainbowContext`] previously returned by [`rainbowui_context_new`].
///
/// # Safety
/// `ctx` must be null or a valid pointer obtained from [`rainbowui_context_new`] and not yet freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rainbowui_context_free(ctx: *mut RainbowContext) {
    if !ctx.is_null() {
        // SAFETY: Caller guarantees `ctx` came from `Box::into_raw` and is freed exactly once.
        unsafe {
            drop(Box::from_raw(ctx));
        }
    }
}

/// Starts a new immediate-mode frame.
///
/// # Safety
/// `ctx` must be null or a valid uniquely-accessible [`RainbowContext`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rainbowui_context_begin_frame(
    ctx: *mut RainbowContext,
    width: f32,
    height: f32,
    dt: f32,
) {
    if let Some(c) = unsafe { ctx.as_mut() } {
        c.0.begin_frame(width, height, dt);
    }
}

/// Ends the current immediate-mode frame.
///
/// # Safety
/// `ctx` must be null or a valid uniquely-accessible [`RainbowContext`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rainbowui_context_end_frame(ctx: *mut RainbowContext) {
    if let Some(c) = unsafe { ctx.as_mut() } {
        c.0.end_frame();
    }
}

/// Enables or disables real Liquid Glass morphism on the context theme.
///
/// # Safety
/// `ctx` must be null or a valid uniquely-accessible [`RainbowContext`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rainbowui_context_set_glass_enabled(ctx: *mut RainbowContext, enabled: bool) {
    if let Some(c) = unsafe { ctx.as_mut() } {
        c.0.theme.glass_enabled = enabled;
    }
}

/// Returns whether Liquid Glass morphism is currently enabled.
///
/// # Safety
/// `ctx` must be null or a valid [`RainbowContext`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rainbowui_context_glass_enabled(ctx: *const RainbowContext) -> bool {
    unsafe { ctx.as_ref() }.is_some_and(|c| c.0.theme.glass_enabled)
}

/// Returns the number of vertices generated in the current/last frame.
///
/// # Safety
/// `ctx` must be null or a valid [`RainbowContext`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rainbowui_context_vertex_count(ctx: *const RainbowContext) -> u32 {
    unsafe { ctx.as_ref() }.map_or(0, |c| c.0.draw.vertices.len() as u32)
}

/// Returns the smoothed FPS estimate tracked by the context.
///
/// # Safety
/// `ctx` must be null or a valid [`RainbowContext`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rainbowui_context_fps(ctx: *const RainbowContext) -> f32 {
    unsafe { ctx.as_ref() }.map_or(0.0, |c| c.0.fps_smoothed)
}
