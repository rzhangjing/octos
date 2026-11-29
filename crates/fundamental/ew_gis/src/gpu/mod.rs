pub mod context;
pub mod frame;
pub mod pipelines;
#[cfg(all(feature = "host-shared", target_os = "windows"))]
pub mod shared;
pub mod texture;

pub use context::GpuContext;

/// The backends a host must use to present through a shared texture.
///
/// `None` means "no preference": the host is not on Windows, or it does not
/// share a texture with this crate.
#[cfg(target_os = "windows")]
pub const HOST_SHARED_BACKENDS: Option<wgpu::Backends> = Some(wgpu::Backends::DX12);

#[cfg(not(target_os = "windows"))]
pub const HOST_SHARED_BACKENDS: Option<wgpu::Backends> = None;
