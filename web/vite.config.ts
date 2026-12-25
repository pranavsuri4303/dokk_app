import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig, loadEnv } from "vite";

export default defineConfig(({ mode }) => {
    const env = loadEnv(mode, ".", "");
    // The owned server has no CORS layer, so the browser talks to it through
    // this same-origin proxy (dev + preview). Production serves web + API
    // behind one reverse-proxy origin. Configure the target with DOKK_SERVER_URL.
    const serverUrl = env.DOKK_SERVER_URL || "http://127.0.0.1:18080";
    const proxy = {
        "/api": { target: serverUrl, changeOrigin: true },
        "/auth": { target: serverUrl, changeOrigin: true },
        "/ws": { target: serverUrl, changeOrigin: true, ws: true },
    };
    return {
        plugins: [tailwindcss(), sveltekit()],
        define: {
            __DOKK_APPROVE_BASE__: JSON.stringify(env.DOKK_APPROVE_BASE || ""),
        },
        server: { host: "127.0.0.1", proxy },
        preview: { host: "127.0.0.1", proxy },
    };
});
