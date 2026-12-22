import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vite-plus/test";

afterEach(cleanup);

// What Mantine asks of a browser and jsdom doesn't have.
window.matchMedia = (query: string) =>
    ({
        matches: false,
        media: query,
        onchange: null,
        addListener: () => {},
        removeListener: () => {},
        addEventListener: () => {},
        removeEventListener: () => {},
        dispatchEvent: () => false,
    }) as MediaQueryList;

window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
};

Element.prototype.scrollIntoView = () => {};
