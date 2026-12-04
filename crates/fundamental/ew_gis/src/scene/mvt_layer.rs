//! MVT 矢量图层：可见瓦片选择、获取策略，以及交给 plot 文档的合并图形。
//!
//! 本图层不持有任何 GPU 状态。它沿用影像图集
//! （[`crate::tiles::TileSystem`]）的“请求/淘汰”形态，但作用于当前场景给出的
//! 瓦片 *id*：
//!
//! ```text
//! 目标可见 id -> 请求缺失的瓦片 -> 取出已解码的瓦片
//!            -> 淘汰离开视野的瓦片（LRU，受 max_tiles 上限约束）
//!            -> 把目标瓦片合并成一份 DemoShapes
//! ```
//!
//! 合并出的 [`DemoShapes`] 正是 [`crate::scene::plot::PlotDocument`] 消费的
//! 类型，因此整个矢量图层不增加任何绘制调用：它与导入数据、演示图形共用
//! plot 的填充/线/点批次。只有在可见瓦片到达或被淘汰时才重建合并结果（版本
//! 号让宿主可以跳过文档重建），合并后的图形总数由 [`MAX_MERGED_SHAPES`]
//! 封顶。
//!
//! ## 策略
//!
//! * `desired` 会先截断到 `max_tiles`；多余的直接丢弃，因此深度缩放也绝不会
//!   排入无上限的瓦片请求。
//! * 失败的瓦片会被记住：不会每帧重复请求。错误计数通过 [`MvtStats`] 暴露，
//!   并且每块瓦片只记一次日志。
//! * 离开视野的瓦片在未超上限时仍然驻留（为小幅平移保留的短缓存）；一旦
//!   超过上限，就按最近最少使用（LRU）顺序淘汰。
//!
//! ## 线程模型
//!
//! 实际下载与解码在 [`MvtWorker`] 的后台线程里完成，本图层只在 `update` 时
//! 非阻塞地取走已完成的结果，因此主渲染循环不会被网络 I/O 阻塞。
//!
//! ## 统计口径
//!
//! [`MvtStats::features`] / `layers` / `skipped` / `holes` 只统计*可见*驻留
//! 瓦片，反映“当前屏幕上这部分矢量数据”的规模；`requests` / `errors` /
//! `evictions` / `rebuilds` 则是会话累计，用于诊断网络与缓存行为。
//!
//! ## 失败处理
//!
//! 任何一块瓦片失败都只影响它自己：错误写入 `failed` 表、计数加一、写一条
//! warn 日志，然后该瓦片在本会话内不再重试。这样一个坏瓦片不会造成每帧
//! 重试的风暴，也不会阻塞其它瓦片。
//!
//! ## 缓存与内存
//!
//! 驻留瓦片的上限由 `max_tiles` 决定，默认 [`DEFAULT_MAX_TILES`]。每块瓦片
//! 保存的是已解码的 `DemoShapes`（而非原始 protobuf），因此内存占用与图形
//! 数量成正比；合并结果又是另一份拷贝。为了不双重计费，合并结果受
//! [`MAX_MERGED_SHAPES`] 约束，而 `tiles` 只受条数约束——极端情况下缓存里
//! 的瓦片可能远多于合并结果，这是有意的权衡：缓存命中优先，显示数量封顶。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use crate::data::MAX_FEATURES;
use crate::data::mvt::{MvtOrigin, MvtShapeMeta, MvtSource, MvtTile};
use crate::math::geo::TileId;
use crate::scene::plot::DemoShapes;
use crate::tiles::mvt_worker::MvtWorker;

/// 默认的驻留/可见瓦片上限（对应命令行 `--mvt-max-tiles`）。
///
/// 64 块在 1080p 屏幕上足够覆盖两层缩放缓冲，同时把内存与合并代价控制在
/// 可接受范围。
pub const DEFAULT_MAX_TILES: usize = 64;

/// 合并后 MVT 叠加层的图形总数上限。
///
/// 与导入器的上限共用同一个值，从而让合并后的 plot 文档仍然保持在验收运行
/// 所固定的 5 万图形规模内。
pub const MAX_MERGED_SHAPES: usize = MAX_FEATURES;

/// 供 HUD 与退出摘要使用的计数器。
///
/// 所有字段都是“当前值”而非累计值，唯独自增类字段（`requests`、`errors`、
/// `evictions`、`rebuilds`）是会话累计。
#[derive(Clone, Copy, Debug, Default)]
pub struct MvtStats {
    /// 场景要求加载的可见瓦片数（已按 `max_tiles` 截断）。
    pub desired_tiles: usize,
    /// 当前驻留的解码瓦片数（可见 + 短平移缓存）。
    pub resident_tiles: usize,
    /// 仍在请求中的瓦片数。
    pub pending_tiles: usize,
    /// 获取/解码失败且本会话不再重试的瓦片数。
    pub failed_tiles: usize,
    /// 可见驻留瓦片内的要素总数与图层总数。
    pub features: usize,
    /// 可见驻留瓦片内的图层总数。
    pub layers: usize,
    /// 解码器跳过的要素数与被丢弃的洞数。
    pub skipped: usize,
    /// 解码器丢弃的内部环数量。
    pub holes: usize,
    /// 合并叠加层中的图形数。
    pub merged_shapes: usize,
    /// 从本地目录解码的瓦片数。
    pub local_tiles: usize,
    /// 通过 HTTP 解码的瓦片数。
    pub online_tiles: usize,
    /// 累计发起的请求数。
    pub requests: u64,
    /// 累计错误数。
    pub errors: u64,
    /// 累计淘汰数。
    pub evictions: u64,
    /// 合并结果重建次数。
    pub rebuilds: u64,
    /// 最近一次合并的 CPU 耗时（毫秒）。
    pub merge_ms: f64,
    /// 最近一次 [`MvtLayer::update`] 调用的 CPU 耗时（毫秒）。
    pub last_update_ms: f64,
}

