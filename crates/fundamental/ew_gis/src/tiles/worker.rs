//! 后台瓦片抓取/解码工作线程。
//!
//! 主线程绝不触碰网络与图像解码器。它只负责：把 `TileRequest` 入队、取出已就绪
//! 的 RGBA 缓冲、分配图集层，并且每帧最多上传四层。这样事件循环的最坏停顿与
//! 网络延迟完全解耦。
//!
//! 线程模型：每个 worker 一条 `std::thread`，通过 crossbeam 的无界通道接收请求、
//! 发送结果。通道无界是有意的——请求数量本来就受 LOD 预算限制（最多 127 块），
//! 加了上界反而会让 `request` 需要处理"满了"的分支。

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};

use crate::math::geo::TileId;
use crate::tiles::provider::{Provider, TileOrigin};

/// 所有工作线程之间网络瓦片请求的最小间隔。
///
/// 公共 OSM 瓦片服务器会对突发流量限流，随后直接封禁，因此一次缩放排入四十块
/// 瓦片时必须把它们摊开。`None` 用于离线类型：它们在本地生成或读取瓦片，不需要
/// 任何节流。60 ms ≈ 每秒 16 块，低于公共服务的建议上限。
const MIN_FETCH_INTERVAL: Option<Duration> = Some(Duration::from_millis(60));

/// 一条瓦片请求。目前只有编号，保留独立类型是为了将来可以携带优先级。
#[derive(Clone, Copy, Debug)]
pub struct TileRequest {
    /// 要抓取的瓦片编号。
    pub id: TileId,
}

/// 一条已完成的请求：成功时带像素，失败时带 `failed` 标记。
///
/// `rgba` 的长度在成功分支恒为 512×512×4（provider 负责缩放）；失败分支为空
/// 向量，`origin` 只是占位（`Procedural`），调用方不应依赖它的语义。
pub struct TileReady {
    /// 瓦片编号。
    pub id: TileId,
    /// 已解码并缩放到 512×512 的 RGBA 像素；失败时为空。
    pub rgba: Vec<u8>,
    /// 像素的来源（在线/本地/程序化），用于日志与统计。
    pub origin: TileOrigin,
    /// 该瓦片无法产出（网络失败、主机被封禁、解码错误）。系统会继续把父级
    /// 瓦片留在屏幕上，并在稍后重试。
    pub failed: bool,
}

/// 瓦片工作线程池的句柄（主线程侧）。
///
/// 主线程只通过两个通道端点与它交互：`request` 入队、`try_recv` 取结果，两者都
/// 不会阻塞事件循环。真正的网络/解码成本全部落在工作线程上。
///
/// GPU 资源生命周期：本类型不持有任何 GPU 资源，只搬运 CPU 像素；像素在
/// `upload_ready` 中被写入图集后即被丢弃。
pub struct TileWorker {
    /// 请求发送端；`Drop` 时关闭，使 worker 的 `recv` 返回错误并退出循环。
    request_tx: Sender<TileRequest>,
    /// 结果接收端，由主线程用 `try_recv` 非阻塞地消费。
    ready_rx: Receiver<TileReady>,
    /// 工作线程句柄。只在析构时读取（见 `Drop` 的说明）。
    threads: Vec<thread::JoinHandle<()>>,
    /// 累计取出的结果数，用于统计。
    pub completed: u64,
}

impl TileWorker {
    /// 启动 `thread_count` 个工作线程（钳制到 1..=8）。
    ///
    /// 参数：
    /// - `provider`：共享的瓦片来源，线程间用 `Arc` 共享；其内部 `ureq::Agent`
    ///   本身支持并发；
    /// - `thread_count`：并发度；越多越吃 CPU 解码，但公共瓦片服务反而会被限流。
    ///
    /// 节流门（`gate`）是一个保存"下次允许请求时刻"的互斥量：所有线程共用它，
    /// 从而把请求间隔变成**全体线程**的间隔，而不是每线程各自的间隔。
    pub fn spawn(provider: Arc<Provider>, thread_count: usize) -> Self {
        let (request_tx, request_rx) = unbounded::<TileRequest>();
        let (ready_tx, ready_rx) = unbounded::<TileReady>();
        let thread_count = thread_count.clamp(1, 8);
        let interval = if provider.uses_network() {
            MIN_FETCH_INTERVAL
        } else {
            None
        };
        // 初始值回拨一个间隔：第一个请求不会在启动时被迫等待。
        let gate = Arc::new(Mutex::new(Instant::now() - interval.unwrap_or_default()));
        let mut threads = Vec::with_capacity(thread_count);
        for index in 0..thread_count {
            // 每条线程各自克隆一份通道端点；`Receiver` 克隆后是"多消费者"语义，
            // 每条请求只会被一个线程取走。
            let request_rx = request_rx.clone();
            let ready_tx = ready_tx.clone();
            let provider = Arc::clone(&provider);
            let gate = Arc::clone(&gate);
            threads.push(
                thread::Builder::new()
                    .name(format!("ew-gis-tile-{index}"))
                    .spawn(move || {
                        while let Ok(request) = request_rx.recv() {
                            if let Some(interval) = interval {
                                // 持锁睡眠把请求在所有工作线程之间串行化；
                                // 锁只在"计算等待 + 睡眠"期间持有，不会包住
                                // 网络与解码，因此不至于把并发压成 1。
                                if let Ok(mut last) = gate.lock() {
                                    let earliest = *last + interval;
                                    let now = Instant::now();
                                    if earliest > now {
                                        thread::sleep(earliest - now);
                                    }
                                    *last = Instant::now();
                                }
                            }
                            let ready = match provider.load_optional(request.id) {
                                Some(image) => TileReady {
                                    id: request.id,
                                    rgba: image.rgba,
                                    origin: image.origin,
                                    failed: false,
                                },
                                None => TileReady {
                                    id: request.id,
                                    rgba: Vec::new(),
                                    origin: TileOrigin::Procedural,
                                    failed: true,
                                },
                            };
                            // 接收端消失（查看器已关闭）时忽略错误即可：本线程
                            // 会在下一轮 `recv` 时因发送端关闭而自然退出。
                            let _ = ready_tx.send(ready);
                        }
                    })
                    .expect("spawn tile worker"),
            );
        }
        Self {
            request_tx,
            ready_rx,
            threads,
            completed: 0,
        }
    }

    /// 把一条请求放入队列。
    ///
    /// 通道已关闭（所有 worker 已退出）时只告警：调用方是"尽力而为"的请求路径，
    /// 没有可恢复的动作。
    pub fn request(&self, id: TileId) {
        if self.request_tx.send(TileRequest { id }).is_err() {
            log::warn!("tile worker channel closed while requesting {:?}", id);
        }
    }

    /// 非阻塞地取出一个已完成结果；没有结果时返回 `None`。
    ///
    /// 只处理 `try_recv` 的成功分支，`Empty` 与 `Disconnected` 都视为"暂时没有"：
    /// 关闭后的线程池不应该让调用方陷入错误处理分支。
    pub fn try_recv(&mut self) -> Option<TileReady> {
        match self.ready_rx.try_recv() {
            Ok(ready) => {
                self.completed += 1;
                Some(ready)
            }
            Err(_) => None,
        }
    }
}

impl Drop for TileWorker {
    /// 丢弃发送端，让每条 worker 退出 `recv` 循环。
    ///
    /// 这里**故意不 join** 线程句柄：关闭时不能因为一次慢 HTTP 超时把事件循环
    /// 卡住。线程会在当前请求结束后自行退出，进程退出时由操作系统回收。
    fn drop(&mut self) {
        let _ = &self.threads;
    }
}
