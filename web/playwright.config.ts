import { defineConfig } from "@playwright/test";

export default defineConfig({
    testDir: "./tests",
    timeout: 30000,
    retries: 0,
    webServer: {
        command: "npm run preview -- --port 4173",
        port: 4173,
        timeout: 15000,
        reuseExistingServer: true,
    },
    use: {
        baseURL: "http://127.0.0.1:4173",
        headless: true,
    },
});