/// 在要素合并之前施加的一个属性谓词。
///
/// 过滤基于[`MvtShapeMeta`] 的属性表；键不存在时三种谓词的语义分别是：
/// `Eq` 不匹配、`NotEq` 匹配、`Contains` 不匹配。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MvtFilter {
    /// 属性 `key` 恰好等于 `value`。
    Eq {
        /// 属性名。
        key: String,
        /// 期望值。
        value: String,
    },
    /// 属性 `key` 不等于 `value`（键缺失也算不等于）。
    NotEq {
        /// 属性名。
        key: String,
        /// 参照值。
        value: String,
    },
    /// 属性 `key` 的值包含子串 `value`。
    Contains {
        /// 属性名。
        key: String,
        /// 需要包含的子串。
        value: String,
    },
}

impl MvtFilter {
    /// 判断一个要素的元数据是否满足本谓词。
    ///
    /// 只读访问 `meta.properties`，因此可以在合并循环中反复调用。
    pub fn matches(&self, meta: &MvtShapeMeta) -> bool {
        match self {
            Self::Eq { key, value } => meta.properties.get(key) == Some(value),
            Self::NotEq { key, value } => meta.properties.get(key) != Some(value),
            Self::Contains { key, value } => meta
                .properties
                .get(key)
                .is_some_and(|candidate| candidate.contains(value)),
        }
    }
}

/// 应用到某个源 MVT 图层上的样式。
///
/// 所有 `Option` 字段为 `None` 时表示“沿用解码器给出的默认值”，因此样式只
/// 需要覆盖它关心的项。
#[derive(Clone, Debug, PartialEq)]
pub struct MvtLayerStyle {
    /// 该图层的要素是否参与合并（`false` 等价于隐藏整个图层）。
    pub visible: bool,
    /// 覆盖颜色（点、线、面统一使用；面的填充透明度单独控制）。
    pub color: Option<[f32; 4]>,
    /// 覆盖点标记直径（像素）。
    pub point_size_px: Option<f32>,
    /// 覆盖线宽（像素）。
    pub line_width_px: Option<f32>,
    /// 覆盖多边形填充透明度（保持颜色的 RGB 不变）。
    pub polygon_fill_alpha: Option<f32>,
    /// 必须全部满足才保留该要素的谓词列表（AND 语义）。
    pub filters: Vec<MvtFilter>,
}

impl Default for MvtLayerStyle {
    /// 默认样式：可见、不覆盖任何外观、无过滤。
    fn default() -> Self {
        Self {
            visible: true,
            color: None,
            point_size_px: None,
            line_width_px: None,
            polygon_fill_alpha: None,
            filters: Vec::new(),
        }
    }
}

impl MvtLayerStyle {
    /// 该样式是否保留这个要素。
    ///
    /// 图层不可见时恒为 `false`；否则要求所有过滤器都通过（空过滤器列表
    /// 表示全部通过）。
    pub fn matches(&self, meta: &MvtShapeMeta) -> bool {
        self.visible && self.filters.iter().all(|filter| filter.matches(meta))
    }
}

/// 一个 MVT 叠加层按源图层组织的样式/过滤集合。
///
/// 查找顺序是“精确图层名 -> 默认样式”；两者都没有时返回 `None`，此时要素
/// 保持解码器赋予的原始外观。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MvtStyle {
    /// 按源图层名索引的样式表。
    pub layers: HashMap<String, MvtLayerStyle>,
    /// 未单独配置的图层使用的兜底样式。
    pub default: Option<MvtLayerStyle>,
}

impl MvtStyle {
    /// 创建一个空样式集（无任何图层配置、无默认样式）。
    ///
    /// 空样式集下所有要素都按解码器原始外观合并，因此它是“不过滤、不改色”
    /// 的安全默认值。
    pub fn new() -> Self {
        Self::default()
    }

    /// 为指定源图层设置样式（同名覆盖）。
    pub fn set_layer(&mut self, layer: impl Into<String>, style: MvtLayerStyle) {
        self.layers.insert(layer.into(), style);
    }

    /// 移除指定图层的样式配置，返回被移除的值。
    pub fn remove_layer(&mut self, layer: &str) -> Option<MvtLayerStyle> {
        self.layers.remove(layer)
    }

    /// 查找某个要素应使用的样式：先按图层名，再回退到默认样式。
    pub fn style_for(&self, meta: &MvtShapeMeta) -> Option<&MvtLayerStyle> {
        self.layers.get(&meta.layer).or(self.default.as_ref())
    }
}

