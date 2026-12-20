import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// One self-contained bundle with fixed file names, so both IDE shells can locate it without
// a manifest: dist/index.html, dist/oxidoscope.js, dist/oxidoscope.css (+ the .wasm later).
export default defineConfig({
  plugins: [svelte()],
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    cssCodeSplit: false,
    chunkSizeWarningLimit: 2000,
    rollupOptions: {
      output: {
        entryFileNames: 'oxidoscope.js',
        chunkFileNames: 'oxidoscope-[name].js',
        assetFileNames: (asset) =>
          asset.names?.some((n) => n.endsWith('.css')) ? 'oxidoscope.css' : '[name][extname]',
      },
    },
  },
});
