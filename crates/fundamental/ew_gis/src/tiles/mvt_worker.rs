//! 后台 MVT 抓取/解码工作线程。
//!
//! 主线程从不做 MVT I/O 或 protobuf 解码。它入队瓦片号、取出已解码的
//! [`MvtTile`]，并维护"常驻/可见"集合。本模块与影像侧的
//! [`crate::tiles::worker::TileWorker`] 形状一致，但有两处因矢量路径而不同：
//!
//! * 失败以 `Err` 送达而不是被吞掉，这样图层可以计数，并停止每帧重新请求同一块
//!   瓦片；
//! * 解码在 `catch_unwind` 里执行：`geozero` 的命令读取器会对几何流做下标访问，
//!   一块被截断的瓦片（来自坏掉的服务端）本来会杀死工作线程，并让它负责的瓦片
//!   永远停在 pending 状态。
//!
//! ## 生命周期
//!
//! 请求从入队到结果被取走期间，编号一直留在 `requested` 集合里；取走时移除。
//! 这个集合既是去重依据，也是"还有多少在飞"的唯一来源，因此它必须与通道内容
//! 严格对应——发送失败时回滚、取走时删除，两处都不能漏。

use std::collections::HashSet;
use std::sync::Arc;
use std::thread;

use crossbeam_channel::{Receiver, Sender, unbounded};

use crate::data::mvt::{MvtError, MvtOrigin, MvtSource, MvtTile, decode_mvt};
use crate::math::geo::TileId;

/// 一条 MVT 请求。与影像侧一样，目前只携带编号。
///
/// 独立类型而不是直接用 `TileId`：将来若要携带优先级或图层过滤条件，只改这里就
/// 够，不影响通道签名。
#[derive(Clone, Copy, Debug)]
pub struct MvtRequest {
    /// 要抓取并解码的瓦片编号。
    pub id: TileId,
}

/// 一条完成的请求：解码成功的瓦片，或阻止它成功的错误。
///
/// 它不实现 `Clone`：`MvtTile` 里的几何数据较大，搬运所有权比复制更合适；接收方
/// 取走结果后即拥有它。
///
/// `tile` 与 `origin` 的组合有两种有效形态：成功时 `origin` 为 `Some`、`tile`
/// 为 `Ok`；失败时 `origin` 为 `None`（未能解析出来源），`tile` 为 `Err`。
pub struct MvtReady {
    /// 瓦片编号。
    pub id: TileId,
    /// 字节来源；在解析出来源之前就失败时为 `None`。
    pub origin: Option<MvtOrigin>,
    /// 解码结果：瓦片或错误。
    pub tile: Result<MvtTile, MvtError>,
}

/// MVT 工作线程池的句柄（主线程侧）。
///
/// 与影像侧不同，这里的结果带 `Result`：图层需要区分"暂时失败（可重试）"与
/// "解码错误（重试也没用）"，而影像侧只需要"跳过这一块"。
///
/// GPU 资源生命周期：不持有 GPU 资源。解码出的 `MvtTile` 是 CPU 侧几何，由调用
/// 方转成矢量实例后再上传。
///
/// 不变量：`requested` 恰好等于"已入队但尚未取走结果"的瓦片集合；`try_recv`
/// 成功时必定把该编号从集合中移除。
pub struct MvtWorker {
    /// 请求发送端；`Drop` 时关闭以结束 worker 循环。
    request_tx: Sender<MvtRequest>,
    /// 结果接收端，由主线程非阻塞轮询。
    ready_rx: Receiver<MvtReady>,
    /// 工作线程句柄，只在析构时读取（见 `Drop`）。
    threads: Vec<thread::JoinHandle<()>>,
    /// 在飞的编号集合，用于请求去重。
    requested: HashSet<TileId>,
    /// 累计取出的结果数，用于统计。
    pub completed: u64,
}

