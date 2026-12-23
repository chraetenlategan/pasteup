import { svelte } from '@sveltejs/vite-plugin-svelte'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

const page = (p: string) => fileURLToPath(new URL(`./site/${p}`, import.meta.url))

/** The GitHub Pages site: landing page, browser demo and hosted collections. */
export default defineConfig({
  root: 'site',
  base: './',
  plugins: [svelte()],
  build: { target: 'es2022', outDir: '../dist-site', emptyOutDir: true, rollupOptions: { input: [page('index.html'), page('try/index.html')] } },
})