/// MVT 矢量叠加层：瓦片缓存、请求调度、样式应用与合并结果。
///
/// 生命周期：构造时启动 [`MvtWorker`]；每次 [`Self::update`] 推进一次状态机
/// （请求缺失 -> 收取完成 -> 淘汰 -> 必要时重建合并）；`Drop` 时工作线程随
/// `MvtWorker` 一起结束。
pub struct MvtLayer {
    /// 按 id 存放已解码瓦片；每个 [`MvtTile`] 自带图形与计数。
    tiles: HashMap<TileId, MvtTile>,
    /// 瓦片来源（本地目录 + HTTP），与工作线程共享。
    source: Arc<MvtSource>,
    /// 后台下载/解码线程池。
    worker: MvtWorker,
    /// 驻留瓦片数上限。
    max_tiles: usize,
    /// 当前样式/过滤配置。
    style: MvtStyle,
    /// 最近一次 update 的可见瓦片 id，保持场景顺序（即合并顺序）。
    desired: Vec<TileId>,
    /// 失败瓦片及其错误文本，避免每帧重试。
    failed: HashMap<TileId, String>,
    /// 每个驻留瓦片最近一次被使用的 tick，用于 LRU 淘汰。
    last_used: HashMap<TileId, u64>,
    /// 单调递增的帧/更新序号。
    tick: u64,
    /// 当前合并结果。
    merged: DemoShapes,
    /// 合并结果是否需要重建（脏标记）。
    merged_dirty: bool,
    /// 合并结果版本号，每次重建自增。
    version: u64,
    /// 累计请求数。
    requests_total: u64,
    /// 累计错误数。
    errors_total: u64,
    /// 累计淘汰数。
    evictions_total: u64,
    /// 累计重建次数。
    rebuilds_total: u64,
    /// 从本地目录解码的瓦片数。
    local_tiles: usize,
    /// 通过 HTTP 解码的瓦片数。
    online_tiles: usize,
    /// 最近一次合并耗时（毫秒）。
    merge_ms: f64,
    /// 对外暴露的统计快照。
    pub stats: MvtStats,
}

impl MvtLayer {
    /// 用默认样式创建图层。
    pub fn new(source: MvtSource, max_tiles: usize) -> Self {
        Self::new_with_style(source, max_tiles, MvtStyle::default())
    }

    /// 用指定样式创建图层，并启动后台工作线程。
    ///
    /// 线程数取“可用并行度”，但夹在 `[1, 4]`：下载解码是短任务，过多线程
    /// 只会增加竞争；`max_tiles` 至少为 1，保证缓存不会退化为“永不驻留”。
    pub fn new_with_style(source: MvtSource, max_tiles: usize, style: MvtStyle) -> Self {
        let source = Arc::new(source);
        // 线程数上限 4：网络与 protobuf 解码都不吃满多核。
        let thread_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(2)
            .clamp(1, 4);
        let worker = MvtWorker::spawn(Arc::clone(&source), thread_count);
        Self {
            // 预分配容量按上限估计，但夹在 256 以内避免异常配置撑爆内存。
            tiles: HashMap::with_capacity(max_tiles.clamp(1, 256)),
            source,
            worker,
            max_tiles: max_tiles.max(1),
            style,
            desired: Vec::with_capacity(max_tiles.clamp(1, 256)),
            failed: HashMap::new(),
            last_used: HashMap::new(),
            tick: 0,
            merged: DemoShapes::empty(),
            merged_dirty: false,
            version: 0,
            requests_total: 0,
            errors_total: 0,
            evictions_total: 0,
            rebuilds_total: 0,
            local_tiles: 0,
            online_tiles: 0,
            merge_ms: 0.0,
            stats: MvtStats::default(),
        }
    }

    /// 当前生效的驻留瓦片上限。
    ///
    /// 上限在构造时确定，运行期不变；宿主若需调整应重建图层。
    pub fn max_tiles(&self) -> usize {
        self.max_tiles
    }

    /// 当前样式配置的只读引用。
    pub fn style(&self) -> &MvtStyle {
        &self.style
    }

    /// 替换样式/过滤配置；叠加层会在下一次 update 时重建。
    ///
    /// 只有当新样式与旧样式不同才置脏，避免无意义的合并。
    pub fn set_style(&mut self, style: MvtStyle) {
        if self.style != style {
            self.style = style;
            self.merged_dirty = true;
        }
    }

    /// 来源的一行式描述（本地目录 / URL 模板 / 超时）。
    pub fn source_label(&self) -> String {
        self.source.label()
    }

    /// 可见瓦片合并后的图形，可直接交给 `PlotDocument::new`。
    ///
    /// 返回的是内部数据的引用，因此调用方只能在需要时读取；合并结果只有在
    /// [`Self::update`] 返回 `true` 后才可能变化。
    pub fn merged(&self) -> &DemoShapes {
        &self.merged
    }

    /// 合并结果变化时自增的版本号。
    ///
    /// 宿主用它判断是否需要重建文档，从而避免每帧重建。
    pub fn version(&self) -> u64 {
        self.version
    }

    /// 最近一次 update 的可见瓦片 id（仅供测试观察内部状态）。
    #[cfg(test)]
    pub fn desired(&self) -> &[TileId] {
        &self.desired
    }

    /// 所有可见瓦片要么已驻留、要么已知失败时返回 `true`。
    ///
    /// 截图门禁会等待此条件，避免在加载中途取图。注意“在飞请求为 0”并不
    /// 足以判定完成，因此还要检查每个可见瓦片的状态。
    ///
    /// 失败也算“完成”：否则一个坏瓦片会让门禁永远等下去。
    pub fn settled(&self) -> bool {
        self.worker.in_flight() == 0
            && self
                .desired
                .iter()
                .all(|id| self.tiles.contains_key(id) || self.failed.contains_key(id))
    }

