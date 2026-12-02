import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      // The Rust API (apps/api). 127.0.0.1, not localhost: Node may resolve localhost to ::1.
      "/api": "http://127.0.0.1:8080",
    },
  },
});
