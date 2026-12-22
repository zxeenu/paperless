import { fileURLToPath } from "node:url";
import inertia from "@inertiajs/vite";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import laravel from "laravel-vite-plugin";
import { defineConfig, lazyPlugins, loadEnv } from "vite-plus";

export default defineConfig(({ mode }) => {
    // Traefik serves this dev server at https://vite.PLATFORM_DOMAIN, so pages on the platform and on
    // every tenant subdomain load its modules over HTTPS.
    const domain = loadEnv(mode, process.cwd(), "").PLATFORM_DOMAIN ?? "paperless.localhost";
    const escapedDomain = domain.replaceAll(".", "\\.");

    return {
        // `vp test`: components and logic in a simulated browser, beside the code they test.
        test: {
            include: ["resources/js/**/*.test.{ts,tsx}"],
            environment: "jsdom",
            setupFiles: ["resources/js/test/setup.ts"],
            restoreMocks: true,
        },
        resolve: { alias: { "@": fileURLToPath(new URL("resources/js", import.meta.url)) } },
        lint: {
            ignorePatterns: ["public/**", "bootstrap/ssr/**", "storage/**", "target/**"],
            options: { denyWarnings: true, typeAware: true, typeCheck: true },
        },
        fmt: {
            printWidth: 120,
            tabWidth: 4,
            singleQuote: true,
            ignorePatterns: ["**/*.md", "resources/views/**"],
        },
        plugins: lazyPlugins(() => [
            // Tests need none of it, and it refuses to start where `CI` is set.
            ...(process.env.VITEST
                ? []
                : [
                      laravel({
                          input: "resources/js/app.tsx",
                          refresh: ["resources/views/**"],
                          // The Rust server uses HTTP by default.
                          detectTls: false,
                      }),
                  ]),
            inertia(),
            react(),
            tailwindcss(),
        ]),
        server: {
            // Traefik reaches the dev server from its container, not from 127.0.0.1.
            host: true,
            origin: `https://vite.${domain}`,
            allowedHosts: [`vite.${domain}`],
            cors: { origin: new RegExp(`^https://([a-z0-9-]+\\.)?${escapedDomain}$`) },
            hmr: { host: `vite.${domain}`, protocol: "wss", clientPort: 443 },
            // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
            watch: { ignored: ["**/storage/**", "**/target/**"] },
        },
    };
});
