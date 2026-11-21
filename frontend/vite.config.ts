import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
export default defineConfig({
  plugins: [vue()],
  base: './',
  clearScreen: false,
  server: { strictPort: true },
  build: {
    target: 'es2022',
    rollupOptions: { input: { main: 'index.html', companion: 'companion.html' } },
  },
});