impl MvtWorker {
    /// 启动 `thread_count` 个 MVT 工作线程（钳制到 1..=4）。
    ///
    /// 上限比影像侧低（4 对 6）：MVT 解码是 CPU 密集的几何解析，线程过多反而会
    /// 与渲染线程抢核。`source` 用 `Arc` 共享，内部按需做本地读或 HTTP 抓取。
    pub fn spawn(source: Arc<MvtSource>, thread_count: usize) -> Self {
        let (request_tx, request_rx) = unbounded::<MvtRequest>();
        let (ready_tx, ready_rx) = unbounded::<MvtReady>();
        let thread_count = thread_count.clamp(1, 4);
        let mut threads = Vec::with_capacity(thread_count);
        for index in 0..thread_count {
            let request_rx = request_rx.clone();
            let ready_tx = ready_tx.clone();
            let source = Arc::clone(&source);
            threads.push(
                thread::Builder::new()
                    .name(format!("ew-gis-mvt-{index}"))
                    .spawn(move || {
                        // 每条线程独立消费：`recv` 空时阻塞，发送端全部丢弃后
                        // 返回 `Err` 并退出循环。
                        while let Ok(request) = request_rx.recv() {
                            let id = request.id;
                            // `AssertUnwindSafe`：`source` 在 panic 之后仍可使用
                            // （它是只读的），因此跨 unwind 借用在语义上安全。
                            let decoded =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    let (bytes, origin) = source.fetch(id)?;
                                    let tile = decode_mvt(id, &bytes)?;
                                    Ok::<_, MvtError>((tile, origin))
                                }));
                            let ready = match decoded {
                                Ok(Ok((tile, origin))) => MvtReady {
                                    id,
                                    origin: Some(origin),
                                    tile: Ok(tile),
                                },
                                Ok(Err(error)) => MvtReady {
                                    id,
                                    origin: None,
                                    tile: Err(error),
                                },
                                // panic 被转成普通解码错误：线程继续活着服务后续
                                // 请求，调用方也能像对待坏瓦片一样处理它。
                                Err(_) => MvtReady {
                                    id,
                                    origin: None,
                                    tile: Err(MvtError::Decode {
                                        z: id.z,
                                        x: id.x,
                                        y: id.y,
                                        message: "MVT decoder panicked on a malformed tile"
                                            .to_string(),
                                    }),
                                },
                            };
                            if ready_tx.send(ready).is_err() {
                                // 图层已被丢弃：结束本线程，避免无意义地继续解码。
                                break;
                            }
                        }
                    })
                    .expect("spawn MVT worker"),
            );
        }
        Self {
            request_tx,
            ready_rx,
            threads,
            requested: HashSet::new(),
            completed: 0,
        }
    }

    /// 入队一块瓦片，除非它已经在飞。返回是否真的入队。
    ///
    /// `insert` 的返回值同时完成"去重"与"登记"：只有第一次插入成功才发送请求，
    /// 因此同一帧里多个图层请求同一块瓦片时只会抓取一次。发送失败则回滚集合，
    /// 保持不变量成立。
    pub fn request(&mut self, id: TileId) -> bool {
        // 已经在飞：不重复入队（同一帧里多个图层可能请求同一块）。
        if !self.requested.insert(id) {
            return false;
        }
        if self.request_tx.send(MvtRequest { id }).is_err() {
            self.requested.remove(&id);
            log::warn!("MVT worker channel closed while requesting {:?}", id);
            return false;
        }
        true
    }

    /// 非阻塞地取出一个结果，并把它从"在飞"集合中移除。
    ///
    /// 只有取出成功才算完成，因此调用方可以随后立刻重新请求同一块瓦片（图层
    /// 自己决定它是否还需要）。
    pub fn try_recv(&mut self) -> Option<MvtReady> {
        // `Empty` 与 `Disconnected` 都当作"暂时没有"：线程池关闭后调用方不该
        // 进入错误分支。
        match self.ready_rx.try_recv() {
            Ok(ready) => {
                self.requested.remove(&ready.id);
                self.completed += 1;
                Some(ready)
            }
            Err(_) => None,
        }
    }

    /// 某块瓦片当前是否在飞（已入队、结果未取走）。
    ///
    /// 图层用它避免"同一块瓦片每帧都入队"：入队是幂等的，但重复入队会让工作线程
    /// 做无用的抓取与解码。
    pub fn is_in_flight(&self, id: TileId) -> bool {
        self.requested.contains(&id)
    }

    /// 在飞请求数量，用于 HUD 与"是否已加载完"的判断。
    ///
    /// 归零意味着所有已入队请求都已被取走，但**不**保证没有失败：失败的结果同样
    /// 会从集合里移除。
    pub fn in_flight(&self) -> usize {
        self.requested.len()
    }
}

