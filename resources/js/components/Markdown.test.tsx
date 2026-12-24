import { screen } from "@testing-library/react";
import { describe, expect, it } from "vite-plus/test";
import Markdown from "@/components/Markdown";
import { renderInApp } from "@/test/render";

describe("Markdown", () => {
    it("renders headings, lists and links", () => {
        renderInApp(
            <Markdown>{"# Terms\n\n- One\n- Two\n\n[Contact](mailto:help@example.com)"}</Markdown>,
        );

        expect(screen.getByRole("heading", { name: "Terms" })).toBeInTheDocument();
        expect(screen.getAllByRole("listitem")).toHaveLength(2);
        expect(screen.getByRole("link", { name: "Contact" })).toHaveAttribute(
            "href",
            "mailto:help@example.com",
        );
    });

    it("never runs what it's given", () => {
        const { container } = renderInApp(
            <Markdown>
                {
                    '<script>alert(1)</script>\n\n<img src="x" onerror="alert(1)">\n\n[Click](javascript:alert(1))'
                }
            </Markdown>,
        );

        expect(container.querySelector("script")).toBeNull();
        expect(container.querySelector("img")).toBeNull();
        expect(screen.getByText("Click").closest("a")?.getAttribute("href") ?? "").not.toContain(
            "javascript",
        );
    });
});
