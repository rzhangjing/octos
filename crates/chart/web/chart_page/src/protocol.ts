export type ChartId = string;

export type ChartTheme = 'light' | 'dark' | 'auto';

export interface ChartRoute {
  id: ChartId;
  title: string;
  kind?: 'line' | 'bar' | 'scatter' | 'pie' | 'gauge' | 'heatmap' | 'custom';
  dataset?: string | null;
}

export type HostCommand =
  | { type: 'init'; route?: ChartRoute | null; theme: ChartTheme }
  | { type: 'set_route'; route: ChartRoute }
  | { type: 'set_option'; chart_id: ChartId; option: unknown; not_merge: boolean }
  | { type: 'update_option'; chart_id: ChartId; option: unknown }
  | { type: 'set_data'; chart_id: ChartId; data: unknown }
  | { type: 'resize'; chart_id: ChartId; width: number; height: number }
  | { type: 'set_theme'; theme: ChartTheme }
  | { type: 'set_visibility'; chart_id: ChartId; visible: boolean }
  | { type: 'dispose'; chart_id: ChartId }
  | { type: 'shutdown' };

export type WebEvent =
  | { type: 'ready' }
  | { type: 'rendered'; chart_id: ChartId }
  | {
      type: 'chart_clicked';
      chart_id: ChartId;
      series_index?: number | null;
      data_index?: number | null;
      value?: unknown;
    }
  | { type: 'brush_selected'; chart_id: ChartId; selected: unknown }
  | { type: 'data_zoom'; chart_id: ChartId; start: number; end: number }
  | { type: 'request_data'; chart_id: ChartId; dataset?: string | null }
  | { type: 'error'; chart_id?: ChartId | null; message: string }
  | {
      type: 'metrics';
      first_render_ms?: number | null;
      frame_ms?: number | null;
      visible_charts: number;
    };
