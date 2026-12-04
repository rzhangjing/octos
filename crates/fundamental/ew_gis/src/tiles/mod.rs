//! 瓦片子系统：provider + 工作线程 + LRU 纹理数组堆。
//!
//! 数据流：`TileSystem::request`（主线程，去重 + 失败退避）→ `TileWorker`（后台
//! 线程抓取/解码）→ `TileSystem::upload_ready`（主线程，每帧限量上传）→
//! `TileArray`（GPU 图集层）。渲染只读图集，不参与网络或解码。
//!
//! 三个配合关系决定了系统的稳定性：
//! - 图集层数（128）留出一个空层，使"新上传驱逐离屏瓦片"成立；
//! - `requested` 集合保证同一块瓦片不会重复入队；
//! - `failed` + `RETRY_FAILED_AFTER` 让失败的瓦片退避，而不是每帧重试。

pub mod mvt_worker;
pub mod procedural;
pub mod provider;
pub mod worker;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::gpu::GpuContext;
use crate::gpu::texture::TileArray;
use crate::math::geo::TileId;
use provider::{Provider, ProviderConfig, TileOrigin};
use worker::TileWorker;

/// 每帧最多上传到图集的瓦片数。
///
/// 一次 512×512×4 的上传是 1 MiB，四块即 4 MiB/帧；这个上限把"瓦片洪峰"摊到
/// 多帧，避免缩放时出现一次长卡顿。缺点是新层级需要若干帧才能铺满，这正是
/// "过渡期保留父级瓦片"设计的用武之地。
pub const MAX_UPLOADS_PER_FRAME: usize = 4;

/// 加载失败的瓦片在多久之内不再进入请求队列。
///
/// 没有这个暂停，失败的宿主会被每帧重试，其限流永远不会解除；有了它，格子继续
/// 显示父级瓦片，几秒后安静地自愈。
const RETRY_FAILED_AFTER: Duration = Duration::from_secs(4);

/// 瓦片系统的总控：请求去重、失败退避、上传节流，以及图集本身。
///
/// 它把"要哪些瓦片"（场景每帧询问）与"怎么拿到"（后台线程）解耦：场景只需要调用
/// `request` 与 `lookup`，不关心网络、解码或重试。
///
/// GPU 资源生命周期：`array`（128 层纹理）由本类型持有，创建后永不重建；因此
/// 所有渲染通道借用的纹理视图在整个查看器生命周期内有效。
///
/// 不变量：
/// - `requested` 恰好等于"已入队但结果未取回"的瓦片集合；
/// - `failed` 中的时间戳总是过去时刻，条目在超过 `RETRY_FAILED_AFTER` 后可被
///   清掉并重试；
/// - `array.used_layers() + 1 <= 128`（由 LRU 保证）。
pub struct TileSystem {
    /// GPU 侧的纹理数组（含世界底图与 LRU 瓦片层）。
    pub array: TileArray,
    /// 后台工作线程池。
    worker: TileWorker,
    /// 在飞请求集合（去重用）。
    requested: HashSet<TileId>,
    /// 加载失败的瓦片及其失败时刻。
    failed: HashMap<TileId, Instant>,
    /// 滚轮缩放滑行期间为真：此时 LOD 每帧都在变，发请求只会抓到"到手就过期"的
    /// 层级，因此暂停请求；滑行一结束立即恢复。
    gliding: bool,
    /// 累计成功上传的瓦片数（含重复上传）。
    pub total_uploaded: u64,
    /// 累计发起的请求数。
    pub total_requested: u64,
    /// 最近一次成功上传的来源，用于只在来源切换时打印日志。
    pub last_origin: Option<TileOrigin>,
}

impl TileSystem {
    /// 构建瓦片系统：确定世界底图来源、创建图集、启动工作线程。
    ///
    /// 世界底图的来源优先级：`Single` 影像的启动图（已缩放到 512²）优先，否则用
    /// 程序化生成。provider 必须**先**创建，因为 `Single` 会在构造时解码启动图，
    /// 而那张图正是第 0 层的候选。
    ///
    /// 环境变量 `EW_GIS_DUMP_WORLD` 非空时把底图导出为 PNG，便于人工核对离线
    /// 回退效果；导出失败只告警，不影响渲染。
    ///
    /// 线程数取 `available_parallelism` 并钳制到 2..=6：下限保证解码不会串行，
    /// 上限避免与渲染线程抢核。
    pub fn new(gpu: &GpuContext, config: ProviderConfig) -> Self {
        let start = Instant::now();
        // provider 先创建：`Single` 影像在这里解码启动图，并用它替代程序化底图；
        // 其他来源都返回 `None`。
        let provider = Arc::new(Provider::new(config));
        let single_world = provider.world_image();
        let world_source = if single_world.is_some() {
            "single image"
        } else {
            "procedural"
        };
        let world = single_world
            .unwrap_or_else(|| procedural::generate_world_map(crate::gpu::texture::TILE_SIZE));
        if let Ok(path) = std::env::var("EW_GIS_DUMP_WORLD") {
            if !path.trim().is_empty() {
                if let Err(error) = image::save_buffer(
                    &path,
                    &world,
                    crate::gpu::texture::TILE_SIZE,
                    crate::gpu::texture::TILE_SIZE,
                    image::ColorType::Rgba8,
                ) {
                    log::warn!("could not dump world base map to {path}: {error}");
                } else {
                    log::info!("dumped world base map to {path}");
                }
            }
        }
        let array = TileArray::new(gpu, &world);
        let world_generation_ms = start.elapsed().as_secs_f64() * 1000.0;
        let source_label = provider.config().label();
        let thread_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(4)
            .clamp(2, 6);
        log::info!(
            "tile source {}, {} workers, world layer from {} in {:.1} ms",
            source_label,
            thread_count,
            world_source,
            world_generation_ms
        );
        let mut system = Self {
            array,
            worker: TileWorker::spawn(provider, thread_count),
            requested: HashSet::with_capacity(256),
            failed: HashMap::new(),
            gliding: false,
            total_uploaded: 0,
            total_requested: 0,
            last_origin: None,
        };
        system.pin_coarse_levels();
        system
    }

