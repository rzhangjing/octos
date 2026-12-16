import type { ChartId } from './protocol';

/** 计算当前滚动位置下需要挂载的图表 ID。 */
export class VirtualGrid {
  private readonly ids: ChartId[];
  private readonly rowHeight: number;
  private readonly visibleRows: number;

  constructor(ids: ChartId[], rowHeight: number, visibleRows: number) {
    this.ids = ids;
    this.rowHeight = Math.max(1, rowHeight);
    this.visibleRows = Math.max(1, visibleRows);
  }

  visible(scrollTop: number, overscan = 1): ChartId[] {
    const start = Math.max(0, Math.floor(scrollTop / this.rowHeight) - overscan);
    const end = Math.min(
      this.ids.length,
      start + this.visibleRows + overscan * 2,
    );
    return this.ids.slice(start, end);
  }

  totalRows(): number {
    return this.ids.length;
  }

  contentHeight(): number {
    return this.ids.length * this.rowHeight;
  }
}
