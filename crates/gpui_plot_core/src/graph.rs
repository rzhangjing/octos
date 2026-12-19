//! 图型目录（Graph catalog）。
//!
//! 这一层把 Origin 风格的图型名称与底层 PlotItem 分开：图型目录负责名称、
//! 分类和默认行为，真正的渲染由各个 Mark / PlotItem 完成。

/// 图型分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphCategory {
    /// 基础 2D 图。
    Basic2D,
    /// 柱、饼、面积。
    BarPieArea,
    /// 统计图。
    Statistical,
    /// 等高线图。
    Contour,
    /// 专用图。
    Specialized,
    /// 3D 图。
    ThreeD,
    /// 标注和参考线。
    Annotation,
}

impl GraphCategory {
    /// 分类名称。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Basic2D => "Basic 2D",
            Self::BarPieArea => "Bar / Pie / Area",
            Self::Statistical => "Statistical",
            Self::Contour => "Contour",
            Self::Specialized => "Specialized",
            Self::ThreeD => "3D",
            Self::Annotation => "Annotation",
        }
    }
}

/// 当前已实现的图型目录。
///
/// 后续 Origin 全量目录会扩充这个枚举；这里先登记已经具备 GPUI 渲染能力的
/// 基础图型，新增图型不再通过测试窗口中的硬编码列表维护。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphType {
    /// 折线。
    Line,
    /// 折线 + 数据点标记。
    LineSymbol,
    /// 折线 + Y 误差。
    LineErrorY,
    /// 折线 + X 误差。
    LineErrorX,
    /// 折线 + XY 误差。
    LineErrorXY,
    /// 水平阶梯线。
    HorizontalStep,
    /// 样条折线。
    Spline,
    /// 垂直阶梯折线。
    VerticalStep,
    /// Lollipop 图。
    Lollipop,
    /// 垂直 drop line。
    VerticalDropLine,
    /// 散点。
    Scatter,
    /// 分箱散点。
    BinnedScatter,
    /// 颜色映射散点。
    ColorMappedScatter,
    /// 带 Y 误差的散点。
    ScatterErrorY,
    /// 带 X 误差的散点。
    ScatterErrorX,
    /// 带 X/Y 误差的散点。
    ScatterErrorXY,
    /// 气泡图。
    Bubble,
    /// 带 Y 误差气泡图。
    BubbleErrorY,
    /// 带 X 误差气泡图。
    BubbleErrorX,
    /// 带 XY 误差气泡图。
    BubbleErrorXY,
    /// 颜色映射气泡图。
    ColorMappedBubble,
    /// 向量图。
    Vector,
    /// 起点 + 角度 / 长度向量图。
    VectorAngle,
    /// 雷达图。
    Radar,
    /// 填充雷达图。
    RadarFilled,
    /// 雷达散点图。
    RadarScatter,
    /// 雷达折线图。
    RadarLine,
    /// 填充雷达散点图。
    RadarFilledScatter,
    /// 填充雷达折线图。
    RadarFilledLine,
    /// 极坐标折线。
    Polar,
    /// 极坐标散点。
    PolarScatter,
    /// 极坐标折线 + 标记。
    PolarSymbol,
    /// 极坐标柱状图。
    PolarBar,
    /// 极坐标柱状图 + 折线。
    PolarBarLine,
    /// 极坐标柱状图 + 散点。
    PolarBarScatter,
    /// 极坐标柱状图 + 面积。
    PolarBarArea,
    /// 极坐标柱状图 + 折线 + 散点。
    PolarBarLineScatter,
    /// 极坐标柱状图 + 面积 + 折线。
    PolarBarAreaLine,
    /// 极坐标柱状图 + 面积 + 散点。
    PolarBarAreaScatter,
    /// 极坐标柱状图 + 面积 + 折线 + 散点。
    PolarBarAreaLineScatter,
    /// 极坐标面积图。
    PolarArea,
    /// 极坐标面积图 + 标记。
    PolarAreaSymbol,
    /// 极坐标面积图 + 折线。
    PolarAreaLine,
    /// 极坐标面积图 + 折线 + 标记。
    PolarAreaLineSymbol,
    /// 极坐标矢量图。
    PolarQuiver,
    /// 三元图。
    Ternary,
    /// 三元散点。
    TernaryScatter,
    /// 3D 三元散点。
    Ternary3D,
    /// 3D 三元轨迹。
    Ternary3DLine,
    /// 3D 三元散点 + Z 误差。
    Ternary3DError,
    /// 3D 三元轨迹 + Z 误差。
    Ternary3DLineError,
    /// 3D 三元散点 + 垂线。
    Ternary3DDrop,
    /// 3D 三元轨迹 + 垂线。
    Ternary3DLineDrop,
    /// 3D 三元轨迹 + 误差 + 垂线。
    Ternary3DLineErrorDrop,
    /// 3D 三元散点 + 误差 + 垂线。
    Ternary3DErrorDrop,
    /// K 线图。
    Candlestick,
    /// High-Low-Close。
    HighLowClose,
    /// Bullet 图。
    Bullet,
    /// 瀑布图。
    Waterfall,
    /// 桥梁图 / 带总值的瀑布图。
    Bridge,
    /// 堆叠桥梁图。
    StackedBridge,
    /// 水平桥形图。
    HorizontalBridge,
    /// 堆叠总计桥梁图。
    StackedTotalBridge,
    /// 水平堆叠桥梁图。
    HorizontalStackedBridge,
    /// 水平堆叠总计桥梁图。
    HorizontalStackedTotalBridge,
    /// 甘特图。
    Gantt,
    /// 浮动柱。
    FloatingColumn,
    /// 水平区间条。
    RangeBar,
    /// 柱状图。
    Column,
    /// 带标签柱状图。
    ColumnLabel,
    /// 带 Y 误差柱状图。
    ColumnErrorY,
    /// 水平柱状图。
    Bar,
    /// 水平柱状图 + 误差。
    BarError,
    /// 水平柱状图 + 折线组合。
    BarLine,
    /// 柱状图 + 折线组合。
    ColumnLine,
    /// 双 Y 轴折线图。
    DoubleY,
    /// 堆叠柱状图 + 折线。
    StackedColumnLine,
    /// 分组柱状图 + 折线。
    GroupedColumnLine,
    /// 区间图。
    Interval,
    /// 甘特图 + 进度。
    GanttProgress,
    /// 浮动柱状图 + 散点。
    FloatingColumnScatter,
    /// 浮动柱状图 + 折线。
    FloatingColumnLine,
    /// 浮动柱状图 + 散点 + 折线。
    FloatingColumnScatterLine,
    /// 浮动柱状图 + 误差棒。
    FloatingColumnError,
    /// 浮动柱状图 + 标签。
    FloatingColumnLabel,
    /// 分组条形图 + 折线。
    GroupedBarLine,
    /// 堆叠条形图 + 折线。
    StackedBarLine,
    /// 分组条形图 + 散点。
    GroupedBarScatter,
    /// 堆叠条形图 + 散点。
    StackedBarScatter,
    /// 分组柱状图 + 散点。
    GroupedColumnScatter,
    /// 堆叠柱状图 + 散点。
    StackedColumnScatter,
    /// 柱状图 + 散点。
    ColumnScatter,
    /// 条形图 + 散点。
    BarScatter,
    /// 柱状图 + 误差棒。
    ColumnError,
    /// 条形图 + 数据标签。
    BarLabel,
    /// 极坐标气泡图。
    PolarBubble,
    /// 雨云图。
    Raincloud,
    /// 分组雨云图。
    GroupedRaincloud,
    /// 3D 百分比堆叠柱状图。
    StackedBars3D100,
    /// 3D 堆叠面积图。
    StackedArea3D,
    /// 3D 百分比堆叠面积图。
    StackedArea3D100,
    /// 堆叠柱状图。
    StackedColumn,
    /// 百分比堆叠柱状图。
    StackedColumn100,
    /// 水平堆叠柱状图。
    StackedBar,
    /// 100% 水平堆叠柱状图。
    StackedBar100,
    /// 堆叠面积图。
    StackedArea,
    /// 百分比堆叠面积图。
    StackedArea100,
    /// 箱线图。
    BoxChart,
    /// 箱线图 + 散点。
    BoxScatter,
    /// 箱线图 + 均值。
    BoxMean,
    /// 箱线图 + 离群值。
    BoxOutliers,
    /// 箱线图 + 均值 + 离群值。
    BoxMeanOutliers,
    /// 分组箱线图。
    GroupedBox,
    /// 分组箱线图 + 均值。
    GroupedBoxMean,
    /// 分组箱线图 + 离群值。
    GroupedBoxOutliers,
    /// 分组箱线图 + 均值 + 离群值。
    GroupedBoxMeanOutliers,
    /// 分组箱线图 + 散点。
    GroupedBoxScatter,
    /// 分组箱线图 + 均值 + 散点。
    GroupedBoxMeanScatter,
    /// 分组箱线图 + 离群值 + 散点。
    GroupedBoxOutliersScatter,
    /// 分组箱线图 + 均值 + 离群值 + 散点。
    GroupedBoxMeanOutliersScatter,
    /// 分组箱线图 + 小提琴。
    GroupedBoxViolin,
    /// 分组箱线图 + 小提琴 + 散点。
    GroupedBoxViolinScatter,
    /// 分组箱线图 + 均值 + 小提琴。
    GroupedBoxMeanViolin,
    /// 分组箱线图 + 均值 + 小提琴 + 散点。
    GroupedBoxMeanViolinScatter,
    /// 分组箱线图 + 离群值 + 小提琴。
    GroupedBoxOutliersViolin,
    /// 分组箱线图 + 均值 + 离群值 + 小提琴。
    GroupedBoxMeanOutliersViolin,
    /// 分组箱线图 + 离群值 + 小提琴 + 散点。
    GroupedBoxOutliersViolinScatter,
    /// 分组箱线图 + 均值 + 离群值 + 小提琴 + 散点。
    GroupedBoxMeanOutliersViolinScatter,
    /// 箱线图 + 小提琴。
    BoxViolin,
    /// 箱线图 + 均值 + 小提琴。
    BoxMeanViolin,
    /// 箱线图 + 小提琴 + 散点。
    BoxViolinScatter,
    /// 箱线图 + 均值 + 小提琴 + 散点。
    BoxMeanViolinScatter,
    /// 箱线图 + 离群值 + 散点。
    BoxOutliersScatter,
    /// 箱线图 + 均值 + 离群值 + 散点。
    BoxMeanOutliersScatter,
    /// 箱线图 + 离群值 + 小提琴。
    BoxOutliersViolin,
    /// 箱线图 + 均值 + 离群值 + 小提琴。
    BoxMeanOutliersViolin,
    /// 箱线图 + 离群值 + 小提琴 + 散点。
    BoxOutliersViolinScatter,
    /// 箱线图 + 均值 + 离群值 + 小提琴 + 散点。
    BoxMeanOutliersViolinScatter,
    /// 正态概率图。
    ProbabilityPlot,
    /// 平行坐标图。
    Parallel,
    /// 行式折线图。
    RowLine,
    /// Andrews 曲线图。
    Andrews,
    /// 热力图。
    Heatmap,
    /// 带数值标签的热力图。
    HeatmapLabels,
    /// 极坐标热图。
    PolarHeatmap,
    /// 极坐标热图 + 等高线。
    PolarHeatmapContour,
    /// 极坐标热图 + 散点。
    PolarHeatmapScatter,
    /// 极坐标等高线。
    PolarContour,
    /// 极坐标等高线 + 散点。
    PolarContourScatter,
    /// XYZ 数据热图。
    HeatmapXYZ,
    /// XYZ 数据气泡矩阵。
    BubbleMatrixXYZ,
    /// XYZ 数据极坐标热图。
    PolarHeatmapXYZ,
    /// XYZ 数据风向玫瑰图。
    WindroseXYZ,
    /// 风向玫瑰图。
    Windrose,
    /// 堆叠直方图。
    StackedHistogram,
    /// 100% 堆叠直方图。
    StackedHistogram100,
    /// 气泡矩阵。
    BubbleMatrix,
    /// 彩色填充等高线。
    ContourColorFill,
    /// XYZ 数据等高线。
    ContourXYZ,
    /// 带等级标签的等高线。
    ContourLabels,
    /// 仅等高线。
    ContourLines,
    /// 等高线剖面。
    ContourProfile,
    /// 3D 彩色曲面。
    ColorMapSurface3D,
    /// 3D 彩色曲面 + 底面投影。
    ColorMapSurfaceContour,
    /// 3D 线框图。
    Wireframe3D,
    /// 3D 散点。
    Scatter3D,
    /// 3D 气泡。
    Bubble3D,
    /// 3D 气泡 + 垂线。
    Bubble3DDrop,
    /// 3D 气泡 + Z 误差。
    Bubble3DError,
    /// 3D 气泡 + Z 误差 + 垂线。
    Bubble3DErrorDrop,
    /// 3D 散点 + 垂线。
    Scatter3DDrop,
    /// 3D 散点 + Z 误差。
    Scatter3DError,
    /// 3D 散点 + Z 误差 + 垂线。
    Scatter3DErrorDrop,
    /// 3D 直方图。
    Histogram3D,
    /// 3D 折线。
    Line3D,
    /// 3D 折线 + 标记。
    Line3DSymbol,
    /// 3D 折线 + Z 误差。
    Line3DError,
    /// 3D 折线 + Z 误差 + 垂线。
    Line3DErrorDrop,
    /// 3D 折线 + 垂线。
    Line3DDrop,
    /// 3D 折线 + 标记 + Z 误差。
    Line3DSymbolError,
    /// 3D 折线 + 标记 + 垂线。
    Line3DSymbolDrop,
    /// 3D 折线 + 标记 + Z 误差 + 垂线。
    Line3DSymbolErrorDrop,
    /// 3D 柱状图。
    Bars3D,
    /// 3D 柱状图 + 误差。
    Bars3DError,
    /// 3D 柱状图 + 垂线。
    Bars3DDrop,
    /// 3D 柱状图 + 误差 + 垂线。
    Bars3DErrorDrop,
    /// 3D 柱形图。
    Column3D,
    /// 3D 柱形图 + 误差。
    Column3DError,
    /// 3D 柱形图 + 垂线。
    Column3DDrop,
    /// 3D 柱形图 + 误差 + 垂线。
    Column3DErrorDrop,
    /// 3D 堆叠柱形图。
    StackedBars3D,
    /// 3D 瀑布图。
    Waterfall3D,
    /// 3D 面积图。
    Area3D,
    /// 3D XYZ 浮动柱。
    FloatingBars3D,
    /// 3D 曲面（XYZ 数据）。
    SurfaceXYZ,
    /// 3D 堆叠热图。
    StackedHeatmap3D,
    /// 3D 堆叠曲面。
    StackedSurface3D,
    /// 3D 函数曲面。
    Function3D,
    /// 3D 参数曲面。
    Parametric3D,
    /// 3D 三元颜色映射曲面。
    Ternary3DSurface,
    /// 3D 三元颜色映射曲面 + 底面投影。
    Ternary3DSurfaceContour,
    /// 3D 向量图。
    Vector3D,
    /// 3D 缎带图。
    Ribbon3D,
    /// 3D 墙面图。
    Walls3D,
    /// 坐标域图像。
    PlotImage,
    /// 文本标注。
    Text,
    /// 多边形。
    Polygon,
    /// 到基线的面积图。
    Area,
    /// 两条曲线之间的填充。
    FilledArea,
    /// 直方图。
    Histogram,
    /// 直方图 + 正态分布。
    HistogramDistribution,
    /// 误差带。
    ErrorBand,
    /// 小提琴图。
    Violin,
    /// 蜂群图。
    Beeswarm,
    /// 帕累托图。
    Pareto,
    /// 累积分布图。
    Cdf,
    /// 对称性图。
    SymmetryPlot,
    /// 矩形树图。
    Treemap,
    /// 旭日图。
    Sunburst,
    /// 桑基图。
    Sankey,
    /// 风筝图。
    KiteDiagram,
    /// 网络图。
    Network,
    /// 弦图。
    Chord,
    /// Stiff 图。
    Stiff,
    /// 聚类图。
    ClusterPlot,
    /// 树状图。
    Dendrogram,
    /// 冲积图。
    Alluvial,
    /// 平行集合图。
    ParallelSets,
    /// Piper 三线图。
    Piper,
    /// Smith 圆图。
    SmithChart,
    /// Durov 图。
    Durov,
    /// 正态 Q-Q 图。
    QQPlot,
    /// 山脊图。
    Ridgeline,
    /// 密度点图。
    DensityDots,
    /// 饼图。
    Pie,
    /// 3D 饼图。
    Pie3D,
    /// 3D 环形图。
    Donut3D,
    /// 环形图。
    Doughnut,
    /// 水平参考线。
    HLine,
    /// 垂直参考线。
    VLine,
    /// 区间高亮。
    Span,
    /// 分组柱状图。
    GroupedColumn,
    /// 分组条形图。
    GroupedBar,
    /// 边缘刻度图。
    Rug,
}

