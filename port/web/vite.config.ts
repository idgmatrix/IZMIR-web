import fs from "node:fs";
import path from "node:path";
import { defineConfig, type Plugin } from "vite";

const IZMIR_ROOT = path.resolve(__dirname, "../..");

function serveIzmirAssets(): Plugin {
  const indexMap = new Map<string, string>();
  for (const entry of fs.readdirSync(IZMIR_ROOT, { withFileTypes: true })) {
    if (entry.isFile()) {
      indexMap.set(entry.name.toLowerCase(), path.join(IZMIR_ROOT, entry.name));
    }
  }

  return {
    name: "serve-izmir-assets",
    configureServer(server) {
      server.middlewares.use("/assets", (req, res, next) => {
        const cleanUrl = (req.url ?? "/").split("?")[0].replace(/^\/+/, "");
        const filePath = indexMap.get(cleanUrl.toLowerCase());
        if (!filePath || !fs.existsSync(filePath)) {
          res.statusCode = 404;
          res.end(`Asset not found: ${cleanUrl}`);
          return;
        }
        res.setHeader("Content-Type", "application/octet-stream");
        fs.createReadStream(filePath).pipe(res);
      });
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [serveIzmirAssets()],
  server: {
    host: "127.0.0.1",
    port: 5173,
    fs: {
      allow: [path.resolve(__dirname, "..")],
    },
  },
  preview: {
    host: "127.0.0.1",
    port: 4173,
  },
  optimizeDeps: {
    exclude: ["./src/wasm/izmir_web.js"],
  },
});
