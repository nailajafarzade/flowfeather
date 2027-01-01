import basicSsl from "@vitejs/plugin-basic-ssl";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [...(process.env.MOBILE ? [basicSsl()] : []), react(), tailwindcss()],
  server: {
    port: 5173,
  },
});
