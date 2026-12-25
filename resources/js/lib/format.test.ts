import { describe, expect, it } from "vite-plus/test";
import { formatBytes } from "./format";

describe("formatBytes", () => {
    it("uses the largest unit the size reaches", () => {
        expect(formatBytes(512)).toBe("512 B");
        expect(formatBytes(1536)).toBe("1.5 KB");
        expect(formatBytes(5 * 1024 ** 2)).toBe("5 MB");
        expect(formatBytes(10 * 1024 ** 3)).toBe("10 GB");
        expect(formatBytes(1.25 * 1024 ** 3)).toBe("1.3 GB");
        expect(formatBytes(2 * 1024 ** 4)).toBe("2 TB");
    });

    it("shows a dash for no size", () => {
        expect(formatBytes(null)).toBe("—");
    });
});
