import { ChartManager } from './chart_manager';
import type { ChartId, WebEvent } from './protocol';

interface PoolEntry {
  container: HTMLElement;
  manager: ChartManager;
}

/**
 * 可见图表实例池。
 *
 * 1000 个路由页面不会创建 1000 个 ECharts 实例；同一屏幕只保留
 * 当前可见的实例，离屏图表通过 dispose 回收。
 */
export class ChartPool {
  private readonly entries = new Map<ChartId, PoolEntry>();
  private readonly maxVisible: number;

  constructor(maxVisible: number) {
    this.maxVisible = Math.max(1, maxVisible);
  }

  get size(): number {
    return this.entries.size;
  }

  getOrCreate(
    chartId: ChartId,
    container: HTMLElement,
    onEvent: (event: WebEvent) => void,
  ): ChartManager {
    const existing = this.entries.get(chartId);
    if (existing) {
      return existing.manager;
    }
    if (this.entries.size >= this.maxVisible) {
      const oldest = this.entries.keys().next().value;
      if (oldest !== undefined) {
        this.dispose(oldest);
      }
    }
    container.dataset.chartId = chartId;
    const manager = new ChartManager(container);
    manager.onEvent(onEvent);
    this.entries.set(chartId, { container, manager });
    return manager;
  }

  dispose(chartId: ChartId): void {
    const entry = this.entries.get(chartId);
    if (!entry) return;
    entry.manager.dispose();
    this.entries.delete(chartId);
  }

  retain(visibleIds: Set<ChartId>): void {
    for (const chartId of [...this.entries.keys()]) {
      if (!visibleIds.has(chartId)) {
        this.dispose(chartId);
      }
    }
  }

  disposeAll(): void {
    for (const chartId of [...this.entries.keys()]) {
      this.dispose(chartId);
    }
  }
}
