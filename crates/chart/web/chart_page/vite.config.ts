import { defineConfig, type Plugin } from 'vite';

/**
 * Vite 默认输出 `<script type="module">`，而模块脚本在 file:// 下会被
 * WebView2 以 CORS 拒绝，导致页面空白。这里改为普通脚本，配合 iife
 * 输出，使 chart_host 可以直接加载本地 index.html。
 */
function classicScriptPlugin(): Plugin {
  return {
    name: 'chart-classic-script',
    enforce: 'post',
    transformIndexHtml(html) {
      return html
        .replace(/<script type="module" crossorigin src="([^"]+)"><\/script>/g, '<script defer src="$1"></script>')
        .replace(/<link rel="modulepreload"[^>]*>/g, '');
    },
  };
}

export default defineConfig({
  base: './',
  plugins: [classicScriptPlugin()],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2022',
    sourcemap: false,
    rollupOptions: {
      output: {
        format: 'iife',
        inlineDynamicImports: true,
      },
    },
  },
  server: {
    host: '127.0.0.1',
    port: 5173,
  },
});
