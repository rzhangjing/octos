import type { HostCommand, WebEvent } from './protocol';

declare global {
  interface Window {
    ipc?: {
      postMessage(message: string): void;
    };
    __CHART_HOST_DISPATCH__?: (message: HostCommand) => void;
    __CHART_HOST_PENDING__?: HostCommand[];
    __CHART_PAGE_READY__?: boolean;
    __CHART_PAGE_HANDLE__?: (message: HostCommand) => void;
  }
}

/** 将页面事件通过 wry IPC 发回 GPUI 宿主。 */
export function sendEvent(event: WebEvent): void {
  const body = JSON.stringify(event);
  if (window.ipc?.postMessage) {
    window.ipc.postMessage(body);
    return;
  }
  console.debug('[chart_page] host ipc unavailable', event);
}

/** 注册宿主命令回调。 */
export function registerHostHandler(handler: (message: HostCommand) => void): void {
  window.__CHART_PAGE_HANDLE__ = handler;
  window.__CHART_PAGE_READY__ = true;
  const pending = window.__CHART_HOST_PENDING__ ?? [];
  window.__CHART_HOST_PENDING__ = [];
  for (const message of pending) {
    handler(message);
  }
}
