import { defineConfig } from "@playwright/test";

/**
 * End-to-end tests against the local app (`npm run dev`), which also take the README's and the
 * landing page's screenshots: `npm run e2e`. CI runs them with `SCREENSHOTS=off`. See the README.
 */
export default defineConfig({
    testDir: "e2e",
    // One organization and its people, shared by every test, so they run one at a time.
    workers: 1,
    fullyParallel: false,
    // A run waits on uploads, the queue and signed copies, in two languages.
    timeout: 5 * 60_000,
    expect: { timeout: 15_000 },
    reporter: [["list"]],
    outputDir: "test-results/e2e",
    use: {
        // Your installed Chrome, or another Chromium-based browser at CHROME_PATH.
        ...(process.env.CHROME_PATH
            ? { launchOptions: { executablePath: process.env.CHROME_PATH } }
            : { channel: "chrome" }),
        // mkcert's local authority, which Node doesn't trust, signs the local domains.
        ignoreHTTPSErrors: true,
        trace: "retain-on-failure",
    },
    // The organization first, then the signing flow, whose screenshots the landing page then shows.
    projects: [
        { name: "setup", testMatch: /\.setup\.ts$/ },
        { name: "signing", testMatch: /signing\.spec\.ts$/, dependencies: ["setup"] },
        { name: "landing", testMatch: /landing\.spec\.ts$/, dependencies: ["signing"] },
    ],
});