    /// 直接插入一块已解码瓦片，绕过工作线程。
    ///
    /// 测试辅助：种子缓存或未来的磁盘缓存会用它预热图层；插入本身不触发
    /// 合并，只把下一次 update 标记为需要重建。
    #[cfg(test)]
    pub fn insert_tile(&mut self, tile: MvtTile) {
        self.last_used.insert(tile.id, self.tick);
        self.tiles.insert(tile.id, tile);
        self.merged_dirty = true;
    }

    /// 更新可见集合：排队缺失瓦片、收取已完成结果、淘汰离开视野的瓦片，
    /// 并在可见内容变化时重建合并图形。
    ///
    /// 返回 `true` 表示合并结果发生了变化（宿主应重建文档）。
    ///
    /// # 参数
    ///
    /// - `desired`：当前场景希望显示的瓦片 id，按绘制重要度/场景顺序排列；
    ///   超出 `max_tiles` 的部分被丢弃。
    ///
    /// # 不变量
    ///
    /// 返回后 `resident_tiles <= max_tiles`，且 `merged` 只包含 `desired` 中
    /// 已驻留瓦片的图形。
    pub fn update(&mut self, desired: &[TileId]) -> bool {
        let started = Instant::now();
        self.tick += 1;
        let limit = self.max_tiles;

        // 第一步：记录本次可见集合（截断到上限）。
        // 顺序被保留：合并时按这个顺序追加，因此后面的瓦片会覆盖前面的，
        // 与场景给出的绘制顺序一致。
        self.desired.clear();
        self.desired.extend(desired.iter().copied().take(limit));

        // 第二步：为“既不在缓存、也不在失败表、也不在飞”的瓦片发起请求。
        for id in &self.desired {
            let id = *id;
            if self.tiles.contains_key(&id) || self.failed.contains_key(&id) {
                continue;
            }
            if self.worker.is_in_flight(id) {
                continue;
            }
            if self.worker.request(id) {
                self.requests_total += 1;
                // 只在首个请求时打 info，避免刷屏。
                if self.requests_total == 1 {
                    log::info!(
                        "MVT layer: requesting {}/{}/{} (source: {})",
                        id.z,
                        id.x,
                        id.y,
                        self.source.label()
                    );
                }
            }
        }

        // 第三步：非阻塞地取走所有已完成的结果（成功或失败）。
        while let Some(ready) = self.worker.try_recv() {
            match ready.tile {
                Ok(tile) => {
                    // 记录来源计数并生成日志用的标签。
                    let origin = ready
                        .origin
                        .map(|origin| {
                            match origin {
                                MvtOrigin::Local => self.local_tiles += 1,
                                MvtOrigin::Online => self.online_tiles += 1,
                            }
                            origin.label()
                        })
                        .unwrap_or("unknown");
                    log::debug!(
                        "MVT tile {}/{}/{} decoded from {origin}: {} layers, {} features, {} shapes, {} skipped, {} holes",
                        tile.id.z,
                        tile.id.x,
                        tile.id.y,
                        tile.layers,
                        tile.features,
                        tile.shape_count(),
                        tile.skipped,
                        tile.holes
                    );
                    // 只有可见瓦片到达才需要重建合并结果。
                    if self.desired.contains(&tile.id) {
                        self.merged_dirty = true;
                    }
                    self.last_used.insert(tile.id, self.tick);
                    self.tiles.insert(tile.id, tile);
                }
                Err(error) => {
                    // 失败写入 failed 表，之后不再重试（本会话内）。
                    self.errors_total += 1;
                    log::warn!(
                        "MVT tile {}/{}/{} failed: {error}",
                        ready.id.z,
                        ready.id.x,
                        ready.id.y
                    );
                    self.failed.insert(ready.id, error.to_string());
                }
            }
        }

        // 第四步：淘汰超限瓦片；若有变化则重建合并结果与统计。
        // `merged_dirty` 只会在“可见内容变化”时被置位，因此平移时的缓存
        // 命中和失败记录都不会引起无谓的重建。
        self.evict(limit);
        let changed = self.merged_dirty;
        if changed {
            self.rebuild_merged();
        }
        self.refresh_stats(started);
        changed
    }

    /// 淘汰可见集合之外的最近最少使用瓦片，直到驻留数回到上限之内。
    ///
    /// 只有在“视野本身就超过上限”时才可能淘汰可见瓦片（此时请求集合已被
    /// 截断，因此极少发生）。实现分两遍：先把视野外的候选按 LRU 排序淘汰；
    /// 若仍超限，再退化为“全局最旧优先”。
    fn evict(&mut self, limit: usize) {
        // 快速路径：没超限什么都不做（绝大多数帧走这里）。
        if self.tiles.len() <= limit {
            return;
        }
        // 第一遍：只考虑离开视野的瓦片，避免误删正在显示的内容。
        // 排序键是 (最后使用 tick, id)，因此同一 tick 的瓦片也有确定的顺序。
        let mut candidates: Vec<(u64, TileId)> = self
            .tiles
            .keys()
            .filter(|id| !self.desired.contains(id))
            .map(|id| (self.last_used.get(id).copied().unwrap_or(0), *id))
            .collect();
        candidates.sort_unstable();
        for (_, id) in candidates {
            if self.tiles.len() <= limit {
                break;
            }
            self.remove_tile(id);
        }
        // 第二遍：视野外的已经删完仍超限，只能删最旧的（含可见瓦片）。
        while self.tiles.len() > limit {
            let oldest = self
                .tiles
                .keys()
                .copied()
                .min_by_key(|id| self.last_used.get(id).copied().unwrap_or(0));
            let Some(id) = oldest else { break };
            self.remove_tile(id);
        }
    }

