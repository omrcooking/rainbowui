//! Metal backend stub — not supported yet.

use crate::backend::{BackendError, BackendInfo, BackendKind, GraphicsBackend};
use crate::context::Context;

/// Placeholder backend for macOS/iOS Metal.
pub struct MetalBackend {
    info: BackendInfo,
}

impl MetalBackend {
    pub fn new() -> Result<Self, BackendError> {
        let _ = Self {
            info: BackendInfo {
                kind: BackendKind::MetalUnsupported,
                adapter_name: String::from("Metal (unsupported)"),
                is_software: false,
            },
        };
        Err(BackendError::UnsupportedPlatform(
            "Metal backend is not supported yet (use Windows DX12 / siftx12 or Linux Vulkan / siftvulkan)",
        ))
    }
}

impl GraphicsBackend for MetalBackend {
    fn info(&self) -> &BackendInfo {
        &self.info
    }

    fn resize(&mut self, _width: u32, _height: u32) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedPlatform("Metal backend is not supported yet"))
    }

    fn render(&mut self, _ctx: &mut Context) -> Result<(), BackendError> {
        Err(BackendError::UnsupportedPlatform("Metal backend is not supported yet"))
    }
}