impl GraphType {
    /// 全部已支持图型。
    pub const ALL: [Self; 244] = [
        Self::Line,
        Self::LineSymbol,
        Self::LineErrorY,
        Self::LineErrorX,
        Self::LineErrorXY,
        Self::HorizontalStep,
        Self::Spline,
        Self::VerticalStep,
        Self::Lollipop,
        Self::VerticalDropLine,
        Self::Scatter,
        Self::BinnedScatter,
        Self::ColorMappedScatter,
        Self::ScatterErrorY,
        Self::ScatterErrorX,
        Self::ScatterErrorXY,
        Self::Bubble,
        Self::BubbleErrorY,
        Self::BubbleErrorX,
        Self::BubbleErrorXY,
        Self::ColorMappedBubble,
        Self::Area,
        Self::FilledArea,
        Self::Column,
        Self::ColumnLabel,
        Self::ColumnErrorY,
        Self::Bar,
        Self::BarError,
        Self::BarLine,
        Self::ColumnLine,
        Self::DoubleY,
        Self::StackedColumnLine,
        Self::GroupedColumnLine,
        Self::Interval,
        Self::GanttProgress,
        Self::FloatingColumnScatter,
        Self::FloatingColumnLine,
        Self::FloatingColumnScatterLine,
        Self::FloatingColumnError,
        Self::FloatingColumnLabel,
        Self::GroupedBarLine,
        Self::StackedBarLine,
        Self::GroupedBarScatter,
        Self::StackedBarScatter,
        Self::GroupedColumnScatter,
        Self::StackedColumnScatter,
        Self::ColumnScatter,
        Self::BarScatter,
        Self::ColumnError,
        Self::BarLabel,
        Self::PolarBubble,
        Self::Raincloud,
        Self::GroupedRaincloud,
        Self::StackedBars3D100,
        Self::StackedArea3D,
        Self::StackedArea3D100,
        Self::StackedColumn,
        Self::StackedColumn100,
        Self::StackedBar,
        Self::StackedBar100,
        Self::StackedArea,
        Self::StackedArea100,
        Self::Pie,
        Self::Pie3D,
        Self::Donut3D,
        Self::Doughnut,
        Self::Histogram,
        Self::HistogramDistribution,
        Self::ErrorBand,
        Self::Violin,
        Self::Beeswarm,
        Self::Pareto,
        Self::Cdf,
        Self::SymmetryPlot,
        Self::Treemap,
        Self::Sunburst,
        Self::Sankey,
        Self::KiteDiagram,
        Self::Network,
        Self::Chord,
        Self::Stiff,
        Self::ClusterPlot,
        Self::Dendrogram,
        Self::Alluvial,
        Self::ParallelSets,
        Self::Piper,
        Self::SmithChart,
        Self::Durov,
        Self::QQPlot,
        Self::Ridgeline,
        Self::DensityDots,
        Self::BoxChart,
        Self::BoxScatter,
        Self::BoxMean,
        Self::BoxOutliers,
        Self::BoxMeanOutliers,
        Self::GroupedBox,
        Self::GroupedBoxMean,
        Self::GroupedBoxOutliers,
        Self::GroupedBoxMeanOutliers,
        Self::GroupedBoxScatter,
        Self::GroupedBoxMeanScatter,
        Self::GroupedBoxOutliersScatter,
        Self::GroupedBoxMeanOutliersScatter,
        Self::GroupedBoxViolin,
        Self::GroupedBoxViolinScatter,
        Self::GroupedBoxMeanViolin,
        Self::GroupedBoxMeanViolinScatter,
        Self::GroupedBoxOutliersViolin,
        Self::GroupedBoxMeanOutliersViolin,
        Self::GroupedBoxOutliersViolinScatter,
        Self::GroupedBoxMeanOutliersViolinScatter,
        Self::BoxViolin,
        Self::BoxMeanViolin,
        Self::BoxViolinScatter,
        Self::BoxMeanViolinScatter,
        Self::BoxOutliersScatter,
        Self::BoxMeanOutliersScatter,
        Self::BoxOutliersViolin,
        Self::BoxMeanOutliersViolin,
        Self::BoxOutliersViolinScatter,
        Self::BoxMeanOutliersViolinScatter,
        Self::ProbabilityPlot,
        Self::Parallel,
        Self::RowLine,
        Self::Andrews,
        Self::Heatmap,
        Self::HeatmapLabels,
        Self::PolarHeatmap,
        Self::PolarHeatmapContour,
        Self::PolarHeatmapScatter,
        Self::PolarContour,
        Self::PolarContourScatter,
        Self::HeatmapXYZ,
        Self::BubbleMatrixXYZ,
        Self::PolarHeatmapXYZ,
        Self::WindroseXYZ,
        Self::Windrose,
        Self::StackedHistogram,
        Self::StackedHistogram100,
        Self::BubbleMatrix,
        Self::ContourColorFill,
        Self::ContourXYZ,
        Self::ContourLabels,
        Self::ContourLines,
        Self::ContourProfile,
        Self::ColorMapSurface3D,
        Self::ColorMapSurfaceContour,
        Self::Wireframe3D,
        Self::Scatter3D,
        Self::Bubble3D,
        Self::Bubble3DDrop,
        Self::Bubble3DError,
        Self::Bubble3DErrorDrop,
        Self::Scatter3DDrop,
        Self::Scatter3DError,
        Self::Scatter3DErrorDrop,
        Self::Histogram3D,
        Self::Line3D,
        Self::Line3DSymbol,
        Self::Line3DError,
        Self::Line3DErrorDrop,
        Self::Line3DDrop,
        Self::Line3DSymbolError,
        Self::Line3DSymbolDrop,
        Self::Line3DSymbolErrorDrop,
        Self::Bars3D,
        Self::Bars3DError,
        Self::Bars3DDrop,
        Self::Bars3DErrorDrop,
        Self::Column3D,
        Self::Column3DError,
        Self::Column3DDrop,
        Self::Column3DErrorDrop,
        Self::StackedBars3D,
        Self::Waterfall3D,
        Self::Area3D,
        Self::FloatingBars3D,
        Self::SurfaceXYZ,
        Self::StackedHeatmap3D,
        Self::StackedSurface3D,
        Self::Function3D,
        Self::Parametric3D,
        Self::Ternary3DSurface,
        Self::Ternary3DSurfaceContour,
        Self::Vector3D,
        Self::Ribbon3D,
        Self::Walls3D,
        Self::Vector,
        Self::VectorAngle,
        Self::Radar,
        Self::RadarFilled,
        Self::RadarScatter,
        Self::RadarLine,
        Self::RadarFilledScatter,
        Self::RadarFilledLine,
        Self::Polar,
        Self::PolarScatter,
        Self::PolarSymbol,
        Self::PolarBar,
        Self::PolarBarLine,
        Self::PolarBarScatter,
        Self::PolarBarArea,
        Self::PolarBarLineScatter,
        Self::PolarBarAreaLine,
        Self::PolarBarAreaScatter,
        Self::PolarBarAreaLineScatter,
        Self::PolarArea,
        Self::PolarAreaSymbol,
        Self::PolarAreaLine,
        Self::PolarAreaLineSymbol,
        Self::PolarQuiver,
        Self::Ternary,
        Self::TernaryScatter,
        Self::Ternary3D,
        Self::Ternary3DLine,
        Self::Ternary3DError,
        Self::Ternary3DLineError,
        Self::Ternary3DDrop,
        Self::Ternary3DLineDrop,
        Self::Ternary3DLineErrorDrop,
        Self::Ternary3DErrorDrop,
        Self::Candlestick,
        Self::HighLowClose,
        Self::Bullet,
        Self::Waterfall,
        Self::Bridge,
        Self::StackedBridge,
        Self::HorizontalBridge,
        Self::StackedTotalBridge,
        Self::HorizontalStackedBridge,
        Self::HorizontalStackedTotalBridge,
        Self::Gantt,
        Self::FloatingColumn,
        Self::RangeBar,
        Self::PlotImage,
        Self::Polygon,
        Self::Text,
        Self::HLine,
        Self::VLine,
        Self::Span,
        Self::GroupedColumn,
        Self::GroupedBar,
        Self::Rug,
    ];

