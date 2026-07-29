import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [],
  server: {
    port: 5173,
    proxy: {
      "/projects": {
        target: "http://localhost:9878",
        ws: true,
      },
      "/ash": {
        target: "http://localhost:9878",
        ws: true,
      },
    },
  },
});