    /// 删除一块驻留瓦片并维护相关计数/脏标记。
    ///
    /// 瓦片不存在时是空操作（幂等），因此调用方无需先检查。
    fn remove_tile(&mut self, id: TileId) {
        // 幂等：不存在就直接返回，调用方无需预判。
        if self.tiles.remove(&id).is_none() {
            return;
        }
        self.last_used.remove(&id);
        self.evictions_total += 1;
        // 只有删掉的是可见瓦片，合并结果才需要重建。
        if self.desired.contains(&id) {
            self.merged_dirty = true;
        }
        log::debug!("MVT tile {}/{}/{} evicted", id.z, id.x, id.y);
    }

    /// 按 `desired` 顺序把驻留瓦片合并成一份 `DemoShapes`。
    ///
    /// 合并顺序即绘制顺序：后面的瓦片覆盖前面的。合并受
    /// [`MAX_MERGED_SHAPES`] 总上限约束，超出的图形被丢弃（自上而下按点、
    /// 线、面的顺序填充）。
    fn rebuild_merged(&mut self) {
        let started = Instant::now();
        // 先用局部变量构建，最后一次性替换，避免重建过程中暴露半成品状态。
        let mut merged = DemoShapes::empty();
        for id in &self.desired {
            if let Some(tile) = self.tiles.get(id) {
                append_tile_styled(&mut merged, tile, &self.style, MAX_MERGED_SHAPES);
            }
        }
        self.merged = merged;
        self.merged_dirty = false;
        // 版本号自增：宿主据此跳过不必要的文档重建。
        self.version += 1;
        self.rebuilds_total += 1;
        self.merge_ms = started.elapsed().as_secs_f64() * 1000.0;
        let counts = self.merged.counts();
        log::debug!(
            "MVT merged overlay rebuilt: {} shapes ({} points / {} lines / {} polygons) from {} tiles in {:.3} ms",
            counts.iter().sum::<usize>(),
            counts[0],
            counts[1],
            counts[2],
            self.desired
                .iter()
                .filter(|id| self.tiles.contains_key(id))
                .count(),
            self.merge_ms
        );
    }

    /// 用当前状态刷新 [`MvtStats`] 快照。
    ///
    /// 要素/图层/跳过/洞这几项只统计*可见*驻留瓦片，因此 HUD 显示的是“屏幕
    /// 上这部分内容”的规模，而不是整个缓存。
    fn refresh_stats(&mut self, started: Instant) {
        let mut stats = MvtStats {
            desired_tiles: self.desired.len(),
            resident_tiles: self.tiles.len(),
            pending_tiles: self.worker.in_flight(),
            failed_tiles: self.failed.len(),
            merged_shapes: self.merged.counts().iter().sum(),
            local_tiles: self.local_tiles,
            online_tiles: self.online_tiles,
            requests: self.requests_total,
            errors: self.errors_total,
            evictions: self.evictions_total,
            rebuilds: self.rebuilds_total,
            merge_ms: self.merge_ms,
            ..Default::default()
        };
        for id in &self.desired {
            if let Some(tile) = self.tiles.get(id) {
                stats.features += tile.features;
                stats.layers += tile.layers;
                stats.skipped += tile.skipped;
                stats.holes += tile.holes;
            }
        }
        // 耗时放在最后计算，包含前面所有统计遍历的开销。
        stats.last_update_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.stats = stats;
    }
}

// ---------------------------------------------------------------------------
// 合并辅助函数：在统一上限下拼接图形。
//
// 这三个函数都不接触 GPU、不做坐标变换，因此可以脱离渲染上下文单独测试。
// ---------------------------------------------------------------------------

/// 统计一份 `DemoShapes` 的图形总数（所有类别）。
///
/// 与 [`DemoShapes::counts`] 的区别是直接求和，调用方通常只关心总数（例如
/// 配额判断）。
pub fn shape_count(shapes: &DemoShapes) -> usize {
    shapes.counts().iter().sum()
}

