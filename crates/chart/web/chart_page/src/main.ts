import './styles.css';
import { ChartManager } from './chart_manager';
import { registerHostHandler, sendEvent } from './bridge';
import type { HostCommand } from './protocol';

const root = document.getElementById('chart-root');
if (!root) {
  throw new Error('chart-root not found');
}

const manager = new ChartManager(root);
manager.onEvent(sendEvent);

let activeRoute: string | null = null;

function handleCommand(command: HostCommand): void {
  switch (command.type) {
    case 'init':
      if (command.theme) {
        manager.setTheme(command.theme);
      }
      if (command.route) {
        activeRoute = command.route.id;
        root!.dataset.chartId = command.route.id;
        document.title = command.route.title;
      }
      sendEvent({ type: 'ready' });
      break;
    case 'set_route':
      activeRoute = command.route.id;
      root!.dataset.chartId = command.route.id;
      document.title = command.route.title;
      manager.dispose();
      break;
    case 'set_option':
      if (activeRoute && command.chart_id !== activeRoute) {
        return;
      }
      manager.setOption(command.option, command.not_merge);
      break;
    case 'update_option':
      if (activeRoute && command.chart_id !== activeRoute) {
        return;
      }
      manager.updateOption(command.option);
      break;
    case 'set_data':
      if (activeRoute && command.chart_id !== activeRoute) {
        return;
      }
      manager.setData(command.data);
      break;
    case 'resize':
      manager.resize(command.width, command.height);
      break;
    case 'set_theme':
      manager.setTheme(command.theme);
      break;
    case 'set_visibility':
      if (activeRoute && command.chart_id !== activeRoute) {
        return;
      }
      manager.setVisible(command.visible);
      break;
    case 'dispose':
      if (activeRoute && command.chart_id !== activeRoute) {
        return;
      }
      manager.dispose();
      break;
    case 'shutdown':
      manager.dispose();
      sendEvent({ type: 'metrics', first_render_ms: null, frame_ms: null, visible_charts: 0 });
      break;
  }
}

registerHostHandler(handleCommand);
window.addEventListener('resize', () => manager.resize());
sendEvent({ type: 'ready' });
