//! 输入或更新之后由宿主排空的事件。
//!
//! 查看器从不回调宿主：它把 [`ViewerEvent`] 排进队列，宿主每帧（或按定时器）
//! 轮询 [`crate::viewer::Viewer::drain_events`]。这样 `ew_gis` 与 UI 工具包保持
//! 独立，渲染循环里也不会出现重入调用（宿主的处理逻辑若再调用 viewer，
//! 会破坏“单帧单次更新”的不变量）。

use crate::input::CursorIcon;
use crate::scene::plot::ElementId;
use crate::viewer::{PointerButton, ViewState};

/// 宿主可能关心的一次状态变化。
///
/// 生命周期：每个事件由 viewer 内部的某条路径生成后立即入队，队列按 FIFO
/// 顺序保留到宿主调用 `drain_events`；队列有上限（见 `Viewer::push_event`），
/// 溢出时丢弃最旧的事件，因此宿主应当每帧排空一次，而不是长期积压。
#[derive(Clone, Debug)]
pub enum ViewerEvent {
    /// 光标下的元素发生了变化。
    ///
    /// 参数是新的悬停元素；`None` 表示光标离开了所有元素。拖拽期间和按住
    /// Shift 期间不会产生该事件（此时指针用于拖拽/框选，而非悬停）。
    HoverChanged(Option<ElementId>),
    /// 选择集发生了变化。空列表表示当前没有任何元素被选中。
    ///
    /// 事件携带的是完整集合而不是增量，宿主可直接用它覆盖自己的选中状态。
    SelectionChanged(Vec<ElementId>),
    /// 一次完整的点击，附带能够映射时得到的地理位置。
    Clicked {
        /// 点击后被选中（或保持选中）的元素；空处点击为 `None`。
        id: Option<ElementId>,
        /// 光标位置对应的经纬度（度），无法落到地表（例如指向天空）时为 `None`。
        lonlat: Option<[f64; 2]>,
        /// 触发这次点击的鼠标键。
        button: PointerButton,
    },
    /// 双击：命中元素或已选元素时，`Viewer` 已执行 Focus，宿主可同步 UI。
    DoubleClicked {
        id: Option<ElementId>,
        lonlat: Option<[f64; 2]>,
        position: [f32; 2],
    },
    /// 右键单击：目标已按宿主约定先选中，宿主可在此弹出菜单。
    ContextMenuRequested {
        id: Option<ElementId>,
        lonlat: Option<[f64; 2]>,
        position: [f32; 2],
    },
    /// 光标形状变化，宿主映射到自己的 UI 工具包。
    CursorChanged(CursorIcon),
    /// 相机因输入、`set_view` 或一次飞行结束而移动。
    ///
    /// 同一个状态在 `update` 中被去重，所以宿主不会因为“没有变化的帧”而收到
    /// 重复事件。
    CameraChanged(ViewState),
    /// 瓦片的待上传/常驻数量发生变化。
    TilesChanged {
        /// 正在请求或等待上传的瓦片数量。
        pending: usize,
        /// 已经驻留在图集中的瓦片数量。
        resident: usize,
    },
    /// MVT 叠加层的版本发生变化。
    MvtChanged {
        /// 单调递增的叠加层版本号，由 `MvtLayer` 在合并完成后推进。
        version: u64,
        /// 该版本是否已经完全稳定（可视瓦片全部到齐，不再有新请求）。
        settled: bool,
    },
    /// 一条非致命错误，宿主可能想提示给用户（例如瓦片请求失败）。
    Error(String),
}
