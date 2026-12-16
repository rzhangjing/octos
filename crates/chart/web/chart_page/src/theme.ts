import * as echarts from 'echarts';
import type { ChartTheme } from './protocol';

/** ECharts 中注册的 ewfuse 灰黑主题名。 */
export const EWFUSE_DARK_THEME = 'ewfuse-dark';
export const EWFUSE_LIGHT_THEME = 'ewfuse-light';

const EWFUSE_DARK_THEME_OPTION: Record<string, unknown> = {
  color: ['#4f8ff7', '#4ec9b0', '#ce9178', '#c586c0', '#dcdcaa', '#f48771'],
  backgroundColor: '#1e1e1e',
  textStyle: {
    color: '#d4d4d4',
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif',
  },
  title: {
    textStyle: {
      color: '#e6e6e6',
      fontWeight: 500,
    },
    subtextStyle: {
      color: '#a0a0a0',
    },
  },
  legend: {
    textStyle: {
      color: '#c8c8c8',
    },
  },
  tooltip: {
    backgroundColor: '#252526',
    borderColor: '#454545',
    borderWidth: 1,
    textStyle: {
      color: '#e6e6e6',
    },
    axisPointer: {
      lineStyle: {
        color: '#5a5a5a',
      },
      crossStyle: {
        color: '#5a5a5a',
      },
    },
  },
  grid: {
    borderColor: '#333333',
  },
  categoryAxis: {
    axisLine: {
      lineStyle: { color: '#4a4a4a' },
    },
    axisTick: {
      lineStyle: { color: '#4a4a4a' },
    },
    axisLabel: {
      color: '#b0b0b0',
    },
    splitLine: {
      lineStyle: { color: '#2d2d2d' },
    },
    splitArea: {
      areaStyle: {
        color: ['rgba(255,255,255,0.02)', 'rgba(255,255,255,0.01)'],
      },
    },
  },
  valueAxis: {
    axisLine: {
      lineStyle: { color: '#4a4a4a' },
    },
    axisTick: {
      lineStyle: { color: '#4a4a4a' },
    },
    axisLabel: {
      color: '#b0b0b0',
    },
    splitLine: {
      lineStyle: { color: '#2d2d2d' },
    },
    splitArea: {
      areaStyle: {
        color: ['rgba(255,255,255,0.02)', 'rgba(255,255,255,0.01)'],
      },
    },
  },
  logAxis: {
    axisLine: {
      lineStyle: { color: '#4a4a4a' },
    },
    axisLabel: {
      color: '#b0b0b0',
    },
    splitLine: {
      lineStyle: { color: '#2d2d2d' },
    },
  },
  timeAxis: {
    axisLine: {
      lineStyle: { color: '#4a4a4a' },
    },
    axisLabel: {
      color: '#b0b0b0',
    },
    splitLine: {
      lineStyle: { color: '#2d2d2d' },
    },
  },
  line: {
    lineStyle: {
      width: 2,
    },
    symbol: 'circle',
    symbolSize: 6,
  },
  dataZoom: {
    fillerColor: 'rgba(79, 143, 247, 0.16)',
    borderColor: '#3e3e3e',
    handleStyle: {
      color: '#4f8ff7',
      borderColor: '#4f8ff7',
    },
    textStyle: {
      color: '#a0a0a0',
    },
  },
};

const EWFUSE_LIGHT_THEME_OPTION: Record<string, unknown> = {
  color: ['#2f6feb', '#2e8b57', '#c46a1b', '#8f4ab8', '#8a7a00', '#c0392b'],
  backgroundColor: '#ffffff',
  textStyle: {
    color: '#333333',
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif',
  },
  title: {
    textStyle: {
      color: '#1f1f1f',
      fontWeight: 500,
    },
    subtextStyle: {
      color: '#666666',
    },
  },
  legend: {
    textStyle: {
      color: '#444444',
    },
  },
  tooltip: {
    backgroundColor: '#ffffff',
    borderColor: '#cccccc',
    borderWidth: 1,
    textStyle: {
      color: '#333333',
    },
    axisPointer: {
      lineStyle: {
        color: '#999999',
      },
      crossStyle: {
        color: '#999999',
      },
    },
  },
  grid: {
    borderColor: '#dddddd',
  },
  categoryAxis: {
    axisLine: {
      lineStyle: { color: '#999999' },
    },
    axisTick: {
      lineStyle: { color: '#999999' },
    },
    axisLabel: {
      color: '#555555',
    },
    splitLine: {
      lineStyle: { color: '#e5e5e5' },
    },
    splitArea: {
      areaStyle: {
        color: ['rgba(0,0,0,0.01)', 'rgba(0,0,0,0.02)'],
      },
    },
  },
  valueAxis: {
    axisLine: {
      lineStyle: { color: '#999999' },
    },
    axisTick: {
      lineStyle: { color: '#999999' },
    },
    axisLabel: {
      color: '#555555',
    },
    splitLine: {
      lineStyle: { color: '#e5e5e5' },
    },
    splitArea: {
      areaStyle: {
        color: ['rgba(0,0,0,0.01)', 'rgba(0,0,0,0.02)'],
      },
    },
  },
  logAxis: {
    axisLine: {
      lineStyle: { color: '#999999' },
    },
    axisLabel: {
      color: '#555555',
    },
    splitLine: {
      lineStyle: { color: '#e5e5e5' },
    },
  },
  timeAxis: {
    axisLine: {
      lineStyle: { color: '#999999' },
    },
    axisLabel: {
      color: '#555555',
    },
    splitLine: {
      lineStyle: { color: '#e5e5e5' },
    },
  },
  line: {
    lineStyle: {
      width: 2,
    },
    symbol: 'circle',
    symbolSize: 6,
  },
  dataZoom: {
    fillerColor: 'rgba(47, 111, 235, 0.12)',
    borderColor: '#cccccc',
    handleStyle: {
      color: '#2f6feb',
      borderColor: '#2f6feb',
    },
    textStyle: {
      color: '#555555',
    },
  },
};

let registered = false;

/** 注册一次 ewfuse 灰黑主题。 */
export function registerEwfuseTheme(): void {
  if (registered) {
    return;
  }
  echarts.registerTheme(EWFUSE_DARK_THEME, EWFUSE_DARK_THEME_OPTION);
  echarts.registerTheme(EWFUSE_LIGHT_THEME, EWFUSE_LIGHT_THEME_OPTION);
  registered = true;
}

/** 把页面主题值解析成 ECharts 主题名。Auto 默认使用灰黑主题。 */
export function resolveThemeName(theme: ChartTheme): string | undefined {
  return theme === 'light' ? EWFUSE_LIGHT_THEME : EWFUSE_DARK_THEME;
}