    /// 图型所在的分类。
    pub const fn category(self) -> GraphCategory {
        match self {
            Self::Line
            | Self::LineSymbol
            | Self::LineErrorY
            | Self::LineErrorX
            | Self::LineErrorXY
            | Self::HorizontalStep
            | Self::Spline
            | Self::VerticalStep
            | Self::Lollipop
            | Self::VerticalDropLine
            | Self::Scatter
            | Self::BinnedScatter
            | Self::ColorMappedScatter
            | Self::ScatterErrorY
            | Self::ScatterErrorX
            | Self::ScatterErrorXY
            | Self::Bubble
            | Self::BubbleErrorY
            | Self::BubbleErrorX
            | Self::BubbleErrorXY
            | Self::ColorMappedBubble
            | Self::ErrorBand
            | Self::Area
            | Self::FilledArea => GraphCategory::Basic2D,
            Self::Column
            | Self::ColumnLabel
            | Self::ColumnErrorY
            | Self::Bar
            | Self::BarError
            | Self::BarLine
            | Self::ColumnLine
            | Self::DoubleY
            | Self::StackedColumnLine
            | Self::GroupedColumnLine
            | Self::Interval
            | Self::GanttProgress
            | Self::FloatingColumnScatter
            | Self::FloatingColumnLine
            | Self::FloatingColumnScatterLine
            | Self::FloatingColumnError
            | Self::FloatingColumnLabel
            | Self::GroupedBarLine
            | Self::StackedBarLine
            | Self::GroupedBarScatter
            | Self::StackedBarScatter
            | Self::GroupedColumnScatter
            | Self::StackedColumnScatter
            | Self::ColumnScatter
            | Self::BarScatter
            | Self::ColumnError
            | Self::BarLabel
            | Self::PolarBubble
            | Self::Raincloud
            | Self::GroupedRaincloud
            | Self::StackedBars3D100
            | Self::StackedArea3D
            | Self::StackedArea3D100
            | Self::StackedColumn
            | Self::StackedColumn100
            | Self::StackedBar
            | Self::StackedBar100
            | Self::StackedArea
            | Self::StackedArea100
            | Self::Waterfall
            | Self::Bridge
            | Self::StackedBridge
            | Self::HorizontalBridge
            | Self::StackedTotalBridge
            | Self::HorizontalStackedBridge
            | Self::HorizontalStackedTotalBridge
            | Self::FloatingColumn
            | Self::RangeBar
            | Self::GroupedColumn
            | Self::GroupedBar
            | Self::Pie
            | Self::Pie3D
            | Self::Donut3D
            | Self::Doughnut => GraphCategory::BarPieArea,
            Self::Histogram
            | Self::HistogramDistribution
            | Self::Violin
            | Self::Beeswarm
            | Self::Pareto
            | Self::Cdf
            | Self::SymmetryPlot
            | Self::Treemap
            | Self::Sunburst
            | Self::Sankey
            | Self::KiteDiagram
            | Self::Network
            | Self::Chord
            | Self::Stiff
            | Self::ClusterPlot
            | Self::Dendrogram
            | Self::Alluvial
            | Self::ParallelSets
            | Self::Piper
            | Self::SmithChart
            | Self::Durov
            | Self::QQPlot
            | Self::Ridgeline
            | Self::DensityDots
            | Self::BoxChart
            | Self::BoxScatter
            | Self::BoxMean
            | Self::BoxOutliers
            | Self::BoxMeanOutliers
            | Self::GroupedBox
            | Self::GroupedBoxMean
            | Self::GroupedBoxOutliers
            | Self::GroupedBoxMeanOutliers
            | Self::GroupedBoxScatter
            | Self::GroupedBoxMeanScatter
            | Self::GroupedBoxOutliersScatter
            | Self::GroupedBoxMeanOutliersScatter
            | Self::GroupedBoxViolin
            | Self::GroupedBoxViolinScatter
            | Self::GroupedBoxMeanViolin
            | Self::GroupedBoxMeanViolinScatter
            | Self::GroupedBoxOutliersViolin
            | Self::GroupedBoxMeanOutliersViolin
            | Self::GroupedBoxOutliersViolinScatter
            | Self::GroupedBoxMeanOutliersViolinScatter
            | Self::BoxViolin
            | Self::BoxMeanViolin
            | Self::BoxViolinScatter
            | Self::BoxMeanViolinScatter
            | Self::BoxOutliersScatter
            | Self::BoxMeanOutliersScatter
            | Self::BoxOutliersViolin
            | Self::BoxMeanOutliersViolin
            | Self::BoxOutliersViolinScatter
            | Self::BoxMeanOutliersViolinScatter
            | Self::ProbabilityPlot
            | Self::Parallel
            | Self::RowLine
            | Self::Andrews
            | Self::Heatmap
            | Self::HeatmapLabels
            | Self::PolarHeatmap
            | Self::PolarHeatmapContour
            | Self::PolarHeatmapScatter
            | Self::PolarContour
            | Self::PolarContourScatter
            | Self::HeatmapXYZ
            | Self::BubbleMatrixXYZ
            | Self::PolarHeatmapXYZ
            | Self::WindroseXYZ
            | Self::Windrose
            | Self::StackedHistogram
            | Self::StackedHistogram100
            | Self::BubbleMatrix => GraphCategory::Statistical,
            Self::ContourColorFill
            | Self::ContourXYZ
            | Self::ContourLabels
            | Self::ContourLines
            | Self::ContourProfile => GraphCategory::Contour,
            Self::ColorMapSurface3D
            | Self::ColorMapSurfaceContour
            | Self::Wireframe3D
            | Self::Scatter3D
            | Self::Bubble3D
            | Self::Bubble3DDrop
            | Self::Bubble3DError
            | Self::Bubble3DErrorDrop
            | Self::Scatter3DDrop
            | Self::Scatter3DError
            | Self::Scatter3DErrorDrop
            | Self::Histogram3D
            | Self::Line3D
            | Self::Line3DSymbol
            | Self::Line3DError
            | Self::Line3DErrorDrop
            | Self::Line3DDrop
            | Self::Line3DSymbolError
            | Self::Line3DSymbolDrop
            | Self::Line3DSymbolErrorDrop
            | Self::Bars3D
            | Self::Bars3DError
            | Self::Bars3DDrop
            | Self::Bars3DErrorDrop
            | Self::Column3D
            | Self::Column3DError
            | Self::Column3DDrop
            | Self::Column3DErrorDrop
            | Self::StackedBars3D
            | Self::Waterfall3D
            | Self::Area3D
            | Self::FloatingBars3D => GraphCategory::ThreeD,
            Self::SurfaceXYZ => GraphCategory::ThreeD,
            Self::StackedHeatmap3D => GraphCategory::ThreeD,
            Self::StackedSurface3D => GraphCategory::ThreeD,
            Self::Function3D => GraphCategory::ThreeD,
            Self::Parametric3D => GraphCategory::ThreeD,
            Self::Ternary3DSurface => GraphCategory::ThreeD,
            Self::Ternary3DSurfaceContour => GraphCategory::ThreeD,
            Self::Vector3D => GraphCategory::ThreeD,
            Self::Ribbon3D => GraphCategory::ThreeD,
            Self::Walls3D => GraphCategory::ThreeD,
            Self::Vector
            | Self::VectorAngle
            | Self::Radar
            | Self::RadarFilled
            | Self::RadarScatter
            | Self::RadarLine
            | Self::RadarFilledScatter
            | Self::RadarFilledLine
            | Self::Polar
            | Self::PolarScatter
            | Self::PolarSymbol
            | Self::PolarBar
            | Self::PolarBarLine
            | Self::PolarBarScatter
            | Self::PolarBarArea
            | Self::PolarBarLineScatter
            | Self::PolarBarAreaLine
            | Self::PolarBarAreaScatter
            | Self::PolarBarAreaLineScatter
            | Self::PolarArea
            | Self::PolarAreaSymbol
            | Self::PolarAreaLine
            | Self::PolarAreaLineSymbol
            | Self::PolarQuiver
            | Self::Ternary
            | Self::TernaryScatter
            | Self::Ternary3D
            | Self::Ternary3DLine
            | Self::Ternary3DError
            | Self::Ternary3DLineError
            | Self::Ternary3DDrop
            | Self::Ternary3DLineDrop
            | Self::Ternary3DLineErrorDrop
            | Self::Ternary3DErrorDrop
            | Self::Candlestick
            | Self::HighLowClose
            | Self::Bullet
            | Self::Gantt
            | Self::PlotImage
            | Self::Polygon => GraphCategory::Specialized,
            Self::Text | Self::HLine | Self::VLine | Self::Span => GraphCategory::Annotation,
            Self::Rug => GraphCategory::Specialized,
        }
    }