/// 应用样式/过滤后，把一块瓦片的图形追加到目标集合。
///
/// 点/线/面分别处理：元数据缺失或该图层没有样式时按原样追加（保证未配置的
/// 图层仍可见）；`matches` 不通过则计入 `dropped`。
///
/// # 参数
///
/// - `destination`：目标合并集合；
/// - `tile`：待追加的瓦片；
/// - `style`：当前样式集；
/// - `cap`：合并后的图形总数上限。
///
/// # 返回
///
/// 因为过滤或上限而未追加的图形数量。
///
/// # 不变量
///
/// 返回后 `shape_count(destination) <= cap`。
fn append_tile_styled(
    destination: &mut DemoShapes,
    tile: &MvtTile,
    style: &MvtStyle,
    cap: usize,
) -> usize {
    // 剩余配额按“当前目标集合已有数量”计算。
    // 每个被追加的图形都消耗 1 个配额；被过滤掉的图形不消耗（它根本没进
    // 合并结果）。
    let mut room = cap.saturating_sub(shape_count(destination));
    let mut dropped = 0usize;

    // 点：逐个应用样式后追加。
    for (index, point) in tile.shapes.points.iter().enumerate() {
        if room == 0 {
            // 配额耗尽：剩余同类图形全部计为丢弃，直接跳出。
            dropped += tile.shapes.points.len() - index;
            break;
        }
        let Some(meta) = tile.point_meta.get(index) else {
            // 没有元数据（理论上不该发生）时保留原样，避免丢图形。
            destination.points.push(point.clone());
            room -= 1;
            continue;
        };
        let Some(layer_style) = style.style_for(meta) else {
            // 该图层未配置样式：按解码器的原始外观追加。
            destination.points.push(point.clone());
            room -= 1;
            continue;
        };
        if !layer_style.matches(meta) {
            // 被过滤器或 visible=false 排除。
            dropped += 1;
            continue;
        }
        let mut styled = point.clone();
        if let Some(color) = layer_style.color {
            styled.color = color;
        }
        if let Some(size) = layer_style.point_size_px {
            styled.size_px = size;
        }
        destination.points.push(styled);
        room -= 1;
    }

    // 线：与点相同的流程，但覆盖的是颜色与线宽。
    for (index, line) in tile.shapes.polylines.iter().enumerate() {
        if room == 0 {
            dropped += tile.shapes.polylines.len() - index;
            break;
        }
        let Some(meta) = tile.line_meta.get(index) else {
            destination.polylines.push(line.clone());
            room -= 1;
            continue;
        };
        let Some(layer_style) = style.style_for(meta) else {
            destination.polylines.push(line.clone());
            room -= 1;
            continue;
        };
        if !layer_style.matches(meta) {
            dropped += 1;
            continue;
        }
        let mut styled = line.clone();
        if let Some(color) = layer_style.color {
            styled.color = color;
        }
        if let Some(width) = layer_style.line_width_px {
            styled.width_px = width;
        }
        destination.polylines.push(styled);
        room -= 1;
    }

    // 面：颜色同时作用于描边与填充，填充透明度可单独覆盖。
    for (index, polygon) in tile.shapes.polygons.iter().enumerate() {
        if room == 0 {
            dropped += tile.shapes.polygons.len() - index;
            break;
        }
        let Some(meta) = tile.polygon_meta.get(index) else {
            destination.polygons.push(polygon.clone());
            room -= 1;
            continue;
        };
        let Some(layer_style) = style.style_for(meta) else {
            destination.polygons.push(polygon.clone());
            room -= 1;
            continue;
        };
        if !layer_style.matches(meta) {
            dropped += 1;
            continue;
        }
        let mut styled = polygon.clone();
        if let Some(color) = layer_style.color {
            // 覆盖 RGB；透明度优先取显式配置，否则沿用原填充透明度。
            styled.stroke = color;
            let alpha = layer_style.polygon_fill_alpha.unwrap_or(styled.fill[3]);
            styled.fill = [color[0], color[1], color[2], alpha];
        } else if let Some(alpha) = layer_style.polygon_fill_alpha {
            // 只改透明度，保留原有 RGB。
            styled.fill[3] = alpha;
        }
        if let Some(width) = layer_style.line_width_px {
            styled.width_px = width;
        }
        destination.polygons.push(styled);
        room -= 1;
    }

    dropped
}

/// 把 `source` 的图形追加到 `destination`，保证总数不超过 `cap`。
///
/// 填充顺序是 点 -> 线 -> 面 -> 扇区：先到先得，因此低层图形可能挤掉高层
/// 图形。返回没能放下的图形数量。
///
/// # 不变量
///
/// 返回后 `shape_count(destination) <= cap`；`destination` 中已有内容不会被
/// 删除或修改（只追加）。
pub fn append_shapes(destination: &mut DemoShapes, source: &DemoShapes, cap: usize) -> usize {
    let mut room = cap.saturating_sub(shape_count(destination));
    let mut dropped = 0usize;

    // 点：取 min(剩余配额, 源数量)。
    let take = source.points.len().min(room);
    destination.points.extend_from_slice(&source.points[..take]);
    dropped += source.points.len() - take;
    room -= take;

    // 线：用剩余配额继续填充。
    let take = source.polylines.len().min(room);
    destination
        .polylines
        .extend_from_slice(&source.polylines[..take]);
    dropped += source.polylines.len() - take;
    room -= take;

    // 面。
    let take = source.polygons.len().min(room);
    destination
        .polygons
        .extend_from_slice(&source.polygons[..take]);
    dropped += source.polygons.len() - take;
    room -= take;

    // 扇区（MVT 不会产生，但导入数据可能有）。
    // 放在最后是为了让点/线/面优先占用配额。
    let take = source.sectors.len().min(room);
    destination
        .sectors
        .extend_from_slice(&source.sectors[..take]);
    dropped += source.sectors.len() - take;
    dropped
}

