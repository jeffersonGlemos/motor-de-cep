import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "e2e",
  reporter: "list",
  use: { baseURL: "http://localhost:4173" },
  webServer: { command: "npx vite build && npx vite preview", url: "http://localhost:4173", reuseExistingServer: false },
  // channel "chromium": o headless shell não dispara requestAnimationFrame nesta máquina (cliques ficavam esperando "estável").
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"], channel: "chromium" } }],
});
