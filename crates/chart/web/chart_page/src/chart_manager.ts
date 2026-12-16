import * as echarts from 'echarts';
import type { EChartsOption } from 'echarts';
import type { ChartId, ChartTheme, WebEvent } from './protocol';
import { registerEwfuseTheme, resolveThemeName } from './theme';

/** 单个 ECharts 实例的生命周期管理。 */
export class ChartManager {
  private readonly container: HTMLElement;
  private chart: echarts.ECharts | null = null;
  private theme: ChartTheme = 'auto';
  private visible = true;
  private listeners: Array<(event: WebEvent) => void> = [];
  private firstRenderMs: number | null = null;
  private createdAt = performance.now();

  constructor(container: HTMLElement) {
    this.container = container;
  }

  onEvent(listener: (event: WebEvent) => void): () => void {
    this.listeners.push(listener);
    return () => {
      this.listeners = this.listeners.filter((item) => item !== listener);
    };
  }

  ensure(): echarts.ECharts {
    if (this.chart) {
      return this.chart;
    }
    this.createdAt = performance.now();
    registerEwfuseTheme();
    this.chart = echarts.init(this.container, resolveThemeName(this.theme), {
      renderer: 'canvas',
      useDirtyRect: true,
    });
    this.chart.on('click', (params) => {
      this.emit({
        type: 'chart_clicked',
        chart_id: this.chartId(),
        series_index: typeof params.seriesIndex === 'number' ? params.seriesIndex : null,
        data_index: typeof params.dataIndex === 'number' ? params.dataIndex : null,
        value: params.value,
      });
    });
    this.chart.on('datazoom', () => {
      if (!this.chart) return;
      const option = this.chart.getOption() as { dataZoom?: Array<{ start?: number; end?: number }> };
      const zoom = option.dataZoom?.[0];
      this.emit({
        type: 'data_zoom',
        chart_id: this.chartId(),
        start: zoom?.start ?? 0,
        end: zoom?.end ?? 100,
      });
    });
    return this.chart;
  }

  chartId(): ChartId {
    return this.container.dataset.chartId ?? 'chart';
  }

  setTheme(theme: ChartTheme): void {
    this.theme = theme;
    if (this.chart) {
      this.chart.dispose();
      this.chart = null;
      this.ensure();
    }
  }

  setVisible(visible: boolean): void {
    this.visible = visible;
    if (!visible) {
      this.chart?.clear();
    }
  }

  setOption(option: unknown, notMerge = true): void {
    const chart = this.ensure();
    chart.setOption(option as EChartsOption, { notMerge });
    this.firstRenderMs = performance.now() - this.createdAt;
    this.emit({ type: 'rendered', chart_id: this.chartId() });
    this.emit({
      type: 'metrics',
      first_render_ms: this.firstRenderMs,
      frame_ms: null,
      visible_charts: this.visible ? 1 : 0,
    });
  }

  updateOption(option: unknown): void {
    this.ensure().setOption(option as EChartsOption, { notMerge: false });
  }

  setData(data: unknown): void {
    this.ensure().setOption({ dataset: { source: data } } as EChartsOption, {
      notMerge: false,
    });
  }

  resize(width?: number, height?: number): void {
    if (!this.chart) return;
    this.chart.resize({
      width,
      height,
    });
  }

  dispose(): void {
    this.chart?.dispose();
    this.chart = null;
  }

  isVisible(): boolean {
    return this.visible;
  }

  private emit(event: WebEvent): void {
    for (const listener of this.listeners) {
      listener(event);
    }
  }
}
