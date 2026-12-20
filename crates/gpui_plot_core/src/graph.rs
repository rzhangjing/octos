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
    /// 全部分类。
    pub const ALL: [Self; 7] = [
        Self::Basic2D,
        Self::BarPieArea,
        Self::Statistical,
        Self::Contour,
        Self::Specialized,
        Self::ThreeD,
        Self::Annotation,
    ];

    /// 分类名称。
    /// 输入：`self`。
    /// 返回：返回 `&'static str`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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

macro_rules! graph_types {
    ($( $variant:ident => ($name:literal, $description:literal, $category:ident, $id:literal) ),* $(,)?) => {
        /// 当前已实现的图型目录。
        ///
        /// 图型元数据由 `graph_types!` 表统一生成。
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum GraphType {
            $(
                #[doc = $description]
                $variant,
            )*
        }

        impl GraphType {
            /// 全部已支持图型。
            pub const ALL: [Self; 345] = [
                $(
                    Self::$variant,
                )*
            ];

            /// 图型分类。
            pub const fn category(self) -> GraphCategory {
                match self {
                    $(
                        Self::$variant => GraphCategory::$category,
                    )*
                }
            }

            /// 英文显示名称。
            pub const fn name(self) -> &'static str {
                match self {
                    $(
                        Self::$variant => $name,
                    )*
                }
            }

            /// 中文说明。
            pub const fn description(self) -> &'static str {
                match self {
                    $(
                        Self::$variant => $description,
                    )*
                }
            }

            /// 用于 GPUI ElementId 的稳定标识。
            pub const fn element_id(self) -> &'static str {
                match self {
                    $(
                        Self::$variant => $id,
                    )*
                }
            }

            /// 按索引取得图型。
            pub fn from_index(index: usize) -> Option<Self> {
                Self::ALL.get(index).copied()
            }
        }
    };
}