/// 在同一个上限下合并静态文档图形与 MVT 叠加层。
///
/// 静态图形整体保留：如果它们已经占满上限，则叠加层一个图形也拿不到，
/// 丢弃数量通过返回值报告给调用方。
///
/// # 返回
///
/// `(合并结果, 被丢弃的叠加层图形数)`。
pub fn merge_shapes(base: &DemoShapes, overlay: &DemoShapes, cap: usize) -> (DemoShapes, usize) {
    // 从静态图形的完整拷贝开始，保证它们不会被上限截断。
    let mut merged = base.clone();
    let dropped = append_shapes(&mut merged, overlay, cap);
    (merged, dropped)
}

// ---------------------------------------------------------------------------
// 单元测试：样式过滤、上限、目标截断、LRU 淘汰与合并时机。
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::MAX_FEATURES;
    use crate::data::mvt::{MvtShapeMeta, MvtTile};
    use crate::math::geo::TileId;
    use crate::scene::plot::GeoPoint;

    /// 构造一条带 `side` 属性的元数据，便于测试过滤器。
    fn meta(layer: &str, side: &str) -> MvtShapeMeta {
        let mut properties = HashMap::new();
        properties.insert("side".to_owned(), side.to_owned());
        MvtShapeMeta {
            layer: layer.to_owned(),
            properties,
        }
    }

    /// 过滤器只保留红色阵营的点，并把它重染成红色。
    ///
    /// 该用例同时验证“过滤”与“重着色”两个步骤的顺序：先过滤再着色，
    /// 被过滤掉的图形不会被着色也不会占用配额。
    #[test]
    fn should_filter_and_recolor_mvt_shapes() {
        let mut tile = MvtTile::new(TileId::new(2, 1, 1));
        tile.shapes.points.push(GeoPoint {
            lon: 1.0,
            lat: 2.0,
            size_px: 4.0,
            color: [1.0, 1.0, 1.0, 1.0],
        });
        tile.shapes.points.push(GeoPoint {
            lon: 3.0,
            lat: 4.0,
            size_px: 4.0,
            color: [1.0, 1.0, 1.0, 1.0],
        });
        tile.point_meta = vec![meta("units", "red"), meta("units", "blue")];

        // units 图层：只保留 side=red，并统一改成红色。
        let mut style = MvtStyle::default();
        style.set_layer(
            "units",
            MvtLayerStyle {
                color: Some([1.0, 0.0, 0.0, 1.0]),
                filters: vec![MvtFilter::Eq {
                    key: "side".to_owned(),
                    value: "red".to_owned(),
                }],
                ..Default::default()
            },
        );
        let mut merged = DemoShapes::empty();
        append_tile_styled(&mut merged, &tile, &style, MAX_MERGED_SHAPES);
        assert_eq!(merged.points.len(), 1);
        assert_eq!(merged.points[0].color, [1.0, 0.0, 0.0, 1.0]);
    }

    /// 未配置样式的图层保持原色；`visible = false` 的图层整体隐藏。
    ///
    /// 这条用例保护“默认不干预”的原则：只有显式配置的图层才会被改色或
    /// 隐藏，避免升级样式表时误伤其它数据源。
    #[test]
    fn should_keep_unstyled_layers_and_hide_invisible_layers() {
        let mut tile = MvtTile::new(TileId::new(2, 1, 1));
        tile.shapes.points.push(GeoPoint {
            lon: 1.0,
            lat: 2.0,
            size_px: 4.0,
            color: [0.2, 0.3, 0.4, 1.0],
        });
        tile.point_meta = vec![meta("other", "x")];

        // 默认样式表里没有 other 图层：原样保留。
        let mut merged = DemoShapes::empty();
        append_tile_styled(&mut merged, &tile, &MvtStyle::default(), MAX_FEATURES);
        assert_eq!(merged.points.len(), 1);
        assert_eq!(merged.points[0].color, [0.2, 0.3, 0.4, 1.0]);

        // 显式隐藏后一个都不留。
        let mut style = MvtStyle::default();
        style.set_layer(
            "other",
            MvtLayerStyle {
                visible: false,
                ..Default::default()
            },
        );
        let mut merged = DemoShapes::empty();
        append_tile_styled(&mut merged, &tile, &style, MAX_FEATURES);
        assert!(merged.points.is_empty());
    }

    /// 创建测试专用临时目录（带进程号与纳秒时间戳，避免并发冲突）。
    ///
    /// 目录已存在时先递归删除，保证测试从干净状态开始。
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ew_gis_mvt_layer_{}_{}_{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.subsec_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    /// 构造一个白色点，供测试快速拼装场景。
    fn point(lon: f64, lat: f64) -> GeoPoint {
        GeoPoint {
            lon,
            lat,
            size_px: 4.0,
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// 构造一块含 `count` 个点的假瓦片，坐标为“瓦片坐标 + 序号偏移”。
    fn tile_with_points(id: TileId, count: usize) -> MvtTile {
        let mut tile = MvtTile::new(id);
        tile.layers = 1;
        tile.features = count;
        for index in 0..count {
            tile.shapes
                .points
                .push(point(id.x as f64 + index as f64 * 0.1, id.y as f64));
        }
        tile
    }

    /// 合并保留静态图形、只对叠加层施加上限。
    ///
    /// 这是“矢量图层不抢占底图预算”的核心约束：静态文档永远完整，叠加层
    /// 用剩下的配额。
    #[test]
    fn merge_keeps_the_static_shapes_and_caps_the_overlay() {
        let mut base = DemoShapes::empty();
        base.points.push(point(1.0, 2.0));
        base.points.push(point(3.0, 4.0));

        let mut overlay = DemoShapes::empty();
        for index in 0..5 {
            overlay.points.push(point(5.0 + index as f64, 6.0));
        }

        // 上限 4：静态 2 个 + 叠加层只能再放 2 个。
        let (merged, dropped) = merge_shapes(&base, &overlay, 4);
        assert_eq!(shape_count(&merged), 4);
        assert_eq!(merged.points.len(), 4);
        assert_eq!(dropped, 3);
        // 静态图形在上限内仍然完整保留（顺序在前）。
        assert_eq!(merged.points[0].lon, 1.0);
        assert_eq!(merged.points[1].lon, 3.0);

        // 上限已被静态文档占满：叠加层全部丢弃。
        let (all_static, dropped) = merge_shapes(&base, &overlay, 2);
        assert_eq!(all_static.points.len(), 2);
        assert_eq!(dropped, 5);
    }

    /// `append_shapes` 先填点、再填线：配额耗尽后线一个也放不下。
    ///
    /// 填充顺序固定为 点 -> 线 -> 面 -> 扇区，因此结果可预测、可测试。
    #[test]
    fn append_shapes_fills_points_then_lines_then_polygons() {
        let mut destination = DemoShapes::empty();
        destination.points.push(point(0.0, 0.0));
        let mut source = DemoShapes::empty();
        source.points.push(point(1.0, 1.0));
        source.polylines.push(crate::scene::plot::GeoPolyline {
            points: vec![[2.0, 2.0], [3.0, 3.0]],
            width_px: 1.5,
            color: [1.0, 0.0, 0.0, 1.0],
        });
        // 上限 2：已占用 1，源的点占掉最后 1 个配额，线被丢弃。
        let dropped = append_shapes(&mut destination, &source, 2);
        assert_eq!(destination.points.len(), 2);
        assert_eq!(destination.polylines.len(), 0);
        assert_eq!(dropped, 1);
    }

    /// 合并只使用 `desired` 中的瓦片；缓存瓦片不参与，且未变化时不重建。
    ///
    /// “未变化不重建”是性能关键：静止画面下每帧都不应触发合并，否则 5 万
    /// 图形的拷贝会稳定吃掉一帧预算。
    #[test]
    fn layer_merges_only_the_desired_tiles() {
        let dir = temp_dir("merge");
        let mut layer = MvtLayer::new(MvtSource::new("", &dir), DEFAULT_MAX_TILES);
        let visible = TileId::new(4, 3, 2);
        let cached = TileId::new(4, 4, 2);
        layer.insert_tile(tile_with_points(visible, 2));
        layer.insert_tile(tile_with_points(cached, 3));
        // 仅插入不触发合并：版本号仍是 0。
        assert_eq!(layer.version(), 0, "inserting alone does not merge");

        let changed = layer.update(&[visible]);
        assert!(changed, "the merged overlay was rebuilt");
        assert_eq!(layer.version(), 1);
        assert_eq!(shape_count(layer.merged()), 2);
        assert_eq!(layer.stats.merged_shapes, 2);
        assert_eq!(layer.stats.features, 2);
        assert_eq!(layer.stats.layers, 1);
        assert_eq!(layer.stats.resident_tiles, 2, "the cache tile stays");
        assert_eq!(layer.stats.desired_tiles, 1);
        assert_eq!(layer.stats.rebuilds, 1);

        // 下一帧没有任何变化：不应重建（版本号不变）。
        assert!(!layer.update(&[visible]));
        assert_eq!(layer.version(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 超出上限时，离开视野的瓦片按 LRU 被淘汰。
    ///
    /// 用例把上限设为 1，从而让“两个驻留、一个可见”的局面必然触发淘汰；
    /// 同时验证淘汰后合并结果只含保留的瓦片。
    #[test]
    fn eviction_drops_tiles_that_left_the_view_over_the_cap() {
        let dir = temp_dir("evict");
        let mut layer = MvtLayer::new(MvtSource::new("", &dir), 1);
        let keep = TileId::new(2, 1, 1);
        let drop = TileId::new(2, 2, 1);
        layer.insert_tile(tile_with_points(keep, 1));
        layer.insert_tile(tile_with_points(drop, 1));

        // 上限为 1：drop 离开视野后被淘汰，只留下 keep。
        layer.update(&[keep]);
        assert_eq!(layer.stats.resident_tiles, 1);
        assert_eq!(layer.stats.evictions, 1);
        assert_eq!(shape_count(layer.merged()), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 目标列表按 `max_tiles` 截断，且失败是异步到达的。
    ///
    /// 截断发生在请求之前，因此即使场景要求 100 块瓦片，队列里也最多只有
    /// `max_tiles` 个请求。
    #[test]
    fn desired_is_truncated_to_the_cap() {
        let dir = temp_dir("truncate");
        let mut layer = MvtLayer::new(MvtSource::new("", &dir), 2);
        let ids = [
            TileId::new(3, 0, 0),
            TileId::new(3, 1, 0),
            TileId::new(3, 2, 0),
            TileId::new(3, 3, 0),
        ];
        layer.update(&ids);
        assert_eq!(layer.desired().len(), 2);
        assert_eq!(layer.stats.desired_tiles, 2);
        // 请求刚发出，失败（如果有）要等后续帧才会出现。
        assert_eq!(
            layer.stats.failed_tiles, 0,
            "failures arrive asynchronously"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
