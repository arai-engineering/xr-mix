import { defineConfig, type ProxyOptions } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

// Only the local dev server proxies the same-origin Rust demo.
const target = 'http://127.0.0.1:8787'
const proxy: ProxyOptions = {
  target, changeOrigin: true,
  headers: { origin: target }
}

export default defineConfig({
  plugins:[svelte()],
  server:{ host:'127.0.0.1', proxy:{'/api':proxy,'/ws':{...proxy,ws:true}} }
})
