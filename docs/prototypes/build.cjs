const path = require('node:path');
const { createRequire } = require('node:module');
const { pathToFileURL } = require('node:url');
const root = path.resolve(__dirname, '../..');
const frontendRequire = createRequire(path.join(root, 'frontend/package.json'));
async function main() {
  const { build } = await import(pathToFileURL(frontendRequire.resolve('vite')).href);
  const { default: vue } = await import(pathToFileURL(frontendRequire.resolve('@vitejs/plugin-vue')).href);
  const model = path.join(root, 'artifacts/prototype-review-model.mjs');
  require('esbuild').buildSync({ entryPoints: [path.join(root, 'site/src/preview-host.js')], outfile: model, bundle: true, format: 'esm', platform: 'browser', target: 'es2022' });
  await build({
    configFile: false,
    root: __dirname,
    base: './',
    publicDir: path.join(root, 'frontend/public'),
    plugins: [{
      name: 'catch-isolated-prototype', enforce: 'pre',
      resolveId(source, importer) {
        if (importer && /^\.\.?\/bridge$/.test(source)) return path.join(__dirname, 'prototype-bridge.js');
        if (source === './model.mjs' && importer?.endsWith('/site/demo/browser.js')) return model;
        if (source === '@tauri-apps/api/webview') return '\0prototype-webview';
      },
      load(id) {
        if (id === '\0prototype-webview') return 'export const getCurrentWebview=()=>({onDragDropEvent:async()=>()=>{}});';
      },
    }, vue()],
    build: { target: 'es2022', outDir: path.join(root, 'artifacts/prototype-review'), emptyOutDir: true,
      rollupOptions: { input: { review: path.join(__dirname, 'readability-layout.html'), frame: path.join(__dirname, 'frame.html') } } },
  });
}
main().catch(error => { console.error(error); process.exitCode = 1; });