graph_types! {
    Line => ("Line", "折线 / 时间序列", Basic2D, "gpui-plot-line"),
    LineSymbol => ("Line + Symbol", "折线并显示数据点", Basic2D, "gpui-plot-line-symbol"),
    LineErrorY => ("Line + Y Error", "折线 + Y 误差", Basic2D, "gpui-plot-line-error-y"),
    LineErrorX => ("Line + X Error", "折线 + X 误差", Basic2D, "gpui-plot-line-error-x"),
    LineErrorXY => ("Line + XY Error", "折线 + XY 误差", Basic2D, "gpui-plot-line-error-xy"),
    HorizontalStep => ("Horizontal Step", "水平阶梯折线", Basic2D, "gpui-plot-horizontal-step"),
    Spline => ("Spline", "样条插值折线", Basic2D, "gpui-plot-spline"),
    VerticalStep => ("Vertical Step", "垂直阶梯折线", Basic2D, "gpui-plot-vertical-step"),
    Lollipop => ("Lollipop", "基线上的圆点和线", Basic2D, "gpui-plot-lollipop"),
    VerticalDropLine => ("Vertical Drop Line", "垂直垂线", Basic2D, "gpui-plot-vertical-drop-line"),
    Scatter => ("Scatter", "散点图", Basic2D, "gpui-plot-scatter"),
    BinnedScatter => ("Binned Scatter", "分箱散点图", Basic2D, "gpui-plot-binned-scatter"),
    ColorMappedScatter => ("Color Mapped Scatter", "按第三列颜色映射的散点", Basic2D, "gpui-plot-color-scatter"),
    ScatterErrorY => ("Scatter + Y Error", "带 Y 误差条的散点", Basic2D, "gpui-plot-scatter-error"),
    ScatterErrorX => ("Scatter + X Error", "带 X 误差条的散点", Basic2D, "gpui-plot-scatter-error-x"),
    ScatterErrorXY => ("Scatter + XY Error", "带 X/Y 双向误差条的散点", Basic2D, "gpui-plot-scatter-error-xy"),
    Bubble => ("Bubble", "按数据半径变化的气泡图", Basic2D, "gpui-plot-bubble"),
    BubbleErrorY => ("Bubble + Y Error", "气泡 + Y 误差", Basic2D, "gpui-plot-bubble-error-y"),
    BubbleErrorX => ("Bubble + X Error", "气泡 + X 误差", Basic2D, "gpui-plot-bubble-error-x"),
    BubbleErrorXY => ("Bubble + XY Error", "气泡 + XY 误差", Basic2D, "gpui-plot-bubble-error-xy"),
    ColorMappedBubble => ("Bubble + Color Mapped", "按第三列颜色映射的气泡图", Basic2D, "gpui-plot-color-bubble"),
    Area => ("Area", "折线到基线的面积", Basic2D, "gpui-plot-area"),
    FilledArea => ("FilledArea", "两条曲线之间的填充", Basic2D, "gpui-plot-filled-area"),
    Column => ("Column", "垂直柱状图", BarPieArea, "gpui-plot-column"),
    ColumnLabel => ("Column + Label", "柱顶带标签的柱状图", BarPieArea, "gpui-plot-column-label"),
    ColumnErrorY => ("Column + Y Error", "带 Y 误差条的柱状图", BarPieArea, "gpui-plot-column-error-y"),
    Bar => ("Bar", "水平柱状图", BarPieArea, "gpui-plot-bar"),
    BarError => ("Bar + Error", "带误差水平柱状图", BarPieArea, "gpui-plot-bar-error"),
    BarLine => ("Bar + Line", "水平柱状图叠加折线", BarPieArea, "gpui-plot-bar-line"),
    BarLineSymbol => ("Bar + Line + Symbol", "水平柱状图叠加折线 + 符号", BarPieArea, "gpui-plot-bar-line-symbol"),
    ColumnLine => ("Column + Line", "柱状图叠加折线", BarPieArea, "gpui-plot-column-line"),
    ColumnLineSymbol => ("Column + Line + Symbol", "柱状图叠加折线 + 符号", BarPieArea, "gpui-plot-column-line-symbol"),
    DoubleY => ("Double-Y", "双 Y 轴折线图", BarPieArea, "gpui-plot-double-y"),
    StackedColumnLine => ("Stacked Column + Line", "堆叠柱状图叠加折线", BarPieArea, "gpui-plot-stacked-column-line"),
    StackedColumnLineSymbol => ("Stacked Column + Line + Symbol", "堆叠柱状图叠加折线 + 符号", BarPieArea, "gpui-plot-stacked-column-line-symbol"),
    GroupedColumnLine => ("Grouped Column + Line", "分组柱状图叠加折线", BarPieArea, "gpui-plot-grouped-column-line"),
    GroupedColumnLineSymbol => ("Grouped Column + Line + Symbol", "分组柱状图叠加折线 + 符号", BarPieArea, "gpui-plot-grouped-column-line-symbol"),
    Interval => ("Interval", "区间图", BarPieArea, "gpui-plot-interval"),
    GanttProgress => ("Gantt + Progress", "甘特图 + 进度", BarPieArea, "gpui-plot-gantt-progress"),
    FloatingColumnScatter => ("Floating Column + Scatter", "浮动柱状图叠加散点", BarPieArea, "gpui-plot-floating-column-scatter"),
    FloatingColumnLine => ("Floating Column + Line", "浮动柱状图叠加折线", BarPieArea, "gpui-plot-floating-column-line"),
    FloatingColumnScatterLine => ("Floating Column + Scatter + Line", "浮动柱状图叠加散点与折线", BarPieArea, "gpui-plot-floating-column-scatter-line"),
    FloatingColumnError => ("Floating Column + Error", "浮动柱状图叠加误差棒", BarPieArea, "gpui-plot-floating-column-error"),
    FloatingColumnLabel => ("Floating Column + Label", "浮动柱状图叠加标签", BarPieArea, "gpui-plot-floating-column-label"),
    GroupedBarLine => ("Grouped Bar + Line", "分组条形图叠加折线", BarPieArea, "gpui-plot-grouped-bar-line"),
    GroupedBarLineSymbol => ("Grouped Bar + Line + Symbol", "分组条形图叠加折线 + 符号", BarPieArea, "gpui-plot-grouped-bar-line-symbol"),
    StackedBarLine => ("Stacked Bar + Line", "堆叠条形图叠加折线", BarPieArea, "gpui-plot-stacked-bar-line"),
    StackedBarLineSymbol => ("Stacked Bar + Line + Symbol", "堆叠条形图叠加折线 + 符号", BarPieArea, "gpui-plot-stacked-bar-line-symbol"),
    GroupedBarScatter => ("Grouped Bar + Scatter", "分组条形图叠加散点", BarPieArea, "gpui-plot-grouped-bar-scatter"),
    GroupedBarScatterLine => ("Grouped Bar + Scatter + Line", "分组条形图叠加散点 + 折线", BarPieArea, "gpui-plot-grouped-bar-scatter-line"),
    GroupedBarScatterLineSymbol => ("Grouped Bar + Scatter + Line + Symbol", "分组条形图叠加散点 + 折线 + 符号", BarPieArea, "gpui-plot-grouped-bar-scatter-line-symbol"),
    StackedBarScatter => ("Stacked Bar + Scatter", "堆叠条形图叠加散点", BarPieArea, "gpui-plot-stacked-bar-scatter"),
    StackedBarScatterLine => ("Stacked Bar + Scatter + Line", "堆叠条形图叠加散点 + 折线", BarPieArea, "gpui-plot-stacked-bar-scatter-line"),
    StackedBarScatterLineSymbol => ("Stacked Bar + Scatter + Line + Symbol", "堆叠条形图叠加散点 + 折线 + 符号", BarPieArea, "gpui-plot-stacked-bar-scatter-line-symbol"),
    GroupedColumnScatter => ("Grouped Column + Scatter", "分组柱状图叠加散点", BarPieArea, "gpui-plot-grouped-column-scatter"),
    GroupedColumnScatterLine => ("Grouped Column + Scatter + Line", "分组柱状图叠加散点 + 折线", BarPieArea, "gpui-plot-grouped-column-scatter-line"),
    GroupedColumnScatterLineSymbol => ("Grouped Column + Scatter + Line + Symbol", "分组柱状图叠加散点 + 折线 + 符号", BarPieArea, "gpui-plot-grouped-column-scatter-line-symbol"),
    StackedColumnScatter => ("Stacked Column + Scatter", "堆叠柱状图叠加散点", BarPieArea, "gpui-plot-stacked-column-scatter"),
    StackedColumnScatterLine => ("Stacked Column + Scatter + Line", "堆叠柱状图叠加散点 + 折线", BarPieArea, "gpui-plot-stacked-column-scatter-line"),
    StackedColumnScatterLineSymbol => ("Stacked Column + Scatter + Line + Symbol", "堆叠柱状图叠加散点 + 折线 + 符号", BarPieArea, "gpui-plot-stacked-column-scatter-line-symbol"),
    ColumnScatter => ("Column + Scatter", "柱状图叠加散点", BarPieArea, "gpui-plot-column-scatter"),
    ColumnScatterLine => ("Column + Scatter + Line", "柱状图叠加散点 + 折线", BarPieArea, "gpui-plot-column-scatter-line"),
    ColumnScatterLineSymbol => ("Column + Scatter + Line + Symbol", "柱状图叠加散点 + 折线 + 符号", BarPieArea, "gpui-plot-column-scatter-line-symbol"),
    BarScatter => ("Bar + Scatter", "条形图叠加散点", BarPieArea, "gpui-plot-bar-scatter"),
    BarScatterLine => ("Bar + Scatter + Line", "条形图叠加散点 + 折线", BarPieArea, "gpui-plot-bar-scatter-line"),
    BarScatterLineSymbol => ("Bar + Scatter + Line + Symbol", "条形图叠加散点 + 折线 + 符号", BarPieArea, "gpui-plot-bar-scatter-line-symbol"),
    ColumnError => ("Column + Error", "柱状图叠加误差棒", BarPieArea, "gpui-plot-column-error"),
    BarLabel => ("Bar + Label", "条形图叠加数据标签", BarPieArea, "gpui-plot-bar-label"),
    PolarBubble => ("Polar Bubble", "极坐标气泡图", BarPieArea, "gpui-plot-polar-bubble"),
    Raincloud => ("Raincloud", "雨云图", BarPieArea, "gpui-plot-raincloud"),
    RaincloudMean => ("Raincloud + Mean", "雨云图 + 均值", BarPieArea, "gpui-plot-raincloud-mean"),
    RaincloudOutliers => ("Raincloud + Outliers", "雨云图 + 离群值", BarPieArea, "gpui-plot-raincloud-outliers"),
    RaincloudMeanOutliers => ("Raincloud + Mean + Outliers", "雨云图 + 均值 + 离群值", BarPieArea, "gpui-plot-raincloud-mean-outliers"),
    GroupedRaincloud => ("Grouped Raincloud", "分组雨云图", BarPieArea, "gpui-plot-grouped-raincloud"),
    GroupedRaincloudMean => ("Grouped Raincloud + Mean", "分组雨云图 + 均值", BarPieArea, "gpui-plot-grouped-raincloud-mean"),
    GroupedRaincloudOutliers => ("Grouped Raincloud + Outliers", "分组雨云图 + 离群值", BarPieArea, "gpui-plot-grouped-raincloud-outliers"),
    GroupedRaincloudMeanOutliers => ("Grouped Raincloud + Mean + Outliers", "分组雨云图 + 均值 + 离群值", BarPieArea, "gpui-plot-grouped-raincloud-mean-outliers"),
    StackedBars3D100 => ("100% Stacked 3D Bars", "100% 堆叠 3D 柱状图", BarPieArea, "gpui-plot-stacked-bars-3d-100"),
    StackedArea3D => ("3D Stacked Area", "3D 堆叠面积图", BarPieArea, "gpui-plot-stacked-area-3d"),
    StackedArea3D100 => ("100% Stacked 3D Area", "100% 堆叠 3D 面积图", BarPieArea, "gpui-plot-stacked-area-3d-100"),
    StackedColumn => ("Stacked Column", "多系列堆叠柱状图", BarPieArea, "gpui-plot-stacked-column"),
    StackedColumn100 => ("100% Stacked Column", "百分比堆叠柱状图", BarPieArea, "gpui-plot-stacked-column-100"),
    StackedBar => ("Stacked Bar", "水平堆叠柱状图", BarPieArea, "gpui-plot-stacked-bar"),
    StackedBar100 => ("Stacked Bar 100%", "100% 水平堆叠柱状图", BarPieArea, "gpui-plot-stacked-bar-100"),
    StackedArea => ("Stacked Area", "多系列堆叠面积图", BarPieArea, "gpui-plot-stacked-area"),
    StackedArea100 => ("100% Stacked Area", "百分比堆叠面积图", BarPieArea, "gpui-plot-stacked-area-100"),
    Pie => ("Pie", "饼图", BarPieArea, "gpui-plot-pie"),
    Pie3D => ("3D Pie", "3D 饼图", BarPieArea, "gpui-plot-pie-3d"),
    Donut3D => ("3D Doughnut", "3D 环形图", BarPieArea, "gpui-plot-donut-3d"),
    Doughnut => ("Doughnut", "环形图", BarPieArea, "gpui-plot-doughnut"),
    Histogram => ("Histogram", "自动分箱的直方图", Statistical, "gpui-plot-histogram"),
    GroupedHistogram => ("Grouped Histogram", "分组直方图", Statistical, "gpui-plot-grouped-histogram"),
    HistogramBox => ("Histogram + Box", "直方图叠加右侧箱线图", Statistical, "gpui-plot-histogram-box"),
    HistogramBoxMean => ("Histogram + Box + Mean", "直方图叠加右侧箱线图与均值", Statistical, "gpui-plot-histogram-box-mean"),
    HistogramBoxOutliers => ("Histogram + Box + Outliers", "直方图叠加右侧箱线图与离群值", Statistical, "gpui-plot-histogram-box-outliers"),
    HistogramBoxMeanOutliers => ("Histogram + Box + Mean + Outliers", "直方图叠加右侧箱线图、均值与离群值", Statistical, "gpui-plot-histogram-box-mean-outliers"),
    HistogramBoxViolin => ("Histogram + Box + Violin", "直方图叠加右侧箱线图与小提琴", Statistical, "gpui-plot-histogram-box-violin"),
    HistogramBoxMeanViolin => ("Histogram + Box + Mean + Violin", "直方图叠加右侧箱线图、均值与小提琴", Statistical, "gpui-plot-histogram-box-mean-violin"),
    HistogramBoxViolinOutliers => ("Histogram + Box + Violin + Outliers", "直方图叠加右侧箱线图、小提琴与离群值", Statistical, "gpui-plot-histogram-box-violin-outliers"),
    HistogramBoxMeanViolinOutliers => ("Histogram + Box + Mean + Violin + Outliers", "直方图叠加右侧箱线图、均值、小提琴与离群值", Statistical, "gpui-plot-histogram-box-mean-violin-outliers"),
    HistogramBoxScatter => ("Histogram + Box + Scatter", "直方图叠加右侧箱线图与散点", Statistical, "gpui-plot-histogram-box-scatter"),
    HistogramBoxMeanScatter => ("Histogram + Box + Mean + Scatter", "直方图叠加右侧箱线图、均值与散点", Statistical, "gpui-plot-histogram-box-mean-scatter"),
    HistogramBoxScatterOutliers => ("Histogram + Box + Scatter + Outliers", "直方图叠加右侧箱线图、散点与离群值", Statistical, "gpui-plot-histogram-box-scatter-outliers"),
    HistogramBoxMeanScatterOutliers => ("Histogram + Box + Mean + Scatter + Outliers", "直方图叠加右侧箱线图、均值、散点与离群值", Statistical, "gpui-plot-histogram-box-mean-scatter-outliers"),
    HistogramBoxViolinScatter => ("Histogram + Box + Violin + Scatter", "直方图叠加右侧箱线图、小提琴与散点", Statistical, "gpui-plot-histogram-box-violin-scatter"),
    HistogramBoxMeanViolinScatter => ("Histogram + Box + Mean + Violin + Scatter", "直方图叠加右侧箱线图、均值、小提琴与散点", Statistical, "gpui-plot-histogram-box-mean-violin-scatter"),
    HistogramBoxViolinScatterOutliers => ("Histogram + Box + Violin + Scatter + Outliers", "直方图叠加右侧箱线图、小提琴、散点与离群值", Statistical, "gpui-plot-histogram-box-violin-scatter-outliers"),
    HistogramBoxMeanViolinScatterOutliers => ("Histogram + Box + Mean + Violin + Scatter + Outliers", "直方图叠加右侧箱线图、均值、小提琴、散点与离群值", Statistical, "gpui-plot-histogram-box-mean-violin-scatter-outliers"),
    HistogramDistribution => ("Histogram + Distribution", "直方图叠加正态分布曲线", Statistical, "gpui-plot-histogram-distribution"),
    ErrorBand => ("Error Band", "上下误差带", Basic2D, "gpui-plot-error-band"),
    Violin => ("Violin", "核密度小提琴图", Statistical, "gpui-plot-violin"),
    GroupedViolin => ("Grouped Violin", "分组小提琴图", Statistical, "gpui-plot-grouped-violin"),
    GroupedViolinScatter => ("Grouped Violin + Scatter", "分组小提琴图 + 散点", Statistical, "gpui-plot-grouped-violin-scatter"),
    Beeswarm => ("Beeswarm", "蜂群散点图", Statistical, "gpui-plot-beeswarm"),
    GroupedBeeswarm => ("Grouped Beeswarm", "分组蜂群散点图", Statistical, "gpui-plot-grouped-beeswarm"),
    Pareto => ("Pareto", "帕累托图", Statistical, "gpui-plot-pareto"),
    GroupedPareto => ("Grouped Pareto", "分组帕累托图", Statistical, "gpui-plot-grouped-pareto"),
    Cdf => ("CDF", "累积分布图", Statistical, "gpui-plot-cdf"),
    GroupedCdf => ("Grouped CDF", "分组累积分布图", Statistical, "gpui-plot-grouped-cdf"),
    SymmetryPlot => ("Symmetry Plot", "对称性图", Statistical, "gpui-plot-symmetry"),
    GroupedSymmetryPlot => ("Grouped Symmetry Plot", "分组对称性图", Statistical, "gpui-plot-grouped-symmetry"),
    Treemap => ("Treemap", "矩形树图", Statistical, "gpui-plot-treemap"),
    Sunburst => ("Sunburst", "旭日图", Statistical, "gpui-plot-sunburst"),
    Sankey => ("Sankey", "桑基图", Statistical, "gpui-plot-sankey"),
    KiteDiagram => ("Kite Diagram", "风筝图", Statistical, "gpui-plot-kite"),
    Network => ("Network", "网络图", Statistical, "gpui-plot-network"),
    Chord => ("Chord", "弦图", Statistical, "gpui-plot-chord"),
    Stiff => ("Stiff", "Stiff 图", Statistical, "gpui-plot-stiff"),
    ClusterPlot => ("Cluster Plot", "聚类图", Statistical, "gpui-plot-cluster"),
    Dendrogram => ("Dendrogram", "树状图", Statistical, "gpui-plot-dendrogram"),
    Alluvial => ("Alluvial", "冲积图", Statistical, "gpui-plot-alluvial"),
    ParallelSets => ("Parallel Sets", "平行集合图", Statistical, "gpui-plot-parallel-sets"),
    Piper => ("Piper", "Piper 三线图", Statistical, "gpui-plot-piper"),
    SmithChart => ("Smith Chart", "Smith 圆图", Statistical, "gpui-plot-smith"),
    Durov => ("Durov", "Durov 图", Statistical, "gpui-plot-durov"),
    QQPlot => ("Q-Q Plot", "正态 Q-Q 图", Statistical, "gpui-plot-qq-plot"),
    GroupedQQPlot => ("Grouped Q-Q Plot", "分组正态 Q-Q 图", Statistical, "gpui-plot-grouped-qq-plot"),
    KaplanMeier => ("Kaplan-Meier", "Kaplan-Meier 生存曲线", Statistical, "gpui-plot-kaplan-meier"),
    KaplanMeierCensored => ("Kaplan-Meier + Censored", "Kaplan-Meier 生存曲线 + 删失标记", Statistical, "gpui-plot-kaplan-meier-censored"),
    KaplanMeierConfidence => ("Kaplan-Meier + CI", "Kaplan-Meier 生存曲线 + 置信区间", Statistical, "gpui-plot-kaplan-meier-confidence"),
    KaplanMeierConfidenceCensored => ("Kaplan-Meier + CI + Censored", "Kaplan-Meier 生存曲线 + 置信区间 + 删失标记", Statistical, "gpui-plot-kaplan-meier-confidence-censored"),
    KaplanMeierGrouped => ("Kaplan-Meier Grouped", "分组 Kaplan-Meier 生存曲线", Statistical, "gpui-plot-kaplan-meier-grouped"),
    KaplanMeierGroupedCensored => ("Kaplan-Meier Grouped + Censored", "分组 Kaplan-Meier 生存曲线 + 删失标记", Statistical, "gpui-plot-kaplan-meier-grouped-censored"),
    KaplanMeierGroupedConfidence => ("Kaplan-Meier Grouped + CI", "分组 Kaplan-Meier 生存曲线 + 置信区间", Statistical, "gpui-plot-kaplan-meier-grouped-confidence"),
    KaplanMeierGroupedConfidenceCensored => ("Kaplan-Meier Grouped + CI + Censored", "分组 Kaplan-Meier 生存曲线 + 置信区间 + 删失标记", Statistical, "gpui-plot-kaplan-meier-grouped-confidence-censored"),
    Ridgeline => ("Ridgeline", "多分布山脊图", Statistical, "gpui-plot-ridgeline"),
    DensityDots => ("Density Dots", "密度点图", Statistical, "gpui-plot-density-dots"),
    GroupedDensityDots => ("Grouped Density Dots", "分组密度点图", Statistical, "gpui-plot-grouped-density-dots"),
    BoxChart => ("Box Chart", "箱体、中位数、上下须", Statistical, "gpui-plot-box-chart"),
    BoxScatter => ("Box Chart + Scatter", "箱线图叠加散点", Statistical, "gpui-plot-box-scatter"),
    BoxMean => ("Box Chart + Mean", "箱线图叠加均值", Statistical, "gpui-plot-box-mean"),
    BoxOutliers => ("Box Chart + Outliers", "箱线图叠加离群值", Statistical, "gpui-plot-box-outliers"),
    BoxMeanOutliers => ("Box Chart + Mean + Outliers", "箱线图叠加均值与离群值", Statistical, "gpui-plot-box-mean-outliers"),
    GroupedBox => ("Grouped Box", "多系列分组箱线图", Statistical, "gpui-plot-grouped-box"),
    GroupedBoxMean => ("Grouped Box + Mean", "分组箱线图 + 均值", Statistical, "gpui-plot-grouped-box-mean"),
    GroupedBoxOutliers => ("Grouped Box + Outliers", "分组箱线图 + 离群值", Statistical, "gpui-plot-grouped-box-outliers"),
    GroupedBoxMeanOutliers => ("Grouped Box + Mean + Outliers", "分组箱线图 + 均值 + 离群值", Statistical, "gpui-plot-grouped-box-mean-outliers"),
    GroupedBoxScatter => ("Grouped Box + Scatter", "分组箱线图 + 散点", Statistical, "gpui-plot-grouped-box-scatter"),
    GroupedBoxMeanScatter => ("Grouped Box + Mean + Scatter", "分组箱线图 + 均值 + 散点", Statistical, "gpui-plot-grouped-box-mean-scatter"),
    GroupedBoxOutliersScatter => ("Grouped Box + Outliers + Scatter", "分组箱线图 + 离群值 + 散点", Statistical, "gpui-plot-grouped-box-outliers-scatter"),
    GroupedBoxMeanOutliersScatter => ("Grouped Box + Mean + Outliers + Scatter", "分组箱线图 + 均值 + 离群值 + 散点", Statistical, "gpui-plot-grouped-box-mean-outliers-scatter"),
    GroupedBoxViolin => ("Grouped Box + Violin", "分组箱线图 + 小提琴", Statistical, "gpui-plot-grouped-box-violin"),
    GroupedBoxViolinScatter => ("Grouped Box + Violin + Scatter", "分组箱线图 + 小提琴 + 散点", Statistical, "gpui-plot-grouped-box-violin-scatter"),
    GroupedBoxMeanViolin => ("Grouped Box + Mean + Violin", "分组箱线图 + 均值 + 小提琴", Statistical, "gpui-plot-grouped-box-mean-violin"),
    GroupedBoxMeanViolinScatter => ("Grouped Box + Mean + Violin + Scatter", "分组箱线图 + 均值 + 小提琴 + 散点", Statistical, "gpui-plot-grouped-box-mean-violin-scatter"),
    GroupedBoxOutliersViolin => ("Grouped Box + Outliers + Violin", "分组箱线图 + 离群值 + 小提琴", Statistical, "gpui-plot-grouped-box-outliers-violin"),
    GroupedBoxMeanOutliersViolin => ("Grouped Box + Mean + Outliers + Violin", "分组箱线图 + 均值 + 离群值 + 小提琴", Statistical, "gpui-plot-grouped-box-mean-outliers-violin"),
    GroupedBoxOutliersViolinScatter => ("Grouped Box + Outliers + Violin + Scatter", "分组箱线图 + 离群值 + 小提琴 + 散点", Statistical, "gpui-plot-grouped-box-outliers-violin-scatter"),
    GroupedBoxMeanOutliersViolinScatter => ("Grouped Box + Mean + Outliers + Violin + Scatter", "分组箱线图 + 均值 + 离群值 + 小提琴 + 散点", Statistical, "gpui-plot-grouped-box-mean-outliers-violin-scatter"),
    BoxViolin => ("Box Chart + Violin", "箱线图叠加小提琴", Statistical, "gpui-plot-box-violin"),
    BoxMeanViolin => ("Box Chart + Mean + Violin", "箱线图叠加均值与小提琴", Statistical, "gpui-plot-box-mean-violin"),
    BoxViolinScatter => ("Box Chart + Violin + Scatter", "箱线图叠加小提琴与散点", Statistical, "gpui-plot-box-violin-scatter"),
    BoxMeanViolinScatter => ("Box Chart + Mean + Violin + Scatter", "箱线图叠加均值、小提琴与散点", Statistical, "gpui-plot-box-mean-violin-scatter"),
    BoxOutliersScatter => ("Box Chart + Outliers + Scatter", "箱线图叠加离群值与散点", Statistical, "gpui-plot-box-outliers-scatter"),
    BoxMeanOutliersScatter => ("Box Chart + Mean + Outliers + Scatter", "箱线图叠加均值、离群值与散点", Statistical, "gpui-plot-box-mean-outliers-scatter"),
    BoxOutliersViolin => ("Box Chart + Outliers + Violin", "箱线图叠加离群值与小提琴", Statistical, "gpui-plot-box-outliers-violin"),
    BoxMeanOutliersViolin => ("Box Chart + Mean + Outliers + Violin", "箱线图叠加均值、离群值与小提琴", Statistical, "gpui-plot-box-mean-outliers-violin"),
    BoxOutliersViolinScatter => ("Box Chart + Outliers + Violin + Scatter", "箱线图叠加离群值、小提琴与散点", Statistical, "gpui-plot-box-outliers-violin-scatter"),
    BoxMeanOutliersViolinScatter => ("Box Chart + Mean + Outliers + Violin + Scatter", "箱线图叠加均值、离群值、小提琴与散点", Statistical, "gpui-plot-box-mean-outliers-violin-scatter"),
    ProbabilityPlot => ("Probability Plot", "正态概率图", Statistical, "gpui-plot-probability-plot"),
    GroupedProbabilityPlot => ("Grouped Probability Plot", "分组正态概率图", Statistical, "gpui-plot-grouped-probability-plot"),
    Parallel => ("Parallel Coordinates", "平行坐标图", Statistical, "gpui-plot-parallel"),
    RowLine => ("Row-wise Line Series", "行式折线图", Statistical, "gpui-plot-row-line"),
    Andrews => ("Andrews Plot", "Andrews 曲线图", Statistical, "gpui-plot-andrews"),
    Heatmap => ("Heatmap", "矩阵热力图", Statistical, "gpui-plot-heatmap"),
    HeatmapLabels => ("Heatmap + Labels", "带数值标签的热力图", Statistical, "gpui-plot-heatmap-labels"),
    PolarHeatmap => ("Polar Heatmap", "极坐标热图", Statistical, "gpui-plot-polar-heatmap"),
    PolarHeatmapContour => ("Polar Heatmap + Contour", "极坐标热图 + 等高线", Statistical, "gpui-plot-polar-heatmap-contour"),
    PolarHeatmapScatter => ("Polar Heatmap + Scatter", "极坐标热图 + 散点", Statistical, "gpui-plot-polar-heatmap-scatter"),
    PolarContour => ("Polar Contour", "极坐标等高线", Statistical, "gpui-plot-polar-contour"),
    PolarContourScatter => ("Polar Contour + Scatter", "极坐标等高线 + 散点", Statistical, "gpui-plot-polar-contour-scatter"),
    HeatmapXYZ => ("Heatmap from XYZ", "XYZ 数据热图", Statistical, "gpui-plot-heatmap-xyz"),
    BubbleMatrixXYZ => ("Bubble Matrix from XYZ", "XYZ 数据气泡矩阵", Statistical, "gpui-plot-bubble-matrix-xyz"),
    PolarHeatmapXYZ => ("Polar Heatmap from XYZ", "XYZ 数据极坐标热图", Statistical, "gpui-plot-polar-heatmap-xyz"),
    WindroseXYZ => ("Windrose from XYZ", "XYZ 数据风向玫瑰图", Statistical, "gpui-plot-windrose-xyz"),
    Windrose => ("Windrose", "风向玫瑰图", Statistical, "gpui-plot-windrose"),
    StackedHistogram => ("Stacked Histogram", "堆叠直方图", Statistical, "gpui-plot-stacked-histogram"),
    StackedHistogram100 => ("Stacked Histogram 100%", "100% 堆叠直方图", Statistical, "gpui-plot-stacked-histogram-100"),
    BubbleMatrix => ("Bubble Matrix", "矩阵气泡图", Statistical, "gpui-plot-bubble-matrix"),
    ContourColorFill => ("Contour - Color Fill", "矩阵等高线彩色填充", Contour, "gpui-plot-contour-color-fill"),
    ContourXYZ => ("Contour from XYZ", "XYZ 数据等高线", Contour, "gpui-plot-contour-xyz"),
    ContourLabels => ("Contour - Labels", "带等级标签的等高线", Contour, "gpui-plot-contour-labels"),
    ContourLines => ("Contour - Lines", "仅等高线，不填充", Contour, "gpui-plot-contour-lines"),
    ContourProfile => ("Contour - Profile", "沿矩阵行的剖面线", Contour, "gpui-plot-contour-profile"),
    ColorMapSurface3D => ("3D Color Map Surface", "3D 颜色映射曲面", ThreeD, "gpui-plot-color-map-surface-3d"),
    ColorMapSurfaceContour => ("3D Color Map Surface + Contour", "3D 颜色映射曲面 + 底面投影", ThreeD, "gpui-plot-color-map-surface-contour"),
    Wireframe3D => ("3D Wire Frame", "3D 线框曲面", ThreeD, "gpui-plot-wireframe-3d"),
    Scatter3D => ("3D Scatter", "3D 散点图", ThreeD, "gpui-plot-scatter-3d"),
    Bubble3D => ("3D Bubble", "3D 气泡图", ThreeD, "gpui-plot-bubble-3d"),
    Bubble3DDrop => ("3D Bubble + Drop Lines", "3D 气泡 + 垂直投影线", ThreeD, "gpui-plot-bubble-3d-drop"),
    Bubble3DError => ("3D Bubble + Error", "3D 气泡 + Z 误差条", ThreeD, "gpui-plot-bubble-3d-error"),
    Bubble3DErrorDrop => ("3D Bubble + Error + Drop Lines", "3D 气泡 + Z 误差条 + 垂直投影线", ThreeD, "gpui-plot-bubble-3d-error-drop"),
    Scatter3DDrop => ("3D Scatter + Drop Lines", "3D 散点 + 垂直投影线", ThreeD, "gpui-plot-scatter-3d-drop"),
    Scatter3DError => ("3D Scatter + Error", "3D 散点 + Z 误差条", ThreeD, "gpui-plot-scatter-3d-error"),
    Scatter3DErrorDrop => ("3D Scatter + Error + Drop Lines", "3D 散点 + Z 误差条 + 垂直投影线", ThreeD, "gpui-plot-scatter-3d-error-drop"),
    Histogram3D => ("3D Histogram", "3D 直方图", ThreeD, "gpui-plot-histogram-3d"),
    Line3D => ("3D Line", "3D 折线图", ThreeD, "gpui-plot-line-3d"),
    Line3DSymbol => ("3D Line + Symbol", "3D 折线图 + 数据点", ThreeD, "gpui-plot-line-3d-symbol"),
    Line3DError => ("3D Line + Error", "3D 折线 + Z 误差条", ThreeD, "gpui-plot-line-3d-error"),
    Line3DErrorDrop => ("3D Line + Error + Drop Lines", "3D 折线 + Z 误差条 + 垂直投影线", ThreeD, "gpui-plot-line-3d-error-drop"),
    Line3DDrop => ("3D Line + Drop Lines", "3D 折线 + 垂直投影线", ThreeD, "gpui-plot-line-3d-drop"),
    Line3DSymbolError => ("3D Line + Symbol + Error", "3D 折线 + 数据点 + Z 误差条", ThreeD, "gpui-plot-line-3d-symbol-error"),
    Line3DSymbolDrop => ("3D Line + Symbol + Drop Lines", "3D 折线 + 数据点 + 垂直投影线", ThreeD, "gpui-plot-line-3d-symbol-drop"),
    Line3DSymbolErrorDrop => ("3D Line + Symbol + Error + Drop Lines", "3D 折线 + 数据点 + Z 误差条 + 垂直投影线", ThreeD, "gpui-plot-line-3d-symbol-error-drop"),
    Bars3D => ("3D Bars", "3D 柱状图", ThreeD, "gpui-plot-bars-3d"),
    Bars3DError => ("3D Bars + Error", "3D 柱状图 + 误差", ThreeD, "gpui-plot-bars-3d-error"),
    Bars3DDrop => ("3D Bars + Drop Lines", "3D 柱状图 + 垂直投影线", ThreeD, "gpui-plot-bars-3d-drop"),
    Bars3DErrorDrop => ("3D Bars + Error + Drop Lines", "3D 柱状图 + 误差 + 垂直投影线", ThreeD, "gpui-plot-bars-3d-error-drop"),
    Column3D => ("3D Column", "3D 柱形图", ThreeD, "gpui-plot-column-3d"),
    Column3DError => ("3D Column + Error", "3D 柱形图 + 误差", ThreeD, "gpui-plot-column-3d-error"),
    Column3DDrop => ("3D Column + Drop Lines", "3D 柱形图 + 垂直投影线", ThreeD, "gpui-plot-column-3d-drop"),
    Column3DErrorDrop => ("3D Column + Error + Drop Lines", "3D 柱形图 + 误差 + 垂直投影线", ThreeD, "gpui-plot-column-3d-error-drop"),
    StackedBars3D => ("3D Stacked Column", "3D 堆叠柱形图", ThreeD, "gpui-plot-stacked-bars-3d"),
    Waterfall3D => ("3D Waterfall", "3D 瀑布图", ThreeD, "gpui-plot-waterfall-3d"),
    Area3D => ("3D Area", "3D 面积图", ThreeD, "gpui-plot-area-3d"),
    FloatingBars3D => ("3D XYZ Floating Bar", "3D XYZ 浮动柱", ThreeD, "gpui-plot-floating-bars-3d"),
    SurfaceXYZ => ("3D Surface from XYZ", "3D 曲面（XYZ 数据）", ThreeD, "gpui-plot-surface-xyz"),
    StackedHeatmap3D => ("3D Stacked Heatmap", "3D 堆叠热图", ThreeD, "gpui-plot-stacked-heatmap-3d"),
    StackedSurface3D => ("3D Stacked Surface", "3D 堆叠曲面", ThreeD, "gpui-plot-stacked-surface-3d"),
    Function3D => ("3D Function", "3D 函数曲面", ThreeD, "gpui-plot-function-3d"),
    Parametric3D => ("3D Parametric Function", "3D 参数曲面", ThreeD, "gpui-plot-parametric-3d"),
    Ternary3DSurface => ("3D Ternary Colormap Surface", "3D 三元颜色映射曲面", ThreeD, "gpui-plot-ternary-3d-surface"),
    Ternary3DSurfaceContour => ("3D Ternary Surface + Contour", "3D 三元曲面 + 底面投影", ThreeD, "gpui-plot-ternary-3d-surface-contour"),
    Vector3D => ("3D Vector", "3D 向量图", ThreeD, "gpui-plot-vector-3d"),
    Ribbon3D => ("3D Ribbons", "3D 缎带图", ThreeD, "gpui-plot-ribbon-3d"),
    Walls3D => ("3D Walls", "3D 墙面图", ThreeD, "gpui-plot-walls-3d"),
    Vector => ("Vector", "起点 / 终点向量", Specialized, "gpui-plot-vector"),
    VectorAngle => ("Vector XYAM", "起点 + 角度 / 长度向量", Specialized, "gpui-plot-vector-angle"),
    Radar => ("Radar", "多轴雷达图 / Spider Plot", Specialized, "gpui-plot-radar"),
    RadarFilled => ("Radar Filled", "填充多系列雷达图", Specialized, "gpui-plot-radar-filled"),
    RadarScatter => ("Radar Scatter", "雷达散点图", Specialized, "gpui-plot-radar-scatter"),
    RadarLine => ("Radar Line", "雷达折线图", Specialized, "gpui-plot-radar-line"),
    RadarFilledScatter => ("Radar Filled Scatter", "填充雷达散点图", Specialized, "gpui-plot-radar-filled-scatter"),
    RadarFilledLine => ("Radar Filled Line", "填充雷达折线图", Specialized, "gpui-plot-radar-filled-line"),
    Polar => ("Polar", "极坐标折线 r(theta)", Specialized, "gpui-plot-polar"),
    PolarScatter => ("Polar Scatter", "极坐标散点", Specialized, "gpui-plot-polar-scatter"),
    PolarSymbol => ("Polar Line + Symbol", "极坐标折线 + 标记", Specialized, "gpui-plot-polar-symbol"),
    PolarBar => ("Polar Bar", "极坐标柱状图", Specialized, "gpui-plot-polar-bar"),
    PolarBarLine => ("Polar Bar + Line", "极坐标柱状图 + 折线", Specialized, "gpui-plot-polar-bar-line"),
    PolarBarScatter => ("Polar Bar + Scatter", "极坐标柱状图 + 散点", Specialized, "gpui-plot-polar-bar-scatter"),
    PolarBarArea => ("Polar Bar + Area", "极坐标柱状图 + 面积", Specialized, "gpui-plot-polar-bar-area"),
    PolarBarLineScatter => ("Polar Bar + Line + Scatter", "极坐标柱状图 + 折线 + 散点", Specialized, "gpui-plot-polar-bar-line-scatter"),
    PolarBarAreaLine => ("Polar Bar + Area + Line", "极坐标柱状图 + 面积 + 折线", Specialized, "gpui-plot-polar-bar-area-line"),
    PolarBarAreaScatter => ("Polar Bar + Area + Scatter", "极坐标柱状图 + 面积 + 散点", Specialized, "gpui-plot-polar-bar-area-scatter"),
    PolarBarAreaLineScatter => ("Polar Bar + Area + Line + Scatter", "极坐标柱状图 + 面积 + 折线 + 散点", Specialized, "gpui-plot-polar-bar-area-line-scatter"),
    PolarArea => ("Polar Area", "极坐标面积图", Specialized, "gpui-plot-polar-area"),
    PolarAreaSymbol => ("Polar Area + Symbol", "极坐标面积图 + 标记", Specialized, "gpui-plot-polar-area-symbol"),
    PolarAreaLine => ("Polar Area + Line", "极坐标面积图 + 折线", Specialized, "gpui-plot-polar-area-line"),
    PolarAreaLineSymbol => ("Polar Area + Line + Symbol", "极坐标面积图 + 折线 + 标记", Specialized, "gpui-plot-polar-area-line-symbol"),
    PolarQuiver => ("Polar Quiver", "极坐标矢量图", Specialized, "gpui-plot-polar-quiver"),
    Ternary => ("Ternary", "三元图", Specialized, "gpui-plot-ternary"),
    TernaryScatter => ("Ternary Scatter", "三元散点", Specialized, "gpui-plot-ternary-scatter"),
    Ternary3D => ("3D Ternary Scatter", "3D 三元散点", Specialized, "gpui-plot-ternary-3d"),
    Ternary3DLine => ("3D Ternary Trajectory", "3D 三元轨迹", Specialized, "gpui-plot-ternary-3d-line"),
    Ternary3DError => ("3D Ternary Scatter + Error", "3D 三元散点 + Z 误差", Specialized, "gpui-plot-ternary-3d-error"),
    Ternary3DLineError => ("3D Ternary Trajectory + Error", "3D 三元轨迹 + Z 误差", Specialized, "gpui-plot-ternary-3d-line-error"),
    Ternary3DDrop => ("3D Ternary Scatter + Drop Lines", "3D 三元散点 + 垂线", Specialized, "gpui-plot-ternary-3d-drop"),
    Ternary3DLineDrop => ("3D Ternary Trajectory + Drop Lines", "3D 三元轨迹 + 垂线", Specialized, "gpui-plot-ternary-3d-line-drop"),
    Ternary3DLineErrorDrop => ("3D Ternary Trajectory + Error + Drop", "3D 三元轨迹 + 误差 + 垂线", Specialized, "gpui-plot-ternary-3d-line-error-drop"),
    Ternary3DErrorDrop => ("3D Ternary Scatter + Error + Drop", "3D 三元散点 + 误差 + 垂线", Specialized, "gpui-plot-ternary-3d-error-drop"),
    Candlestick => ("Candlestick", "OHLC / K 线图", Specialized, "gpui-plot-candlestick"),
    HighLowClose => ("High-Low-Close", "高-低-收盘图", Specialized, "gpui-plot-high-low-close"),
    Bullet => ("Bullet", "目标值和区间 Bullet 图", Specialized, "gpui-plot-bullet"),
    Waterfall => ("Waterfall", "带累计基线的瀑布图", BarPieArea, "gpui-plot-waterfall"),
    Bridge => ("Bridge", "带总值的桥梁图", BarPieArea, "gpui-plot-bridge"),
    StackedBridge => ("Stacked Bridge", "多系列堆叠桥梁图", BarPieArea, "gpui-plot-stacked-bridge"),
    HorizontalBridge => ("Horizontal Bridge", "水平桥梁图", BarPieArea, "gpui-plot-horizontal-bridge"),
    StackedTotalBridge => ("Stacked Total Bridge", "堆叠总计桥梁图", BarPieArea, "gpui-plot-stacked-total-bridge"),
    HorizontalStackedBridge => ("Horizontal Stacked Bridge", "水平堆叠桥梁图", BarPieArea, "gpui-plot-horizontal-stacked-bridge"),
    HorizontalStackedTotalBridge => ("Horizontal Stacked Total Bridge", "水平堆叠总计桥梁图", BarPieArea, "gpui-plot-horizontal-stacked-total-bridge"),
    Gantt => ("Gantt", "任务条时间线", Specialized, "gpui-plot-gantt"),
    FloatingColumn => ("Floating Column", "从下限到上限的浮动柱", BarPieArea, "gpui-plot-floating-column"),
    RangeBar => ("Range Bar", "水平区间条", BarPieArea, "gpui-plot-range-bar"),
    PlotImage => ("PlotImage", "坐标域图像", Specialized, "gpui-plot-plot-image"),
    Polygon => ("Polygon", "多边形", Specialized, "gpui-plot-polygon"),
    Text => ("Text", "图内文字", Annotation, "gpui-plot-text"),
    HLine => ("HLine", "水平参考线", Annotation, "gpui-plot-hline"),
    VLine => ("VLine", "垂直参考线", Annotation, "gpui-plot-vline"),
    Span => ("Span", "区间高亮", Annotation, "gpui-plot-span"),
    GroupedColumn => ("Grouped Column", "多系列分组柱状图", BarPieArea, "gpui-plot-grouped-column"),
    GroupedBar => ("Grouped Bar", "多系列分组条形图", BarPieArea, "gpui-plot-grouped-bar"),
    GroupedColumnError => ("Grouped Column + Error", "多系列分组柱状图 + 误差", BarPieArea, "gpui-plot-grouped-column-error"),
    GroupedBarError => ("Grouped Bar + Error", "多系列分组条形图 + 误差", BarPieArea, "gpui-plot-grouped-bar-error"),
    GroupedColumnErrorScatter => ("Grouped Column + Error + Scatter", "多系列分组柱状图 + 误差 + 散点", BarPieArea, "gpui-plot-grouped-column-error-scatter"),
    GroupedBarErrorScatter => ("Grouped Bar + Error + Scatter", "多系列分组条形图 + 误差 + 散点", BarPieArea, "gpui-plot-grouped-bar-error-scatter"),
    GroupedColumnErrorLine => ("Grouped Column + Error + Line", "多系列分组柱状图 + 误差 + 折线", BarPieArea, "gpui-plot-grouped-column-error-line"),
    GroupedColumnErrorLineSymbol => ("Grouped Column + Error + Line + Symbol", "多系列分组柱状图 + 误差 + 折线 + 符号", BarPieArea, "gpui-plot-grouped-column-error-line-symbol"),
    GroupedBarErrorLine => ("Grouped Bar + Error + Line", "多系列分组条形图 + 误差 + 折线", BarPieArea, "gpui-plot-grouped-bar-error-line"),
    GroupedBarErrorLineSymbol => ("Grouped Bar + Error + Line + Symbol", "多系列分组条形图 + 误差 + 折线 + 符号", BarPieArea, "gpui-plot-grouped-bar-error-line-symbol"),
    GroupedColumnErrorScatterLine => ("Grouped Column + Error + Scatter + Line", "多系列分组柱状图 + 误差 + 散点 + 折线", BarPieArea, "gpui-plot-grouped-column-error-scatter-line"),
    GroupedColumnErrorScatterLineSymbol => ("Grouped Column + Error + Scatter + Line + Symbol", "多系列分组柱状图 + 误差 + 散点 + 折线 + 符号", BarPieArea, "gpui-plot-grouped-column-error-scatter-line-symbol"),
    GroupedBarErrorScatterLine => ("Grouped Bar + Error + Scatter + Line", "多系列分组条形图 + 误差 + 散点 + 折线", BarPieArea, "gpui-plot-grouped-bar-error-scatter-line"),
    GroupedBarErrorScatterLineSymbol => ("Grouped Bar + Error + Scatter + Line + Symbol", "多系列分组条形图 + 误差 + 散点 + 折线 + 符号", BarPieArea, "gpui-plot-grouped-bar-error-scatter-line-symbol"),
    GroupedLine => ("Grouped Line", "多系列分组折线图", Basic2D, "gpui-plot-grouped-line"),
    GroupedLineSymbol => ("Grouped Line + Symbol", "多系列分组折线图 + 符号", Basic2D, "gpui-plot-grouped-line-symbol"),
    GroupedLineErrorY => ("Grouped Line + Y Error", "多系列分组折线图 + Y 误差", Basic2D, "gpui-plot-grouped-line-error-y"),
    GroupedLineErrorX => ("Grouped Line + X Error", "多系列分组折线图 + X 误差", Basic2D, "gpui-plot-grouped-line-error-x"),
    GroupedLineErrorXY => ("Grouped Line + XY Error", "多系列分组折线图 + XY 误差", Basic2D, "gpui-plot-grouped-line-error-xy"),
    GroupedHorizontalStep => ("Grouped Horizontal Step", "多系列分组水平阶跃图", Basic2D, "gpui-plot-grouped-horizontal-step"),
    GroupedVerticalStep => ("Grouped Vertical Step", "多系列分组垂直阶跃图", Basic2D, "gpui-plot-grouped-vertical-step"),
    GroupedSpline => ("Grouped Spline", "多系列分组样条图", Basic2D, "gpui-plot-grouped-spline"),
    GroupedHorizontalStepSymbol => ("Grouped Horizontal Step + Symbol", "多系列分组水平阶跃图 + 符号", Basic2D, "gpui-plot-grouped-horizontal-step-symbol"),
    GroupedVerticalStepSymbol => ("Grouped Vertical Step + Symbol", "多系列分组垂直阶跃图 + 符号", Basic2D, "gpui-plot-grouped-vertical-step-symbol"),
    GroupedSplineSymbol => ("Grouped Spline + Symbol", "多系列分组样条图 + 符号", Basic2D, "gpui-plot-grouped-spline-symbol"),
    GroupedScatter => ("Grouped Scatter", "多系列分组散点图", Basic2D, "gpui-plot-grouped-scatter"),
    GroupedScatterErrorY => ("Grouped Scatter + Y Error", "多系列分组散点图 + Y 误差", Basic2D, "gpui-plot-grouped-scatter-error-y"),
    GroupedScatterErrorX => ("Grouped Scatter + X Error", "多系列分组散点图 + X 误差", Basic2D, "gpui-plot-grouped-scatter-error-x"),
    GroupedScatterErrorXY => ("Grouped Scatter + XY Error", "多系列分组散点图 + XY 误差", Basic2D, "gpui-plot-grouped-scatter-error-xy"),
    GroupedScatterLine => ("Grouped Scatter + Line", "多系列分组散点图 + 折线", Basic2D, "gpui-plot-grouped-scatter-line"),
    GroupedScatterErrorYLine => ("Grouped Scatter + Y Error + Line", "多系列分组散点图 + Y 误差 + 折线", Basic2D, "gpui-plot-grouped-scatter-error-y-line"),
    GroupedScatterErrorXLine => ("Grouped Scatter + X Error + Line", "多系列分组散点图 + X 误差 + 折线", Basic2D, "gpui-plot-grouped-scatter-error-x-line"),
    GroupedScatterErrorXYLine => ("Grouped Scatter + XY Error + Line", "多系列分组散点图 + XY 误差 + 折线", Basic2D, "gpui-plot-grouped-scatter-error-xy-line"),
    GroupedRug => ("Grouped Rug", "多系列分组 Rug 图", Specialized, "gpui-plot-grouped-rug"),
    BumpChart => ("Bump Chart", "排名变化图", Specialized, "gpui-plot-bump-chart"),
    MosaicPlot => ("Mosaic Plot", "马赛克图", Specialized, "gpui-plot-mosaic-plot"),
    Streamgraph => ("Streamgraph", "河流图", Specialized, "gpui-plot-streamgraph"),
    FunnelChart => ("Funnel Chart", "漏斗图", Specialized, "gpui-plot-funnel-chart"),
    PyramidChart => ("Pyramid Chart", "金字塔图", Specialized, "gpui-plot-pyramid-chart"),
    GaugeChart => ("Gauge Chart", "仪表盘图", Specialized, "gpui-plot-gauge-chart"),
    GroupedArea => ("Grouped Area", "多系列分组面积图", BarPieArea, "gpui-plot-grouped-area"),
    GroupedAreaLine => ("Grouped Area + Line", "多系列分组面积图 + 折线", BarPieArea, "gpui-plot-grouped-area-line"),
    GroupedAreaLineSymbol => ("Grouped Area + Line + Symbol", "多系列分组面积图 + 折线 + 符号", BarPieArea, "gpui-plot-grouped-area-line-symbol"),
    GroupedAreaScatter => ("Grouped Area + Scatter", "多系列分组面积图 + 散点", BarPieArea, "gpui-plot-grouped-area-scatter"),
    GroupedAreaScatterLine => ("Grouped Area + Scatter + Line", "多系列分组面积图 + 散点 + 折线", BarPieArea, "gpui-plot-grouped-area-scatter-line"),
    Rug => ("Rug", "边缘刻度图", Specialized, "gpui-plot-rug"),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `catalog_is_stable_and_unique` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn catalog_is_stable_and_unique() {
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for graph_type in GraphType::ALL {
            assert!(ids.insert(graph_type.element_id()));
            assert!(names.insert(graph_type.name()));
            assert!(graph_type.element_id().starts_with("gpui-plot-"));
            assert!(!graph_type.name().is_empty());
            assert!(!graph_type.description().is_empty());
        }
        assert_eq!(GraphType::ALL.len(), 345);
    }

    /// 功能：验证 `catalog_covers_all_categories` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn catalog_covers_all_categories() {
        let mut total = 0;
        for category in GraphCategory::ALL {
            let count = GraphType::ALL
                .iter()
                .filter(|graph_type| graph_type.category() == category)
                .count();
            assert!(count > 0, "category {} is empty", category.name());
            total += count;
        }
        assert_eq!(total, GraphType::ALL.len());
    }
}
