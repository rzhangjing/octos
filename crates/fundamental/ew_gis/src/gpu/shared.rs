//! 通过共享的 Direct3D 12 纹理把 `ew_gis` 的一帧呈现给宿主。
//!
//! 使用两块纹理，让渲染与呈现可以重叠：宿主采样其中一块时，场景正在画进另一块。
//! 复用某个槽位前要等宿主确认"上一帧画进该槽位的帧已经画完"，正是这一点保证了
//! 屏幕上的图像不会撕裂。
//!
//! 同步协议（两个共享栅栏）：
//! - 本 crate 在提交完一帧后，向 `publish_fence` 发信号，值为该帧的序号；
//! - 宿主画完这一帧后，向 `ack_fence` 发信号同一个序号；
//! - 本 crate 只在 `ack_fence >= 槽位上最后一帧的序号` 时才复用该槽位。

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

    /// 生产者在放弃本次迭代之前，等待宿主释放槽位的最长时间。
    ///
    /// 宿主停止绘制（窗口最小化、设备丢失）时，绝不能把渲染线程卡死；100 ms 既
    /// 足够覆盖一次正常的呈现延迟，又短到在异常情况下只是丢几帧。
    const ACK_TIMEOUT: Duration = Duration::from_millis(100);

    /// 一帧已发布的帧：宿主渲染器绘制它所需的全部句柄与尺寸。
    ///
    /// 句柄是"共享句柄"（可用 `OpenSharedHandle` 在另一进程打开），而不是本进程的
    /// 普通句柄；因此宿主必须按 `generation` 缓存自己的打开结果，避免每帧重复打开。
    ///
    /// 句柄以 `isize` 形式跨 FFI 边界传递（C ABI 友好，避免依赖 `windows` crate
    /// 的类型）；`generation` 在重建共享目标时递增，宿主据此丢弃旧帧。
    /// 该类型是 `Copy`，可以自由传给宿主的回调。
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SharedFrame {
        /// 共享纹理的 `HANDLE`（NT 句柄），宿主用 `OpenSharedHandle` 打开。
        pub texture: isize,
        /// 宿主要等待的栅栏句柄：栅栏值到达 `fence_value` 时本帧完成。
        pub fence: isize,
        /// 宿主画完本帧后要发信号的栅栏句柄，使生产者知道纹理已可复用。
        pub ack_fence: isize,
        /// 本帧对应的栅栏值（单调递增的帧序号）。
        pub fence_value: u64,
        /// 共享目标的重建代数；与上一次不同时宿主必须重建纹理缓存。
        pub generation: u64,
        /// 纹理宽度（像素）。
        pub width: u32,
        /// 纹理高度（像素）。
        pub height: u32,
    }

    /// 场景要渲染进去的两块纹理之一。
    struct Slot {
        /// 持有纹理本身，保证 `view` 被使用时纹理仍然存活。
        _texture: wgpu::Texture,
        /// 本槽位的渲染附件视图。
        view: wgpu::TextureView,
        /// 共享给宿主的 NT 句柄；`Drop` 时关闭。
        handle: HANDLE,
        /// 最后一次渲染进本槽位的帧号，`0` 表示从未使用。
        last_frame: u64,
    }

    /// 共享纹理、它们的栅栏，以及场景用于深度测试的深度缓冲。
    ///
    /// 由渲染线程在整个查看器生命周期内持有。`Send` 是手工实现的（见下方注释），
    /// 因为内部的 COM 指针与句柄只在渲染线程使用，而 `wgpu` 类型本身已保证
    /// 线程安全的使用方式。
    ///
    /// 不变量：
    /// - `current` 总是最近一次 `begin()` 选中的槽位；
    /// - `frame` 单调递增，且等于最近一次 `signal()` 后写入的栅栏值；
    /// - `acked <= frame`，`skipped` 只增不减。
    pub struct SharedTarget {
        /// 两块交替使用的渲染目标。
        slots: [Slot; 2],
        /// 当前帧被画进的槽位。
        current: usize,
        /// 下一帧将被画进的槽位。
        next: usize,
        /// 与共享纹理同尺寸的深度附件。
        depth: DepthTarget,
        /// 由本 crate 在提交帧之后发信号的栅栏。
        publish_fence: ID3D12Fence,
        /// 由宿主在画完一帧之后发信号的栅栏。
        ack_fence: ID3D12Fence,
        /// `publish_fence` 的共享句柄。
        publish_handle: HANDLE,
        /// `ack_fence` 的共享句柄。
        ack_handle: HANDLE,
        /// 纹理宽度，构造时已钳制到 >= 1。
        width: u32,
        /// 纹理高度，构造时已钳制到 >= 1。
        height: u32,
        /// 重建代数，从 1 开始，每次重建目标时递增（当前实现只创建一次）。
        generation: u64,
        /// 最近一次交给宿主的帧号。
        frame: u64,
        /// 宿主已确认的最高帧号。
        acked: u64,
        /// 因宿主尚未释放槽位而跳过的帧数，用于诊断"宿主卡住"。
        skipped: u64,
    }

    // 句柄与 COM 指针只在渲染线程使用；编译器无法自动推导这一点，因此显式实现。
    //
    // 安全性论证：`SharedTarget` 只被渲染线程创建、使用与丢弃，跨线程移动时没有
    // 任何并发访问；`wgpu::Texture`/`TextureView` 本身是 `Send + Sync`。
    unsafe impl Send for SharedTarget {}

    impl SharedTarget {
        /// 创建共享纹理；本机无法共享时返回 `None`。
        ///
        /// 失败只记一条 info 日志而不是错误：共享纹理是**可选**的呈现通道，
        /// 宿主会退回"离屏渲染 + 回读"的路径，功能不受影响。
        pub fn try_new(gpu: &GpuContext, width: u32, height: u32) -> Option<Self> {
            match Self::create(gpu, width, height) {
                Ok(target) => Some(target),
                Err(reason) => {
                    log::info!("[ew-gis] shared texture unavailable: {reason}");
                    None
                }
            }
        }

        /// 真正创建资源的路径：两块共享纹理、两个共享栅栏、一个深度缓冲。
        ///
        /// 先取 HAL 层的 DX12 设备（拿不到就说明适配器不是 D3D12，直接返回
        /// 原因）；随后依次创建资源。任何一步失败都以 `Err(String)` 返回，已创建
        /// 的对象由 Rust 的 `Drop` 关闭，不会泄漏句柄。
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

            // 两块纹理：没有它们就无法让渲染与宿主的呈现重叠。
            let slot_a = Self::create_slot(raw, &gpu.device, width, height, "a")?;
            let slot_b = Self::create_slot(raw, &gpu.device, width, height, "b")?;

            // 两个栅栏都必须带 `D3D12_FENCE_FLAG_SHARED` 才能跨进程共享句柄。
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
                // 从 0 开始：第一次 `begin()` 会选中槽位 0 并把 `next` 推进到 1。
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

        /// 创建一块可共享的 D3D12 纹理，并包装成 wgpu 纹理 + 视图。
        ///
        /// 关键点：
        /// - `ALLOW_SIMULTANEOUS_ACCESS`：让宿主采样与 wgpu 渲染可以并发（不必
        ///   在两个进程间做资源状态迁移，代价是驱动可能选择较慢的布局）；
        /// - `CreateCommittedResource` 用 `D3D12_HEAP_FLAG_SHARED` 才能被
        ///   `CreateSharedHandle` 打开；
        /// - `texture_from_raw` + `create_texture_from_hal` 把裸资源交给 wgpu
        ///   管理，初始状态声明为 `COLOR_TARGET`（本 crate 只把它当颜色附件用）。
        ///
        /// `label` 只用于错误信息，便于判断是哪一块槽位创建失败。
        fn create_slot(
            raw: &ID3D12Device,
            device: &wgpu::Device,
            width: u32,
            height: u32,
            label: &str,
        ) -> Result<Slot, String> {
            // 资源描述：单 mip、单采样、RGBA8 sRGB，且同时允许"渲染目标"与
            // "并发访问"——后者让宿主采样与本进程渲染可以重叠，不必做跨进程
            // 资源状态迁移（代价是驱动可能选用较慢的布局）。
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Alignment: 0,
                Width: u64::from(width),
                Height: height,
                DepthOrArraySize: 1,
                MipLevels: 1,
                // sRGB 格式：与 wgpu 侧的 `Rgba8UnormSrgb` 对应，保证宿主看到的
                // 颜色与窗口路径一致。
                Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
                    | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
            };
            // `DEFAULT` 堆是显存驻留且对 GPU 最快；共享句柄允许其他进程打开它。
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
                // wgpu 的状态跟踪器把该纹理的初始状态当作颜色目标：本 crate
                // 确实只把它当颜色目标渲染，因此不需要额外的状态声明。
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

        /// 共享纹理的 `(宽, 高)`，供宿主校验自己的窗口尺寸是否匹配。
        pub fn size(&self) -> (u32, u32) {
            (self.width, self.height)
        }

        /// 等待宿主释放本帧将要使用的槽位。
        ///
        /// 返回 `Some((颜色视图, 深度视图))` 时可以开始渲染；返回 `None` 表示槽位
        /// 仍被占用，调用方**必须**跳过本帧——否则会覆盖宿主正在采样的像素，
        /// 窗口就会撕裂。
        ///
        /// 判定逻辑：槽位从未使用过（`last_frame == 0`）或宿主已确认该帧
        /// （`acked >= last_frame`）时立即可用；否则最多等待 [`ACK_TIMEOUT`]。
        /// 确认号是单调的，因此"更晚的帧被确认"同样意味着本槽位已释放。
        pub fn begin(&mut self) -> Option<(&wgpu::TextureView, &wgpu::TextureView)> {
            let slot = self.next;
            let last_frame = self.slots[slot].last_frame;
            // 只有当宿主还没画完上一帧放进该槽位的图像时，才需要等待。
            if last_frame > 0 && self.acked < last_frame && !self.wait_for_ack(last_frame) {
                self.skipped += 1;
                return None;
            }

            self.current = slot;
            // 两槽轮转；`% len` 让槽位数量变化时也保持正确。
            self.next = (slot + 1) % self.slots.len();
            Some((&self.slots[slot].view, &self.depth.view))
        }

        /// 因宿主仍持有槽位而被渲染器跳过的帧数。
        pub fn skipped(&self) -> u64 {
            self.skipped
        }

        /// 宿主是否已经画完目前发布的所有帧。
        ///
        /// 在宿主仍在采样旧纹理时重建本目标（并释放其纹理）正是过去调整窗口
        /// 尺寸时把窗口卡死的原因；渲染循环在换入新目标之前会先查这个条件。
        pub fn is_idle(&self) -> bool {
            unsafe { self.ack_fence.GetCompletedValue() >= self.frame }
        }

        /// 在渲染队列上给发布栅栏发信号——**必须**在本帧的工作已提交之后调用。
        ///
        /// `ID3D12CommandQueue::Signal` 本身也是入队的，因此在 `Queue::submit`
        /// 之后调用它，会在 GPU 执行到该点时把这一帧标记为完成。
        ///
        /// 若渲染队列不是 D3D12（理论上不会发生，因为纹理就是 DX12 的），只告警
        /// 而不发信号：宿主会因等不到栅栏而超时，但不会读到半成品。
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

        /// 场景提交完成之后，交给宿主的那一帧描述。
        ///
        /// 必须在 `signal` 之后调用：此时 `frame` 已经对应本次提交的栅栏值，
        /// 宿主拿着 `fence_value` 等待就能确保纹理内容完整。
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

        /// 等待宿主确认第 `wanted` 帧或更晚的帧。
        ///
        /// 以 1 ms 为间隔轮询栅栏完成值，最多等 [`ACK_TIMEOUT`]：这里刻意不用
        /// 事件对象，因为等待发生在渲染线程上，短轮询的实现更简单且不会泄露
        /// 可等待句柄。一旦确认就把 `acked` 前移（栅栏值单调，可以安全跳进）。
        /// 超时返回 `false`，让调用方跳过本帧。
        fn wait_for_ack(&mut self, wanted: u64) -> bool {
            let deadline = Instant::now() + ACK_TIMEOUT;
            loop {
                if unsafe { self.ack_fence.GetCompletedValue() } >= wanted {
                    self.acked = wanted;
                    return true;
                }
                if Instant::now() >= deadline {
                    // 超时：宿主可能已最小化或设备丢失，本帧放弃而不是继续等。
                    return false;
                }
                // 1 ms 的短睡眠：既让出 CPU，又能在正常宿主上把延迟控制在 1~2 ms。
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    impl Drop for SharedTarget {
        /// 关闭全部共享句柄。
        ///
        /// COM 对象（栅栏）由 `ID3D12Fence` 的 `Drop` 释放引用；裸 `HANDLE`
        /// 必须显式 `CloseHandle`，否则宿主进程退出后句柄会泄漏在内核句柄表里。
        /// 这里忽略关闭失败：析构路径上没有有意义的补救动作。
        fn drop(&mut self) {
            unsafe {
                // 先关纹理句柄再关栅栏句柄：顺序无关紧要，但必须逐个校验有效性，
                // 因为 `CreateSharedHandle` 失败时对象里可能留着无效句柄。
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

/// 只在 Windows 且启用 `host-shared` 时导出共享目标类型。
#[cfg(all(feature = "host-shared", target_os = "windows"))]
pub use windows_impl::{SharedFrame, SharedTarget};
