//! Present an `ew_gis` frame to the host through a shared Direct3D 12 texture.
//!
//! Two textures are used so rendering and presentation can overlap: the host
//! samples one while the scene is drawn into the other. Reusing a slot waits
//! for the host's acknowledgement of the frame that was last drawn into it,
//! which is what keeps the visible image stable.

#[cfg(all(feature = "host-shared", target_os = "windows"))]
mod windows_impl {
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{CloseHandle, GENERIC_ALL, HANDLE};
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_FENCE_FLAG_SHARED, D3D12_HEAP_FLAG_SHARED, D3D12_HEAP_PROPERTIES,
        D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
        D3D12_RESOURCE_STATE_COMMON, D3D12_TEXTURE_LAYOUT_UNKNOWN, ID3D12Device, ID3D12Fence,
        ID3D12Resource,
    };
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_SAMPLE_DESC,
    };
    use windows::core::PCWSTR;

    use crate::gpu::GpuContext;
    use crate::gpu::frame::DepthTarget;

    /// How long the producer waits for the host to release a slot before it
    /// gives up for this iteration. A host that stops drawing (a minimised
    /// window, a lost device) must not wedge the render thread.
    const ACK_TIMEOUT: Duration = Duration::from_millis(100);

    /// One published frame: what the host's renderer needs to draw it.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SharedFrame {
        pub texture: isize,
        /// Fence the host waits on: the frame is complete when it reaches
        /// `fence_value`.
        pub fence: isize,
        /// Fence the host signals once it has drawn the frame, so the producer
        /// knows the texture is free again.
        pub ack_fence: isize,
        pub fence_value: u64,
        pub generation: u64,
        pub width: u32,
        pub height: u32,
    }

    /// One of the two textures the scene is rendered into.
    struct Slot {
        /// Keeps the texture alive for as long as its view is used.
        _texture: wgpu::Texture,
        view: wgpu::TextureView,
        handle: HANDLE,
        /// Frame number last rendered into this slot, or `0` if never used.
        last_frame: u64,
    }

    /// The shared textures, their fences, and the depth buffer the scene renders
    /// against. Held by the render thread for the life of the viewer.
    pub struct SharedTarget {
        slots: [Slot; 2],
        /// Slot the current frame is drawn into.
        current: usize,
        /// Slot the next frame will be drawn into.
        next: usize,
        depth: DepthTarget,
        /// Signalled by this crate when a frame has been submitted.
        publish_fence: ID3D12Fence,
        /// Signalled by the host once it has drawn a frame.
        ack_fence: ID3D12Fence,
        publish_handle: HANDLE,
        ack_handle: HANDLE,
        width: u32,
        height: u32,
        generation: u64,
        /// Number of the last frame handed to the host.
        frame: u64,
        /// Highest frame number the host has acknowledged.
        acked: u64,
        /// Frames skipped because the host had not released the slot.
        skipped: u64,
    }

    // The handles and COM pointers are only used on the render thread.
    unsafe impl Send for SharedTarget {}

    impl SharedTarget {
        /// Create the shared textures, or `None` when this machine cannot share.
        pub fn try_new(gpu: &GpuContext, width: u32, height: u32) -> Option<Self> {
            match Self::create(gpu, width, height) {
                Ok(target) => Some(target),
                Err(reason) => {
                    log::info!("[ew-gis] shared texture unavailable: {reason}");
                    None
                }
            }
        }

        fn create(gpu: &GpuContext, width: u32, height: u32) -> Result<Self, String> {
            let width = width.max(1);
            let height = height.max(1);
            let info = gpu.adapter.get_info();
            let Some(hal_device) = (unsafe { gpu.device.as_hal::<wgpu::hal::dx12::Api>() }) else {
                return Err(format!(
                    "adapter {:?} ({:?}) is not Direct3D 12",
                    info.backend, info.device
                ));
            };
            let raw = hal_device.raw_device();

            let slot_a = Self::create_slot(raw, &gpu.device, width, height, "a")?;
            let slot_b = Self::create_slot(raw, &gpu.device, width, height, "b")?;

            let publish_fence: ID3D12Fence = unsafe { raw.CreateFence(0, D3D12_FENCE_FLAG_SHARED) }
                .map_err(|error| format!("CreateFence(publish): {error}"))?;
            let publish_handle: HANDLE = unsafe {
                raw.CreateSharedHandle(&publish_fence, None, GENERIC_ALL.0, PCWSTR::null())
                    .map_err(|error| format!("CreateSharedHandle(publish): {error}"))?
            };
            let ack_fence: ID3D12Fence = unsafe { raw.CreateFence(0, D3D12_FENCE_FLAG_SHARED) }
                .map_err(|error| format!("CreateFence(ack): {error}"))?;
            let ack_handle: HANDLE = unsafe {
                raw.CreateSharedHandle(&ack_fence, None, GENERIC_ALL.0, PCWSTR::null())
                    .map_err(|error| format!("CreateSharedHandle(ack): {error}"))?
            };

            let depth = DepthTarget::new(&gpu.device, width, height);

            Ok(Self {
                slots: [slot_a, slot_b],
                current: 0,
                next: 0,
                depth,
                publish_fence,
                ack_fence,
                publish_handle,
                ack_handle,
                width,
                height,
                generation: 1,
                frame: 0,
                acked: 0,
                skipped: 0,
            })
        }

        fn create_slot(
            raw: &ID3D12Device,
            device: &wgpu::Device,
            width: u32,
            height: u32,
            label: &str,
        ) -> Result<Slot, String> {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Alignment: 0,
                Width: u64::from(width),
                Height: height,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
                    | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
            };
            let heap = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            };

            let mut resource: Option<ID3D12Resource> = None;
            unsafe {
                raw.CreateCommittedResource(
                    &heap,
                    D3D12_HEAP_FLAG_SHARED,
                    &desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut resource,
                )
                .map_err(|error| format!("CreateCommittedResource({label}): {error}"))?;
            }
            let resource = resource
                .ok_or_else(|| format!("CreateCommittedResource({label}) returned no resource"))?;

            let handle: HANDLE = unsafe {
                raw.CreateSharedHandle(&resource, None, GENERIC_ALL.0, PCWSTR::null())
                    .map_err(|error| format!("CreateSharedHandle(texture {label}): {error}"))?
            };

            let hal_texture = unsafe {
                wgpu::hal::dx12::Device::texture_from_raw(
                    resource,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    wgpu::TextureDimension::D2,
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    1,
                    1,
                )
            };
            let texture_desc = wgpu::TextureDescriptor {
                label: Some("ew_gis shared texture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            };
            let texture = unsafe {
                // wgpu's state tracker starts the texture as a colour target:
                // the only thing this crate renders it as.
                device.create_texture_from_hal::<wgpu::hal::dx12::Api>(
                    hal_texture,
                    &texture_desc,
                    wgpu::TextureUses::COLOR_TARGET,
                    false,
                )
            };
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

            Ok(Slot {
                _texture: texture,
                view,
                handle,
                last_frame: 0,
            })
        }

        pub fn size(&self) -> (u32, u32) {
            (self.width, self.height)
        }

        /// Wait until the host has released the slot this frame will use.
        ///
        /// Returns `None` when the slot is still held: the caller must **not**
        /// render in that case, or it would overwrite pixels the host is still
        /// sampling and the window would tear.
        pub fn begin(&mut self) -> Option<(&wgpu::TextureView, &wgpu::TextureView)> {
            let slot = self.next;
            let last_frame = self.slots[slot].last_frame;
            // A slot is reusable once the host has drawn the frame that was put
            // in it. Acknowledgements are monotonic, so a later frame's ack also
            // releases this slot.
            if last_frame > 0 && self.acked < last_frame && !self.wait_for_ack(last_frame) {
                self.skipped += 1;
                return None;
            }

            self.current = slot;
            self.next = (slot + 1) % self.slots.len();
            Some((&self.slots[slot].view, &self.depth.view))
        }

        /// Frames the renderer skipped because the host still held the slot.
        pub fn skipped(&self) -> u64 {
            self.skipped
        }

        /// True when the host has drawn every frame published so far.
        ///
        /// Recreating this target (and dropping its textures) while the host
        /// still samples an older one is what wedged the window on resize; the
        /// render loop calls this before it swaps in a new target.
        pub fn is_idle(&self) -> bool {
            unsafe { self.ack_fence.GetCompletedValue() >= self.frame }
        }

        /// Signal the fence on the render queue, **after** the frame's work has
        /// been submitted.
        ///
        /// `ID3D12CommandQueue::Signal` is itself queued, so calling it after
        /// `Queue::submit` marks the frame complete once the GPU reaches it.
        pub fn signal(&mut self, gpu: &GpuContext) {
            self.frame += 1;
            self.slots[self.current].last_frame = self.frame;

            let Some(queue) = (unsafe { gpu.queue.as_hal::<wgpu::hal::dx12::Api>() }) else {
                log::warn!("[ew-gis] the render queue is not Direct3D 12");
                return;
            };
            if let Err(error) = unsafe { queue.as_raw().Signal(&self.publish_fence, self.frame) } {
                log::warn!("[ew-gis] could not signal the shared frame fence: {error}");
            }
        }

        /// The frame to hand to the host, after the scene has been submitted.
        pub fn publish(&self) -> SharedFrame {
            SharedFrame {
                texture: self.slots[self.current].handle.0 as isize,
                fence: self.publish_handle.0 as isize,
                ack_fence: self.ack_handle.0 as isize,
                fence_value: self.frame,
                generation: self.generation,
                width: self.width,
                height: self.height,
            }
        }

        /// Wait for the host's acknowledgement of `wanted` or a later frame.
        fn wait_for_ack(&mut self, wanted: u64) -> bool {
            let deadline = Instant::now() + ACK_TIMEOUT;
            loop {
                if unsafe { self.ack_fence.GetCompletedValue() } >= wanted {
                    self.acked = wanted;
                    return true;
                }
                if Instant::now() >= deadline {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    impl Drop for SharedTarget {
        fn drop(&mut self) {
            unsafe {
                for slot in &self.slots {
                    if !slot.handle.is_invalid() {
                        let _ = CloseHandle(slot.handle);
                    }
                }
                if !self.publish_handle.is_invalid() {
                    let _ = CloseHandle(self.publish_handle);
                }
                if !self.ack_handle.is_invalid() {
                    let _ = CloseHandle(self.ack_handle);
                }
            }
        }
    }
}

#[cfg(all(feature = "host-shared", target_os = "windows"))]
pub use windows_impl::{SharedFrame, SharedTarget};
