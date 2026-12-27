//! Platform graphics backend trait and automatic OS selection.
//!
//! - Windows: `siftx12` (DirectX 12)
//! - Linux: `siftvulkan` (Vulkan 1.0–1.3)
//! - macOS: Metal stub (not supported yet)

use crate::context::Context;

#[cfg(target_os = "windows")]
pub mod dx12;
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub mod vulkan;
pub mod metal;

/// Explicit graphics backend selection passed via `AppConfig::backend`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreferredBackend {
    /// Automatically picks DX12 on Windows, Vulkan on Linux, Metal stub on macOS.
    #[default]
    Auto,
    /// Force DirectX 12 (`siftx12`, Windows only).
    DirectX12,
    /// Force Vulkan (`siftvulkan`, Windows & Linux).
    Vulkan,
}

/// Active graphics backend identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    DirectX12,
    Vulkan,
    MetalUnsupported,
}

impl BackendKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::DirectX12 => "DirectX 12 (siftx12)",
            Self::Vulkan => "Vulkan (siftvulkan)",
            Self::MetalUnsupported => "Metal (Not Supported Yet)",
        }
    }
}

/// Errors produced by platform graphics backends.
#[derive(Debug)]
pub enum BackendError {
    UnsupportedPlatform(&'static str),
    Init(String),
    Render(String),
}

impl std::fmt::Display for BackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedPlatform(msg) => write!(f, "unsupported platform: {msg}"),
            Self::Init(msg) => write!(f, "backend init error: {msg}"),
            Self::Render(msg) => write!(f, "backend render error: {msg}"),
        }
    }
}

impl std::error::Error for BackendError {}

/// Runtime metadata describing the initialized GPU adapter and backend.
#[derive(Debug, Clone)]
pub struct BackendInfo {
    pub kind: BackendKind,
    pub adapter_name: String,
    pub is_software: bool,
}

/// Common rendering interface implemented by `siftx12` (Windows) and `siftvulkan` (Linux).
pub trait GraphicsBackend {
    fn info(&self) -> &BackendInfo;
    fn resize(&mut self, width: u32, height: u32) -> Result<(), BackendError>;
    fn render(&mut self, ctx: &mut Context) -> Result<(), BackendError>;
}

/// Returns the default graphics backend for the current target OS.
pub const fn default_backend_kind() -> BackendKind {
    #[cfg(target_os = "windows")]
    {
        BackendKind::DirectX12
    }
    #[cfg(target_os = "linux")]
    {
        BackendKind::Vulkan
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        BackendKind::MetalUnsupported
    }
}