impl Drop for MvtWorker {
    /// 丢弃发送端让每个 worker 退出 `recv` 循环。
    ///
    /// 句柄同样**不 join**：关闭时不能因为一次慢 HTTP 超时把事件循环卡住。
    fn drop(&mut self) {
        let _ = &self.threads;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    use crate::data::mvt::MvtOrigin;
    use geozero::mvt::tile;
    use geozero::mvt::{Message, Tile};

    /// 建一个带进程号与时间戳的唯一临时目录，避免并行测试互相踩踏。
    ///
    /// 先尝试删掉同名残留再创建，因此重复运行时不会因为上次的失败而中断。
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ew_gis_mvt_worker_{}_{}_{}",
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

    /// 构造一块最小的合法 MVT：一个含单点要素的 `points` 图层（extent 4096）。
    ///
    /// 几何指令 `[9, 20, 20]` 表示"MoveTo(1) + 坐标 (20,20)"，足以让解码器产出
    /// 一个点，从而验证解码链路而非仅验证字节读取。
    fn tile_bytes() -> Vec<u8> {
        let mut layer = tile::Layer {
            version: 2,
            name: "points".to_string(),
            extent: Some(4096),
            ..Default::default()
        };
        // 几何指令：9 = MoveTo(1)，20/20 是解码后的 (x, y) 坐标。
        layer.features.push(tile::Feature {
            r#type: Some(tile::GeomType::Point as i32),
            geometry: vec![9, 20, 20],
            ..Default::default()
        });
        Tile {
            layers: vec![layer],
        }
        .encode_to_vec()
    }

    /// 在超时时间内轮询 worker，取到结果就返回；超时返回 `None`。
    ///
    /// 用 5 ms 的轮询间隔而不是阻塞接收：测试需要验证"不会挂起"，阻塞调用会让
    /// 失败表现为测试超时而不是断言失败。
    fn wait(worker: &mut MvtWorker, timeout: Duration) -> Option<MvtReady> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(ready) = worker.try_recv() {
                return Some(ready);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// 本地瓦片应被解码出一个点，且同一编号在飞期间不会重复入队。
    #[test]
    fn worker_decodes_a_local_tile_and_deduplicates_requests() {
        let dir = temp_dir("local");
        let id = TileId::new(2, 1, 1);
        let path = dir.join("2").join("1").join("1.mvt");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("tile dir");
        std::fs::write(&path, tile_bytes()).expect("write tile");

        let mut worker = MvtWorker::spawn(Arc::new(MvtSource::new("", &dir)), 2);
        // 首次请求必须入队；重复请求必须被去重拒绝。
        assert!(worker.request(id), "first request is queued");
        assert!(!worker.request(id), "the same tile is not queued twice");
        assert_eq!(worker.in_flight(), 1);
        assert!(worker.is_in_flight(id));

        let ready = wait(&mut worker, Duration::from_secs(5)).expect("worker result");
        // 结果必须带回编号与来源，且从"在飞"集合里移除。
        assert_eq!(ready.id, id);
        assert_eq!(ready.origin, Some(MvtOrigin::Local));
        assert_eq!(worker.in_flight(), 0);
        let tile = ready.tile.expect("decoded tile");
        assert_eq!(tile.shapes.points.len(), 1);
        // 已完成的请求可以被重新入队（是否还需要由图层决定）。
        assert!(worker.request(id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 缺失的瓦片必须作为错误返回，而不是让 worker 挂起或阻塞。
    #[test]
    fn worker_reports_a_missing_tile_instead_of_hanging() {
        let dir = temp_dir("missing");
        let id = TileId::new(3, 2, 1);
        let mut worker = MvtWorker::spawn(Arc::new(MvtSource::new("", &dir)), 1);
        assert!(worker.request(id));
        let ready = wait(&mut worker, Duration::from_secs(5)).expect("worker result");
        // 失败结果不带来源（在解析出来源之前就失败了），且必须是 `Err`。
        assert_eq!(ready.origin, None);
        assert!(ready.tile.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
