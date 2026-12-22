import { describe, expect, it } from "vite-plus/test";
import { url } from "./url";

// `url.check.ts` holds what's refused at compile time; these are the URLs it builds.
describe("url", () => {
    it("builds a route without parameters as it is", () => {
        expect(url.GET("/documents")).toBe("/documents");
    });

    it("fills a route's placeholders, escaped", () => {
        expect(
            url.GET("/workflows/{document_workflow}/review", {
                params: { path: { document_workflow: "01a2/../x y" } },
            }),
        ).toBe("/workflows/01a2%2F..%2Fx%20y/review");
    });

    it("adds the query string", () => {
        expect(url.GET("/workflows", { params: { query: { status: "pending" } } })).toBe(
            "/workflows?status=pending",
        );
    });

    it("builds the same URL for every method", () => {
        const path = { params: { path: { user: "u1" } } };
        expect(url.DELETE("/platform/users/{user}/two-factor", path)).toBe(
            "/platform/users/u1/two-factor",
        );
    });
});