    /// 预先抓取粗层级（z0..=2 共 21 块）。
    ///
    /// 每块更深的瓦片在下一级加载期间都要回退到这些粗瓦片，所以让它们从第一帧起
    /// 就常驻，可以保证任何一次缩小都显示 OSM 而不是程序化底图。21 块请求在
    /// 60 ms 的节流下约需 1.3 秒完成，不会阻塞启动。
    fn pin_coarse_levels(&mut self) {
        for z in 0..=crate::gpu::texture::PROTECTED_MAX_Z {
            let count = TileId::count(z);
            for y in 0..count {
                for x in 0..count {
                    self.request(TileId::new(z, x, y));
                }
            }
        }
    }

    /// 告知系统滚轮缩放是否正在滑行。
    ///
    /// 滑行期间可见 LOD 几乎每帧都在变，请求当前层级只会取回"到手就已经是错误
    /// 层级"的瓦片。此时场景继续绘制常驻的父级瓦片，滑行一结束请求立即恢复。
    pub fn set_gliding(&mut self, gliding: bool) {
        self.gliding = gliding;
    }

    /// 若瓦片既非常驻、也不在飞、且上次失败已过去足够久，则排队后台生产。
    ///
    /// 四个短路条件按代价从低到高排列：滑行标志 → 常驻检查（O(1) 哈希）→ 在飞
    /// 集合 → 失败退避（可能需要移除过期条目）。只有全部通过才真正入队，因此
    /// 本函数可以在每帧对任意多瓦片调用而不会放大请求量。
    pub fn request(&mut self, id: TileId) {
        if self.gliding || self.array.contains(id) || self.requested.contains(&id) {
            return;
        }
        if let Some(failed_at) = self.failed.get(&id) {
            if failed_at.elapsed() < RETRY_FAILED_AFTER {
                return;
            }
            // 退避期已过：移除记录并允许重试。
            self.failed.remove(&id);
        }
        self.requested.insert(id);
        self.worker.request(id);
        self.total_requested += 1;
    }

    /// 取出至多四块就绪瓦片并上传到图集。每渲染帧调用一次。
    ///
    /// 失败的结果不计入 `MAX_UPLOADS_PER_FRAME`（它们不产生上传），但会记入
    /// `failed` 并立即继续循环——否则一个持续失败的主机会让本帧永远取不满四块，
    /// 让"失败不占配额"变成"失败拖慢加载"。
    ///
    /// 返回本帧实际上传的瓦片数。
    pub fn upload_ready(&mut self, gpu: &GpuContext) -> usize {
        let mut uploaded = 0;
        while uploaded < MAX_UPLOADS_PER_FRAME {
            let Some(ready) = self.worker.try_recv() else {
                break;
            };
            self.requested.remove(&ready.id);
            if ready.failed {
                log::debug!(
                    "tile {:?} unavailable; keeping the parent tile and retrying in {}s",
                    ready.id,
                    RETRY_FAILED_AFTER.as_secs()
                );
                self.failed.insert(ready.id, Instant::now());
                continue;
            }
            self.failed.remove(&ready.id);
            if self.array.upload(gpu, ready.id, &ready.rgba).is_some() {
                self.total_uploaded += 1;
                uploaded += 1;
                let origin = ready.origin;
                // 只在来源变化时打 info，避免一次缩放刷出上百行日志。
                let first = self.last_origin != Some(origin);
                self.last_origin = Some(origin);
                if first {
                    log::info!(
                        "tile {:?} uploaded from {} ({}x{} atlas layer)",
                        ready.id,
                        origin.label(),
                        crate::gpu::texture::TILE_SIZE,
                        crate::gpu::texture::TILE_SIZE
                    );
                } else {
                    log::debug!("tile {:?} uploaded from {}", ready.id, origin.label());
                }
            }
        }
        uploaded
    }

    /// 仍在飞行中的请求数量。
    pub fn pending(&self) -> usize {
        self.requested.len()
    }

    /// 截图前的就绪判据：至少上传过一块瓦片，且没有在飞请求。
    ///
    /// 用 `total_uploaded > 0` 而不是"图集非空"，是因为第 0 层的世界底图不算
    /// "瓦片已就绪"——只画底图的截图会缺少用户看到的细节。
    pub fn ready_for_screenshot(&self) -> bool {
        self.total_uploaded > 0 && self.requested.is_empty()
    }

    /// 已占用的图集层数（含第 0 层的世界底图）。
    pub fn used_layers(&self) -> usize {
        // 加上第 0 层的世界底图：`used_layers` 只统计瓦片层。
        self.array.used_layers() + 1
    }

    /// 常驻瓦片数量（不含世界底图）。
    pub fn resident_tiles(&self) -> usize {
        self.array.resident_count()
    }
}
