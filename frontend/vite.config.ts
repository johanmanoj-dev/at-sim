import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { VitePWA } from "vite-plugin-pwa";

export default defineConfig({
  plugins: [
    tailwindcss(),
    svelte(),
    VitePWA({
      registerType: "autoUpdate",
      manifest: {
        name: "at-sim — Attendance Simulator",
        short_name: "at-sim",
        description: "SJCET Etlab attendance tracker and timetable simulator",
        theme_color: "#f8f8f7",
        background_color: "#f8f8f7",
        display: "standalone",
        start_url: "/"
      }
    })
  ],
  server: {
    proxy: {
      "/api": {
        target: "http://127.0.0.1:3000",
        changeOrigin: true
      }
    }
  }
});