    /// 与 Origin 菜单相似的显示名称。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::LineSymbol => "Line + Symbol",
            Self::LineErrorY => "Line + Y Error",
            Self::LineErrorX => "Line + X Error",
            Self::LineErrorXY => "Line + XY Error",
            Self::HorizontalStep => "Horizontal Step",
            Self::Spline => "Spline",
            Self::VerticalStep => "Vertical Step",
            Self::Lollipop => "Lollipop",
            Self::VerticalDropLine => "Vertical Drop Line",
            Self::Scatter => "Scatter",
            Self::BinnedScatter => "Binned Scatter",
            Self::ColorMappedScatter => "Color Mapped Scatter",
            Self::ScatterErrorY => "Scatter + Y Error",
            Self::ScatterErrorX => "Scatter + X Error",
            Self::ScatterErrorXY => "Scatter + XY Error",
            Self::Bubble => "Bubble",
            Self::BubbleErrorY => "Bubble + Y Error",
            Self::BubbleErrorX => "Bubble + X Error",
            Self::BubbleErrorXY => "Bubble + XY Error",
            Self::ColorMappedBubble => "Bubble + Color Mapped",
            Self::Vector => "Vector",
            Self::VectorAngle => "Vector XYAM",
            Self::Radar => "Radar",
            Self::RadarFilled => "Radar Filled",
            Self::RadarScatter => "Radar Scatter",
            Self::RadarLine => "Radar Line",
            Self::RadarFilledScatter => "Radar Filled Scatter",
            Self::RadarFilledLine => "Radar Filled Line",
            Self::Polar => "Polar",
            Self::PolarScatter => "Polar Scatter",
            Self::PolarSymbol => "Polar Line + Symbol",
            Self::PolarBar => "Polar Bar",
            Self::PolarBarLine => "Polar Bar + Line",
            Self::PolarBarScatter => "Polar Bar + Scatter",
            Self::PolarBarArea => "Polar Bar + Area",
            Self::PolarBarLineScatter => "Polar Bar + Line + Scatter",
            Self::PolarBarAreaLine => "Polar Bar + Area + Line",
            Self::PolarBarAreaScatter => "Polar Bar + Area + Scatter",
            Self::PolarBarAreaLineScatter => "Polar Bar + Area + Line + Scatter",
            Self::PolarArea => "Polar Area",
            Self::PolarAreaSymbol => "Polar Area + Symbol",
            Self::PolarAreaLine => "Polar Area + Line",
            Self::PolarAreaLineSymbol => "Polar Area + Line + Symbol",
            Self::PolarQuiver => "Polar Quiver",
            Self::Ternary => "Ternary",
            Self::TernaryScatter => "Ternary Scatter",
            Self::Ternary3D => "3D Ternary Scatter",
            Self::Ternary3DLine => "3D Ternary Trajectory",
            Self::Ternary3DError => "3D Ternary Scatter + Error",
            Self::Ternary3DLineError => "3D Ternary Trajectory + Error",
            Self::Ternary3DDrop => "3D Ternary Scatter + Drop Lines",
            Self::Ternary3DLineDrop => "3D Ternary Trajectory + Drop Lines",
            Self::Ternary3DLineErrorDrop => "3D Ternary Trajectory + Error + Drop",
            Self::Ternary3DErrorDrop => "3D Ternary Scatter + Error + Drop",
            Self::Candlestick => "Candlestick",
            Self::HighLowClose => "High-Low-Close",
            Self::Bullet => "Bullet",
            Self::Waterfall => "Waterfall",
            Self::Bridge => "Bridge",
            Self::StackedBridge => "Stacked Bridge",
            Self::HorizontalBridge => "Horizontal Bridge",
            Self::StackedTotalBridge => "Stacked Total Bridge",
            Self::HorizontalStackedBridge => "Horizontal Stacked Bridge",
            Self::HorizontalStackedTotalBridge => "Horizontal Stacked Total Bridge",
            Self::Gantt => "Gantt",
            Self::FloatingColumn => "Floating Column",
            Self::RangeBar => "Range Bar",
            Self::Column => "Column",
            Self::ColumnLabel => "Column + Label",
            Self::ColumnErrorY => "Column + Y Error",
            Self::Bar => "Bar",
            Self::BarError => "Bar + Error",
            Self::BarLine => "Bar + Line",
            Self::ColumnLine => "Column + Line",
            Self::DoubleY => "Double-Y",
            Self::StackedColumnLine => "Stacked Column + Line",
            Self::GroupedColumnLine => "Grouped Column + Line",
            Self::Interval => "Interval",
            Self::GanttProgress => "Gantt + Progress",
            Self::FloatingColumnScatter => "Floating Column + Scatter",
            Self::FloatingColumnLine => "Floating Column + Line",
            Self::FloatingColumnScatterLine => "Floating Column + Scatter + Line",
            Self::FloatingColumnError => "Floating Column + Error",
            Self::FloatingColumnLabel => "Floating Column + Label",
            Self::GroupedBarLine => "Grouped Bar + Line",
            Self::StackedBarLine => "Stacked Bar + Line",
            Self::GroupedBarScatter => "Grouped Bar + Scatter",
            Self::StackedBarScatter => "Stacked Bar + Scatter",
            Self::GroupedColumnScatter => "Grouped Column + Scatter",
            Self::StackedColumnScatter => "Stacked Column + Scatter",
            Self::ColumnScatter => "Column + Scatter",
            Self::BarScatter => "Bar + Scatter",
            Self::ColumnError => "Column + Error",
            Self::BarLabel => "Bar + Label",
            Self::PolarBubble => "Polar Bubble",
            Self::Raincloud => "Raincloud",
            Self::GroupedRaincloud => "Grouped Raincloud",
            Self::StackedBars3D100 => "100% Stacked 3D Bars",
            Self::StackedArea3D => "3D Stacked Area",
            Self::StackedArea3D100 => "100% Stacked 3D Area",
            Self::StackedColumn => "Stacked Column",
            Self::StackedColumn100 => "100% Stacked Column",
            Self::StackedBar => "Stacked Bar",
            Self::StackedBar100 => "Stacked Bar 100%",
            Self::StackedArea => "Stacked Area",
            Self::StackedArea100 => "100% Stacked Area",
            Self::BoxChart => "Box Chart",
            Self::BoxScatter => "Box Chart + Scatter",
            Self::BoxMean => "Box Chart + Mean",
            Self::BoxOutliers => "Box Chart + Outliers",
            Self::BoxMeanOutliers => "Box Chart + Mean + Outliers",
            Self::GroupedBox => "Grouped Box",
            Self::GroupedBoxMean => "Grouped Box + Mean",
            Self::GroupedBoxOutliers => "Grouped Box + Outliers",
            Self::GroupedBoxMeanOutliers => "Grouped Box + Mean + Outliers",
            Self::GroupedBoxScatter => "Grouped Box + Scatter",
            Self::GroupedBoxMeanScatter => "Grouped Box + Mean + Scatter",
            Self::GroupedBoxOutliersScatter => "Grouped Box + Outliers + Scatter",
            Self::GroupedBoxMeanOutliersScatter => "Grouped Box + Mean + Outliers + Scatter",
            Self::GroupedBoxViolin => "Grouped Box + Violin",
            Self::GroupedBoxViolinScatter => "Grouped Box + Violin + Scatter",
            Self::GroupedBoxMeanViolin => "Grouped Box + Mean + Violin",
            Self::GroupedBoxMeanViolinScatter => "Grouped Box + Mean + Violin + Scatter",
            Self::GroupedBoxOutliersViolin => "Grouped Box + Outliers + Violin",
            Self::GroupedBoxMeanOutliersViolin => "Grouped Box + Mean + Outliers + Violin",
            Self::GroupedBoxOutliersViolinScatter => "Grouped Box + Outliers + Violin + Scatter",
            Self::GroupedBoxMeanOutliersViolinScatter => {
                "Grouped Box + Mean + Outliers + Violin + Scatter"
            }
            Self::BoxViolin => "Box Chart + Violin",
            Self::BoxMeanViolin => "Box Chart + Mean + Violin",
            Self::BoxViolinScatter => "Box Chart + Violin + Scatter",
            Self::BoxMeanViolinScatter => "Box Chart + Mean + Violin + Scatter",
            Self::BoxOutliersScatter => "Box Chart + Outliers + Scatter",
            Self::BoxMeanOutliersScatter => "Box Chart + Mean + Outliers + Scatter",
            Self::BoxOutliersViolin => "Box Chart + Outliers + Violin",
            Self::BoxMeanOutliersViolin => "Box Chart + Mean + Outliers + Violin",
            Self::BoxOutliersViolinScatter => "Box Chart + Outliers + Violin + Scatter",
            Self::BoxMeanOutliersViolinScatter => "Box Chart + Mean + Outliers + Violin + Scatter",
            Self::ProbabilityPlot => "Probability Plot",
            Self::Parallel => "Parallel Coordinates",
            Self::RowLine => "Row-wise Line Series",
            Self::Andrews => "Andrews Plot",
            Self::Heatmap => "Heatmap",
            Self::HeatmapLabels => "Heatmap + Labels",
            Self::PolarHeatmap => "Polar Heatmap",
            Self::PolarHeatmapContour => "Polar Heatmap + Contour",
            Self::PolarHeatmapScatter => "Polar Heatmap + Scatter",
            Self::PolarContour => "Polar Contour",
            Self::PolarContourScatter => "Polar Contour + Scatter",
            Self::HeatmapXYZ => "Heatmap from XYZ",
            Self::BubbleMatrixXYZ => "Bubble Matrix from XYZ",
            Self::PolarHeatmapXYZ => "Polar Heatmap from XYZ",
            Self::WindroseXYZ => "Windrose from XYZ",
            Self::Windrose => "Windrose",
            Self::StackedHistogram => "Stacked Histogram",
            Self::StackedHistogram100 => "Stacked Histogram 100%",
            Self::BubbleMatrix => "Bubble Matrix",
            Self::ContourColorFill => "Contour - Color Fill",
            Self::ContourXYZ => "Contour from XYZ",
            Self::ContourLabels => "Contour - Labels",
            Self::ContourLines => "Contour - Lines",
            Self::ContourProfile => "Contour - Profile",
            Self::ColorMapSurface3D => "3D Color Map Surface",
            Self::ColorMapSurfaceContour => "3D Color Map Surface + Contour",
            Self::Wireframe3D => "3D Wire Frame",
            Self::Scatter3D => "3D Scatter",
            Self::Bubble3D => "3D Bubble",
            Self::Bubble3DDrop => "3D Bubble + Drop Lines",
            Self::Bubble3DError => "3D Bubble + Error",
            Self::Bubble3DErrorDrop => "3D Bubble + Error + Drop Lines",
            Self::Scatter3DDrop => "3D Scatter + Drop Lines",
            Self::Scatter3DError => "3D Scatter + Error",
            Self::Scatter3DErrorDrop => "3D Scatter + Error + Drop Lines",
            Self::Histogram3D => "3D Histogram",
            Self::Line3D => "3D Line",
            Self::Line3DSymbol => "3D Line + Symbol",
            Self::Line3DError => "3D Line + Error",
            Self::Line3DErrorDrop => "3D Line + Error + Drop Lines",
            Self::Line3DDrop => "3D Line + Drop Lines",
            Self::Line3DSymbolError => "3D Line + Symbol + Error",
            Self::Line3DSymbolDrop => "3D Line + Symbol + Drop Lines",
            Self::Line3DSymbolErrorDrop => "3D Line + Symbol + Error + Drop Lines",
            Self::Bars3D => "3D Bars",
            Self::Bars3DError => "3D Bars + Error",
            Self::Bars3DDrop => "3D Bars + Drop Lines",
            Self::Bars3DErrorDrop => "3D Bars + Error + Drop Lines",
            Self::Column3D => "3D Column",
            Self::Column3DError => "3D Column + Error",
            Self::Column3DDrop => "3D Column + Drop Lines",
            Self::Column3DErrorDrop => "3D Column + Error + Drop Lines",
            Self::StackedBars3D => "3D Stacked Column",
            Self::Waterfall3D => "3D Waterfall",
            Self::Area3D => "3D Area",
            Self::FloatingBars3D => "3D XYZ Floating Bar",
            Self::SurfaceXYZ => "3D Surface from XYZ",
            Self::StackedHeatmap3D => "3D Stacked Heatmap",
            Self::StackedSurface3D => "3D Stacked Surface",
            Self::Function3D => "3D Function",
            Self::Parametric3D => "3D Parametric Function",
            Self::Ternary3DSurface => "3D Ternary Colormap Surface",
            Self::Ternary3DSurfaceContour => "3D Ternary Surface + Contour",
            Self::Vector3D => "3D Vector",
            Self::Ribbon3D => "3D Ribbons",
            Self::Walls3D => "3D Walls",
            Self::PlotImage => "PlotImage",
            Self::Text => "Text",
            Self::Polygon => "Polygon",
            Self::Area => "Area",
            Self::FilledArea => "FilledArea",
            Self::Histogram => "Histogram",
            Self::HistogramDistribution => "Histogram + Distribution",
            Self::ErrorBand => "Error Band",
            Self::Violin => "Violin",
            Self::Beeswarm => "Beeswarm",
            Self::Pareto => "Pareto",
            Self::Cdf => "CDF",
            Self::SymmetryPlot => "Symmetry Plot",
            Self::Treemap => "Treemap",
            Self::Sunburst => "Sunburst",
            Self::Sankey => "Sankey",
            Self::KiteDiagram => "Kite Diagram",
            Self::Network => "Network",
            Self::Chord => "Chord",
            Self::Stiff => "Stiff",
            Self::ClusterPlot => "Cluster Plot",
            Self::Dendrogram => "Dendrogram",
            Self::Alluvial => "Alluvial",
            Self::ParallelSets => "Parallel Sets",
            Self::Piper => "Piper",
            Self::SmithChart => "Smith Chart",
            Self::Durov => "Durov",
            Self::QQPlot => "Q-Q Plot",
            Self::Ridgeline => "Ridgeline",
            Self::DensityDots => "Density Dots",
            Self::Pie => "Pie",
            Self::Pie3D => "3D Pie",
            Self::Donut3D => "3D Doughnut",
            Self::Doughnut => "Doughnut",
            Self::HLine => "HLine",
            Self::VLine => "VLine",
            Self::Span => "Span",
            Self::GroupedColumn => "Grouped Column",
            Self::GroupedBar => "Grouped Bar",
            Self::Rug => "Rug",
        }
    }

    /// 说明文字。
    pub const fn description(self) -> &'static str {
        match self {
            Self::Line => "折线 / 时间序列",
            Self::LineSymbol => "折线并显示数据点",
            Self::LineErrorY => "折线 + Y 误差",
            Self::LineErrorX => "折线 + X 误差",
            Self::LineErrorXY => "折线 + XY 误差",
            Self::HorizontalStep => "水平阶梯折线",
            Self::Spline => "样条插值折线",
            Self::VerticalStep => "垂直阶梯折线",
            Self::Lollipop => "基线上的圆点和线",
            Self::VerticalDropLine => "垂直垂线",
            Self::Scatter => "散点图",
            Self::BinnedScatter => "分箱散点图",
            Self::ColorMappedScatter => "按第三列颜色映射的散点",
            Self::ScatterErrorY => "带 Y 误差条的散点",
            Self::ScatterErrorX => "带 X 误差条的散点",
            Self::ScatterErrorXY => "带 X/Y 双向误差条的散点",
            Self::Bubble => "按数据半径变化的气泡图",
            Self::BubbleErrorY => "气泡 + Y 误差",
            Self::BubbleErrorX => "气泡 + X 误差",
            Self::BubbleErrorXY => "气泡 + XY 误差",
            Self::ColorMappedBubble => "按第三列颜色映射的气泡图",
            Self::Vector => "起点 / 终点向量",
            Self::VectorAngle => "起点 + 角度 / 长度向量",
            Self::Radar => "多轴雷达图 / Spider Plot",
            Self::RadarFilled => "填充多系列雷达图",
            Self::RadarScatter => "雷达散点图",
            Self::RadarLine => "雷达折线图",
            Self::RadarFilledScatter => "填充雷达散点图",
            Self::RadarFilledLine => "填充雷达折线图",
            Self::Polar => "极坐标折线 r(theta)",
            Self::PolarScatter => "极坐标散点",
            Self::PolarSymbol => "极坐标折线 + 标记",
            Self::PolarBar => "极坐标柱状图",
            Self::PolarBarLine => "极坐标柱状图 + 折线",
            Self::PolarBarScatter => "极坐标柱状图 + 散点",
            Self::PolarBarArea => "极坐标柱状图 + 面积",
            Self::PolarBarLineScatter => "极坐标柱状图 + 折线 + 散点",
            Self::PolarBarAreaLine => "极坐标柱状图 + 面积 + 折线",
            Self::PolarBarAreaScatter => "极坐标柱状图 + 面积 + 散点",
            Self::PolarBarAreaLineScatter => "极坐标柱状图 + 面积 + 折线 + 散点",
            Self::PolarArea => "极坐标面积图",
            Self::PolarAreaSymbol => "极坐标面积图 + 标记",
            Self::PolarAreaLine => "极坐标面积图 + 折线",
            Self::PolarAreaLineSymbol => "极坐标面积图 + 折线 + 标记",
            Self::PolarQuiver => "极坐标矢量图",
            Self::Ternary => "三元图",
            Self::TernaryScatter => "三元散点",
            Self::Ternary3D => "3D 三元散点",
            Self::Ternary3DLine => "3D 三元轨迹",
            Self::Ternary3DError => "3D 三元散点 + Z 误差",
            Self::Ternary3DLineError => "3D 三元轨迹 + Z 误差",
            Self::Ternary3DDrop => "3D 三元散点 + 垂线",
            Self::Ternary3DLineDrop => "3D 三元轨迹 + 垂线",
            Self::Ternary3DLineErrorDrop => "3D 三元轨迹 + 误差 + 垂线",
            Self::Ternary3DErrorDrop => "3D 三元散点 + 误差 + 垂线",
            Self::Candlestick => "OHLC / K 线图",
            Self::HighLowClose => "高-低-收盘图",
            Self::Bullet => "目标值和区间 Bullet 图",
            Self::Waterfall => "带累计基线的瀑布图",
            Self::Bridge => "带总值的桥梁图",
            Self::StackedBridge => "多系列堆叠桥梁图",
            Self::HorizontalBridge => "水平桥梁图",
            Self::StackedTotalBridge => "堆叠总计桥梁图",
            Self::HorizontalStackedBridge => "水平堆叠桥梁图",
            Self::HorizontalStackedTotalBridge => "水平堆叠总计桥梁图",
            Self::Gantt => "任务条时间线",
            Self::FloatingColumn => "从下限到上限的浮动柱",
            Self::RangeBar => "水平区间条",
            Self::Column => "垂直柱状图",
            Self::ColumnLabel => "柱顶带标签的柱状图",
            Self::ColumnErrorY => "带 Y 误差条的柱状图",
            Self::Bar => "水平柱状图",
            Self::BarError => "带误差水平柱状图",
            Self::BarLine => "水平柱状图叠加折线",
            Self::ColumnLine => "柱状图叠加折线",
            Self::DoubleY => "双 Y 轴折线图",
            Self::StackedColumnLine => "堆叠柱状图叠加折线",
            Self::GroupedColumnLine => "分组柱状图叠加折线",
            Self::Interval => "区间图",
            Self::GanttProgress => "甘特图 + 进度",
            Self::FloatingColumnScatter => "浮动柱状图叠加散点",
            Self::FloatingColumnLine => "浮动柱状图叠加折线",
            Self::FloatingColumnScatterLine => "浮动柱状图叠加散点与折线",
            Self::FloatingColumnError => "浮动柱状图叠加误差棒",
            Self::FloatingColumnLabel => "浮动柱状图叠加标签",
            Self::GroupedBarLine => "分组条形图叠加折线",
            Self::StackedBarLine => "堆叠条形图叠加折线",
            Self::GroupedBarScatter => "分组条形图叠加散点",
            Self::StackedBarScatter => "堆叠条形图叠加散点",
            Self::GroupedColumnScatter => "分组柱状图叠加散点",
            Self::StackedColumnScatter => "堆叠柱状图叠加散点",
            Self::ColumnScatter => "柱状图叠加散点",
            Self::BarScatter => "条形图叠加散点",
            Self::ColumnError => "柱状图叠加误差棒",
            Self::BarLabel => "条形图叠加数据标签",
            Self::PolarBubble => "极坐标气泡图",
            Self::Raincloud => "雨云图",
            Self::GroupedRaincloud => "分组雨云图",
            Self::StackedBars3D100 => "100% 堆叠 3D 柱状图",
            Self::StackedArea3D => "3D 堆叠面积图",
            Self::StackedArea3D100 => "100% 堆叠 3D 面积图",
            Self::StackedColumn => "多系列堆叠柱状图",
            Self::StackedColumn100 => "百分比堆叠柱状图",
            Self::StackedBar => "水平堆叠柱状图",
            Self::StackedBar100 => "100% 水平堆叠柱状图",
            Self::StackedArea => "多系列堆叠面积图",
            Self::StackedArea100 => "百分比堆叠面积图",
            Self::BoxChart => "箱体、中位数、上下须",
            Self::BoxScatter => "箱线图叠加散点",
            Self::BoxMean => "箱线图叠加均值",
            Self::BoxOutliers => "箱线图叠加离群值",
            Self::BoxMeanOutliers => "箱线图叠加均值与离群值",
            Self::GroupedBox => "多系列分组箱线图",
            Self::GroupedBoxMean => "分组箱线图 + 均值",
            Self::GroupedBoxOutliers => "分组箱线图 + 离群值",
            Self::GroupedBoxMeanOutliers => "分组箱线图 + 均值 + 离群值",
            Self::GroupedBoxScatter => "分组箱线图 + 散点",
            Self::GroupedBoxMeanScatter => "分组箱线图 + 均值 + 散点",
            Self::GroupedBoxOutliersScatter => "分组箱线图 + 离群值 + 散点",
            Self::GroupedBoxMeanOutliersScatter => "分组箱线图 + 均值 + 离群值 + 散点",
            Self::GroupedBoxViolin => "分组箱线图 + 小提琴",
            Self::GroupedBoxViolinScatter => "分组箱线图 + 小提琴 + 散点",
            Self::GroupedBoxMeanViolin => "分组箱线图 + 均值 + 小提琴",
            Self::GroupedBoxMeanViolinScatter => "分组箱线图 + 均值 + 小提琴 + 散点",
            Self::GroupedBoxOutliersViolin => "分组箱线图 + 离群值 + 小提琴",
            Self::GroupedBoxMeanOutliersViolin => "分组箱线图 + 均值 + 离群值 + 小提琴",
            Self::GroupedBoxOutliersViolinScatter => "分组箱线图 + 离群值 + 小提琴 + 散点",
            Self::GroupedBoxMeanOutliersViolinScatter => {
                "分组箱线图 + 均值 + 离群值 + 小提琴 + 散点"
            }
            Self::BoxViolin => "箱线图叠加小提琴",
            Self::BoxMeanViolin => "箱线图叠加均值与小提琴",
            Self::BoxViolinScatter => "箱线图叠加小提琴与散点",
            Self::BoxMeanViolinScatter => "箱线图叠加均值、小提琴与散点",
            Self::BoxOutliersScatter => "箱线图叠加离群值与散点",
            Self::BoxMeanOutliersScatter => "箱线图叠加均值、离群值与散点",
            Self::BoxOutliersViolin => "箱线图叠加离群值与小提琴",
            Self::BoxMeanOutliersViolin => "箱线图叠加均值、离群值与小提琴",
            Self::BoxOutliersViolinScatter => "箱线图叠加离群值、小提琴与散点",
            Self::BoxMeanOutliersViolinScatter => "箱线图叠加均值、离群值、小提琴与散点",
            Self::ProbabilityPlot => "正态概率图",
            Self::Parallel => "平行坐标图",
            Self::RowLine => "行式折线图",
            Self::Andrews => "Andrews 曲线图",
            Self::Heatmap => "矩阵热力图",
            Self::HeatmapLabels => "带数值标签的热力图",
            Self::PolarHeatmap => "极坐标热图",
            Self::PolarHeatmapContour => "极坐标热图 + 等高线",
            Self::PolarHeatmapScatter => "极坐标热图 + 散点",
            Self::PolarContour => "极坐标等高线",
            Self::PolarContourScatter => "极坐标等高线 + 散点",
            Self::HeatmapXYZ => "XYZ 数据热图",
            Self::BubbleMatrixXYZ => "XYZ 数据气泡矩阵",
            Self::PolarHeatmapXYZ => "XYZ 数据极坐标热图",
            Self::WindroseXYZ => "XYZ 数据风向玫瑰图",
            Self::Windrose => "风向玫瑰图",
            Self::StackedHistogram => "堆叠直方图",
            Self::StackedHistogram100 => "100% 堆叠直方图",
            Self::BubbleMatrix => "矩阵气泡图",
            Self::ContourColorFill => "矩阵等高线彩色填充",
            Self::ContourXYZ => "XYZ 数据等高线",
            Self::ContourLabels => "带等级标签的等高线",
            Self::ContourLines => "仅等高线，不填充",
            Self::ContourProfile => "沿矩阵行的剖面线",
            Self::ColorMapSurface3D => "3D 颜色映射曲面",
            Self::ColorMapSurfaceContour => "3D 颜色映射曲面 + 底面投影",
            Self::Wireframe3D => "3D 线框曲面",
            Self::Scatter3D => "3D 散点图",
            Self::Bubble3D => "3D 气泡图",
            Self::Bubble3DDrop => "3D 气泡 + 垂直投影线",
            Self::Bubble3DError => "3D 气泡 + Z 误差条",
            Self::Bubble3DErrorDrop => "3D 气泡 + Z 误差条 + 垂直投影线",
            Self::Scatter3DDrop => "3D 散点 + 垂直投影线",
            Self::Scatter3DError => "3D 散点 + Z 误差条",
            Self::Scatter3DErrorDrop => "3D 散点 + Z 误差条 + 垂直投影线",
            Self::Histogram3D => "3D 直方图",
            Self::Line3D => "3D 折线图",
            Self::Line3DSymbol => "3D 折线图 + 数据点",
            Self::Line3DError => "3D 折线 + Z 误差条",
            Self::Line3DErrorDrop => "3D 折线 + Z 误差条 + 垂直投影线",
            Self::Line3DDrop => "3D 折线 + 垂直投影线",
            Self::Line3DSymbolError => "3D 折线 + 数据点 + Z 误差条",
            Self::Line3DSymbolDrop => "3D 折线 + 数据点 + 垂直投影线",
            Self::Line3DSymbolErrorDrop => "3D 折线 + 数据点 + Z 误差条 + 垂直投影线",
            Self::Bars3D => "3D 柱状图",
            Self::Bars3DError => "3D 柱状图 + 误差",
            Self::Bars3DDrop => "3D 柱状图 + 垂直投影线",
            Self::Bars3DErrorDrop => "3D 柱状图 + 误差 + 垂直投影线",
            Self::Column3D => "3D 柱形图",
            Self::Column3DError => "3D 柱形图 + 误差",
            Self::Column3DDrop => "3D 柱形图 + 垂直投影线",
            Self::Column3DErrorDrop => "3D 柱形图 + 误差 + 垂直投影线",
            Self::StackedBars3D => "3D 堆叠柱形图",
            Self::Waterfall3D => "3D 瀑布图",
            Self::Area3D => "3D 面积图",
            Self::FloatingBars3D => "3D XYZ 浮动柱",
            Self::SurfaceXYZ => "3D 曲面（XYZ 数据）",
            Self::StackedHeatmap3D => "3D 堆叠热图",
            Self::StackedSurface3D => "3D 堆叠曲面",
            Self::Function3D => "3D 函数曲面",
            Self::Parametric3D => "3D 参数曲面",
            Self::Ternary3DSurface => "3D 三元颜色映射曲面",
            Self::Ternary3DSurfaceContour => "3D 三元曲面 + 底面投影",
            Self::Vector3D => "3D 向量图",
            Self::Ribbon3D => "3D 缎带图",
            Self::Walls3D => "3D 墙面图",
            Self::PlotImage => "坐标域图像占位",
            Self::Text => "图内文字",
            Self::Polygon => "多边形",
            Self::Area => "折线到基线的面积",
            Self::FilledArea => "两条曲线之间的填充",
            Self::Histogram => "自动分箱的直方图",
            Self::HistogramDistribution => "直方图叠加正态分布曲线",
            Self::ErrorBand => "上下误差带",
            Self::Violin => "核密度小提琴图",
            Self::Beeswarm => "蜂群散点图",
            Self::Pareto => "帕累托图",
            Self::Cdf => "累积分布图",
            Self::SymmetryPlot => "对称性图",
            Self::Treemap => "矩形树图",
            Self::Sunburst => "旭日图",
            Self::Sankey => "桑基图",
            Self::KiteDiagram => "风筝图",
            Self::Network => "网络图",
            Self::Chord => "弦图",
            Self::Stiff => "Stiff 图",
            Self::ClusterPlot => "聚类图",
            Self::Dendrogram => "树状图",
            Self::Alluvial => "冲积图",
            Self::ParallelSets => "平行集合图",
            Self::Piper => "Piper 三线图",
            Self::SmithChart => "Smith 圆图",
            Self::Durov => "Durov 图",
            Self::QQPlot => "正态 Q-Q 图",
            Self::Ridgeline => "多分布山脊图",
            Self::DensityDots => "密度点图",
            Self::Pie => "饼图",
            Self::Pie3D => "3D 饼图",
            Self::Donut3D => "3D 环形图",
            Self::Doughnut => "环形图",
            Self::HLine => "水平参考线",
            Self::VLine => "垂直参考线",
            Self::Span => "区间高亮",
            Self::GroupedColumn => "多系列分组柱状图",
            Self::GroupedBar => "多系列分组条形图",
            Self::Rug => "边缘刻度图",
        }
    }

    /// 用于 GPUI ElementId 的稳定标识。
    pub const fn element_id(self) -> &'static str {
        match self {
            Self::Line => "gpui-plot-test-line",
            Self::LineSymbol => "gpui-plot-test-line-symbol",
            Self::LineErrorY => "gpui-plot-test-line-error-y",
            Self::LineErrorX => "gpui-plot-test-line-error-x",
            Self::LineErrorXY => "gpui-plot-test-line-error-xy",
            Self::HorizontalStep => "gpui-plot-test-horizontal-step",
            Self::Spline => "gpui-plot-test-spline",
            Self::VerticalStep => "gpui-plot-test-vertical-step",
            Self::Lollipop => "gpui-plot-test-lollipop",
            Self::VerticalDropLine => "gpui-plot-test-vertical-drop-line",
            Self::Scatter => "gpui-plot-test-scatter",
            Self::BinnedScatter => "gpui-plot-test-binned-scatter",
            Self::ColorMappedScatter => "gpui-plot-test-color-scatter",
            Self::ScatterErrorY => "gpui-plot-test-scatter-error",
            Self::ScatterErrorX => "gpui-plot-test-scatter-error-x",
            Self::ScatterErrorXY => "gpui-plot-test-scatter-error-xy",
            Self::Bubble => "gpui-plot-test-bubble",
            Self::BubbleErrorY => "gpui-plot-test-bubble-error-y",
            Self::BubbleErrorX => "gpui-plot-test-bubble-error-x",
            Self::BubbleErrorXY => "gpui-plot-test-bubble-error-xy",
            Self::ColorMappedBubble => "gpui-plot-test-color-bubble",
            Self::Vector => "gpui-plot-test-vector",
            Self::VectorAngle => "gpui-plot-test-vector-angle",
            Self::Radar => "gpui-plot-test-radar",
            Self::RadarFilled => "gpui-plot-test-radar-filled",
            Self::RadarScatter => "gpui-plot-test-radar-scatter",
            Self::RadarLine => "gpui-plot-test-radar-line",
            Self::RadarFilledScatter => "gpui-plot-test-radar-filled-scatter",
            Self::RadarFilledLine => "gpui-plot-test-radar-filled-line",
            Self::Polar => "gpui-plot-test-polar",
            Self::PolarScatter => "gpui-plot-test-polar-scatter",
            Self::PolarSymbol => "gpui-plot-test-polar-symbol",
            Self::PolarBar => "gpui-plot-test-polar-bar",
            Self::PolarBarLine => "gpui-plot-test-polar-bar-line",
            Self::PolarBarScatter => "gpui-plot-test-polar-bar-scatter",
            Self::PolarBarArea => "gpui-plot-test-polar-bar-area",
            Self::PolarBarLineScatter => "gpui-plot-test-polar-bar-line-scatter",
            Self::PolarBarAreaLine => "gpui-plot-test-polar-bar-area-line",
            Self::PolarBarAreaScatter => "gpui-plot-test-polar-bar-area-scatter",
            Self::PolarBarAreaLineScatter => "gpui-plot-test-polar-bar-area-line-scatter",
            Self::PolarArea => "gpui-plot-test-polar-area",
            Self::PolarAreaSymbol => "gpui-plot-test-polar-area-symbol",
            Self::PolarAreaLine => "gpui-plot-test-polar-area-line",
            Self::PolarAreaLineSymbol => "gpui-plot-test-polar-area-line-symbol",
            Self::PolarQuiver => "gpui-plot-test-polar-quiver",
            Self::Ternary => "gpui-plot-test-ternary",
            Self::TernaryScatter => "gpui-plot-test-ternary-scatter",
            Self::Ternary3D => "gpui-plot-test-ternary-3d",
            Self::Ternary3DLine => "gpui-plot-test-ternary-3d-line",
            Self::Ternary3DError => "gpui-plot-test-ternary-3d-error",
            Self::Ternary3DLineError => "gpui-plot-test-ternary-3d-line-error",
            Self::Ternary3DDrop => "gpui-plot-test-ternary-3d-drop",
            Self::Ternary3DLineDrop => "gpui-plot-test-ternary-3d-line-drop",
            Self::Ternary3DLineErrorDrop => "gpui-plot-test-ternary-3d-line-error-drop",
            Self::Ternary3DErrorDrop => "gpui-plot-test-ternary-3d-error-drop",
            Self::Candlestick => "gpui-plot-test-candlestick",
            Self::HighLowClose => "gpui-plot-test-high-low-close",
            Self::Bullet => "gpui-plot-test-bullet",
            Self::Waterfall => "gpui-plot-test-waterfall",
            Self::Bridge => "gpui-plot-test-bridge",
            Self::StackedBridge => "gpui-plot-test-stacked-bridge",
            Self::HorizontalBridge => "gpui-plot-test-horizontal-bridge",
            Self::StackedTotalBridge => "gpui-plot-test-stacked-total-bridge",
            Self::HorizontalStackedBridge => "gpui-plot-test-horizontal-stacked-bridge",
            Self::HorizontalStackedTotalBridge => "gpui-plot-test-horizontal-stacked-total-bridge",
            Self::Gantt => "gpui-plot-test-gantt",
            Self::FloatingColumn => "gpui-plot-test-floating-column",
            Self::RangeBar => "gpui-plot-test-range-bar",
            Self::Column => "gpui-plot-test-column",
            Self::ColumnLabel => "gpui-plot-test-column-label",
            Self::ColumnErrorY => "gpui-plot-test-column-error-y",
            Self::Bar => "gpui-plot-test-bar",
            Self::BarError => "gpui-plot-test-bar-error",
            Self::BarLine => "gpui-plot-test-bar-line",
            Self::ColumnLine => "gpui-plot-test-column-line",
            Self::DoubleY => "gpui-plot-test-double-y",
            Self::StackedColumnLine => "gpui-plot-test-stacked-column-line",
            Self::GroupedColumnLine => "gpui-plot-test-grouped-column-line",
            Self::Interval => "gpui-plot-test-interval",
            Self::GanttProgress => "gpui-plot-test-gantt-progress",
            Self::FloatingColumnScatter => "gpui-plot-test-floating-column-scatter",
            Self::FloatingColumnLine => "gpui-plot-test-floating-column-line",
            Self::FloatingColumnScatterLine => "gpui-plot-test-floating-column-scatter-line",
            Self::FloatingColumnError => "gpui-plot-test-floating-column-error",
            Self::FloatingColumnLabel => "gpui-plot-test-floating-column-label",
            Self::GroupedBarLine => "gpui-plot-test-grouped-bar-line",
            Self::StackedBarLine => "gpui-plot-test-stacked-bar-line",
            Self::GroupedBarScatter => "gpui-plot-test-grouped-bar-scatter",
            Self::StackedBarScatter => "gpui-plot-test-stacked-bar-scatter",
            Self::GroupedColumnScatter => "gpui-plot-test-grouped-column-scatter",
            Self::StackedColumnScatter => "gpui-plot-test-stacked-column-scatter",
            Self::ColumnScatter => "gpui-plot-test-column-scatter",
            Self::BarScatter => "gpui-plot-test-bar-scatter",
            Self::ColumnError => "gpui-plot-test-column-error",
            Self::BarLabel => "gpui-plot-test-bar-label",
            Self::PolarBubble => "gpui-plot-test-polar-bubble",
            Self::Raincloud => "gpui-plot-test-raincloud",
            Self::GroupedRaincloud => "gpui-plot-test-grouped-raincloud",
            Self::StackedBars3D100 => "gpui-plot-test-stacked-bars-3d-100",
            Self::StackedArea3D => "gpui-plot-test-stacked-area-3d",
            Self::StackedArea3D100 => "gpui-plot-test-stacked-area-3d-100",
            Self::StackedColumn => "gpui-plot-test-stacked-column",
            Self::StackedColumn100 => "gpui-plot-test-stacked-column-100",
            Self::StackedBar => "gpui-plot-test-stacked-bar",
            Self::StackedBar100 => "gpui-plot-test-stacked-bar-100",
            Self::StackedArea => "gpui-plot-test-stacked-area",
            Self::StackedArea100 => "gpui-plot-test-stacked-area-100",
            Self::BoxChart => "gpui-plot-test-box-chart",
            Self::BoxScatter => "gpui-plot-test-box-scatter",
            Self::BoxMean => "gpui-plot-test-box-mean",
            Self::BoxOutliers => "gpui-plot-test-box-outliers",
            Self::BoxMeanOutliers => "gpui-plot-test-box-mean-outliers",
            Self::GroupedBox => "gpui-plot-test-grouped-box",
            Self::GroupedBoxMean => "gpui-plot-test-grouped-box-mean",
            Self::GroupedBoxOutliers => "gpui-plot-test-grouped-box-outliers",
            Self::GroupedBoxMeanOutliers => "gpui-plot-test-grouped-box-mean-outliers",
            Self::GroupedBoxScatter => "gpui-plot-test-grouped-box-scatter",
            Self::GroupedBoxMeanScatter => "gpui-plot-test-grouped-box-mean-scatter",
            Self::GroupedBoxOutliersScatter => "gpui-plot-test-grouped-box-outliers-scatter",
            Self::GroupedBoxMeanOutliersScatter => {
                "gpui-plot-test-grouped-box-mean-outliers-scatter"
            }
            Self::GroupedBoxViolin => "gpui-plot-test-grouped-box-violin",
            Self::GroupedBoxViolinScatter => "gpui-plot-test-grouped-box-violin-scatter",
            Self::GroupedBoxMeanViolin => "gpui-plot-test-grouped-box-mean-violin",
            Self::GroupedBoxMeanViolinScatter => "gpui-plot-test-grouped-box-mean-violin-scatter",
            Self::GroupedBoxOutliersViolin => "gpui-plot-test-grouped-box-outliers-violin",
            Self::GroupedBoxMeanOutliersViolin => "gpui-plot-test-grouped-box-mean-outliers-violin",
            Self::GroupedBoxOutliersViolinScatter => {
                "gpui-plot-test-grouped-box-outliers-violin-scatter"
            }
            Self::GroupedBoxMeanOutliersViolinScatter => {
                "gpui-plot-test-grouped-box-mean-outliers-violin-scatter"
            }
            Self::BoxViolin => "gpui-plot-test-box-violin",
            Self::BoxMeanViolin => "gpui-plot-test-box-mean-violin",
            Self::BoxViolinScatter => "gpui-plot-test-box-violin-scatter",
            Self::BoxMeanViolinScatter => "gpui-plot-test-box-mean-violin-scatter",
            Self::BoxOutliersScatter => "gpui-plot-test-box-outliers-scatter",
            Self::BoxMeanOutliersScatter => "gpui-plot-test-box-mean-outliers-scatter",
            Self::BoxOutliersViolin => "gpui-plot-test-box-outliers-violin",
            Self::BoxMeanOutliersViolin => "gpui-plot-test-box-mean-outliers-violin",
            Self::BoxOutliersViolinScatter => "gpui-plot-test-box-outliers-violin-scatter",
            Self::BoxMeanOutliersViolinScatter => "gpui-plot-test-box-mean-outliers-violin-scatter",
            Self::ProbabilityPlot => "gpui-plot-test-probability-plot",
            Self::Parallel => "gpui-plot-test-parallel",
            Self::RowLine => "gpui-plot-test-row-line",
            Self::Andrews => "gpui-plot-test-andrews",
            Self::Heatmap => "gpui-plot-test-heatmap",
            Self::HeatmapLabels => "gpui-plot-test-heatmap-labels",
            Self::PolarHeatmap => "gpui-plot-test-polar-heatmap",
            Self::PolarHeatmapContour => "gpui-plot-test-polar-heatmap-contour",
            Self::PolarHeatmapScatter => "gpui-plot-test-polar-heatmap-scatter",
            Self::PolarContour => "gpui-plot-test-polar-contour",
            Self::PolarContourScatter => "gpui-plot-test-polar-contour-scatter",
            Self::HeatmapXYZ => "gpui-plot-test-heatmap-xyz",
            Self::BubbleMatrixXYZ => "gpui-plot-test-bubble-matrix-xyz",
            Self::PolarHeatmapXYZ => "gpui-plot-test-polar-heatmap-xyz",
            Self::WindroseXYZ => "gpui-plot-test-windrose-xyz",
            Self::Windrose => "gpui-plot-test-windrose",
            Self::StackedHistogram => "gpui-plot-test-stacked-histogram",
            Self::StackedHistogram100 => "gpui-plot-test-stacked-histogram-100",
            Self::BubbleMatrix => "gpui-plot-test-bubble-matrix",
            Self::ContourColorFill => "gpui-plot-test-contour-color-fill",
            Self::ContourXYZ => "gpui-plot-test-contour-xyz",
            Self::ContourLabels => "gpui-plot-test-contour-labels",
            Self::ContourLines => "gpui-plot-test-contour-lines",
            Self::ContourProfile => "gpui-plot-test-contour-profile",
            Self::ColorMapSurface3D => "gpui-plot-test-color-map-surface-3d",
            Self::ColorMapSurfaceContour => "gpui-plot-test-color-map-surface-contour",
            Self::Wireframe3D => "gpui-plot-test-wireframe-3d",
            Self::Scatter3D => "gpui-plot-test-scatter-3d",
            Self::Bubble3D => "gpui-plot-test-bubble-3d",
            Self::Bubble3DDrop => "gpui-plot-test-bubble-3d-drop",
            Self::Bubble3DError => "gpui-plot-test-bubble-3d-error",
            Self::Bubble3DErrorDrop => "gpui-plot-test-bubble-3d-error-drop",
            Self::Scatter3DDrop => "gpui-plot-test-scatter-3d-drop",
            Self::Scatter3DError => "gpui-plot-test-scatter-3d-error",
            Self::Scatter3DErrorDrop => "gpui-plot-test-scatter-3d-error-drop",
            Self::Histogram3D => "gpui-plot-test-histogram-3d",
            Self::Line3D => "gpui-plot-test-line-3d",
            Self::Line3DSymbol => "gpui-plot-test-line-3d-symbol",
            Self::Line3DError => "gpui-plot-test-line-3d-error",
            Self::Line3DErrorDrop => "gpui-plot-test-line-3d-error-drop",
            Self::Line3DDrop => "gpui-plot-test-line-3d-drop",
            Self::Line3DSymbolError => "gpui-plot-test-line-3d-symbol-error",
            Self::Line3DSymbolDrop => "gpui-plot-test-line-3d-symbol-drop",
            Self::Line3DSymbolErrorDrop => "gpui-plot-test-line-3d-symbol-error-drop",
            Self::Bars3D => "gpui-plot-test-bars-3d",
            Self::Bars3DError => "gpui-plot-test-bars-3d-error",
            Self::Bars3DDrop => "gpui-plot-test-bars-3d-drop",
            Self::Bars3DErrorDrop => "gpui-plot-test-bars-3d-error-drop",
            Self::Column3D => "gpui-plot-test-column-3d",
            Self::Column3DError => "gpui-plot-test-column-3d-error",
            Self::Column3DDrop => "gpui-plot-test-column-3d-drop",
            Self::Column3DErrorDrop => "gpui-plot-test-column-3d-error-drop",
            Self::StackedBars3D => "gpui-plot-test-stacked-bars-3d",
            Self::Waterfall3D => "gpui-plot-test-waterfall-3d",
            Self::Area3D => "gpui-plot-test-area-3d",
            Self::FloatingBars3D => "gpui-plot-test-floating-bars-3d",
            Self::SurfaceXYZ => "gpui-plot-test-surface-xyz",
            Self::StackedHeatmap3D => "gpui-plot-test-stacked-heatmap-3d",
            Self::StackedSurface3D => "gpui-plot-test-stacked-surface-3d",
            Self::Function3D => "gpui-plot-test-function-3d",
            Self::Parametric3D => "gpui-plot-test-parametric-3d",
            Self::Ternary3DSurface => "gpui-plot-test-ternary-3d-surface",
            Self::Ternary3DSurfaceContour => "gpui-plot-test-ternary-3d-surface-contour",
            Self::Vector3D => "gpui-plot-test-vector-3d",
            Self::Ribbon3D => "gpui-plot-test-ribbon-3d",
            Self::Walls3D => "gpui-plot-test-walls-3d",
            Self::PlotImage => "gpui-plot-test-plot-image",
            Self::Text => "gpui-plot-test-text",
            Self::Polygon => "gpui-plot-test-polygon",
            Self::Area => "gpui-plot-test-area",
            Self::FilledArea => "gpui-plot-test-filled-area",
            Self::Histogram => "gpui-plot-test-histogram",
            Self::HistogramDistribution => "gpui-plot-test-histogram-distribution",
            Self::ErrorBand => "gpui-plot-test-error-band",
            Self::Violin => "gpui-plot-test-violin",
            Self::Beeswarm => "gpui-plot-test-beeswarm",
            Self::Pareto => "gpui-plot-test-pareto",
            Self::Cdf => "gpui-plot-test-cdf",
            Self::SymmetryPlot => "gpui-plot-test-symmetry",
            Self::Treemap => "gpui-plot-test-treemap",
            Self::Sunburst => "gpui-plot-test-sunburst",
            Self::Sankey => "gpui-plot-test-sankey",
            Self::KiteDiagram => "gpui-plot-test-kite",
            Self::Network => "gpui-plot-test-network",
            Self::Chord => "gpui-plot-test-chord",
            Self::Stiff => "gpui-plot-test-stiff",
            Self::ClusterPlot => "gpui-plot-test-cluster",
            Self::Dendrogram => "gpui-plot-test-dendrogram",
            Self::Alluvial => "gpui-plot-test-alluvial",
            Self::ParallelSets => "gpui-plot-test-parallel-sets",
            Self::Piper => "gpui-plot-test-piper",
            Self::SmithChart => "gpui-plot-test-smith",
            Self::Durov => "gpui-plot-test-durov",
            Self::QQPlot => "gpui-plot-test-qq-plot",
            Self::Ridgeline => "gpui-plot-test-ridgeline",
            Self::DensityDots => "gpui-plot-test-density-dots",
            Self::Pie => "gpui-plot-test-pie",
            Self::Pie3D => "gpui-plot-test-pie-3d",
            Self::Donut3D => "gpui-plot-test-donut-3d",
            Self::Doughnut => "gpui-plot-test-doughnut",
            Self::HLine => "gpui-plot-test-hline",
            Self::VLine => "gpui-plot-test-vline",
            Self::Span => "gpui-plot-test-span",
            Self::GroupedColumn => "gpui-plot-test-grouped-column",
            Self::GroupedBar => "gpui-plot-test-grouped-bar",
            Self::Rug => "gpui-plot-test-rug",
        }
    }

    /// 按索引取得图型。
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_stable_and_unique() {
        let mut ids = std::collections::HashSet::new();
        for graph_type in GraphType::ALL {
            assert!(ids.insert(graph_type.element_id()));
            assert!(!graph_type.name().is_empty());
            assert!(!graph_type.description().is_empty());
        }
        assert_eq!(GraphType::ALL.len(), 244);
    }
}
