import { screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vite-plus/test";
import { renderInApp } from "@/test/render";
import type { components } from "@/types/api";
import NotificationPreview from "./NotificationPreview";

type Previews = components["schemas"]["NotificationPreviews"];

const api = vi.hoisted(() => ({ GET: vi.fn() }));
vi.mock("@/lib/api", async (original) => ({
    ...(await original<typeof import("@/lib/api")>()),
    api,
}));

const preview = (overrides: Partial<Previews["previews"][number]> = {}) => ({
    language: "en",
    language_name: "English",
    rtl: false,
    title: "Your signature is needed",
    body: "Sign the purchase request.",
    email_subject: "Your signature is needed",
    email_html: "<p>Sign it</p><script>parent.stolen = true</script>",
    email_text: "Sign it",
    telegram: "<b>Your signature is needed</b>\nSign it",
    ...overrides,
});

function answer(previews: Previews["previews"], channels: Previews["channels"]) {
    api.GET.mockResolvedValue({ data: { previews, channels, language: "en" } });
}

const open = () =>
    renderInApp(
        <NotificationPreview
            scope="organization"
            preview={{ type: "signature_requested", label: "Your signature is needed" }}
            onClose={() => {}}
        />,
    );

describe("NotificationPreview", () => {
    beforeEach(() => api.GET.mockReset());

    it("asks the organization's previews for the type", async () => {
        answer([preview()], ["in_app"]);
        open();

        expect(await screen.findByText("Sign the purchase request.")).toBeInTheDocument();
        expect(api.GET).toHaveBeenCalledWith(
            "/organization/notification-previews/{type}",
            expect.objectContaining({ params: { path: { type: "signature_requested" } } }),
        );
    });

    it("keeps bold text and web links from Telegram's HTML, and nothing else", async () => {
        answer(
            [
                preview({
                    telegram: [
                        "<b>Bold</b>",
                        '<a href="https://kashikeyo.paperless.localhost/workflows">Open it</a>',
                        '<a href="javascript:alert(1)">Not a link</a>',
                        '<img src="x" onerror="window.hacked = true">',
                        "<script>window.hacked = true</script>",
                        "<i>plain</i>",
                    ].join(" "),
                }),
            ],
            ["telegram"],
        );
        open();

        const message = (await screen.findByText("Bold")).closest("p") as HTMLElement;
        expect(within(message).getByText("Bold").tagName).toBe("B");
        expect(within(message).getByRole("link", { name: "Open it" })).toHaveAttribute(
            "href",
            "https://kashikeyo.paperless.localhost/workflows",
        );
        expect(within(message).queryByRole("link", { name: "Not a link" })).toBeNull();
        expect(message).toHaveTextContent("Not a link");
        expect(message.querySelector("img, script, i")).toBeNull();
        expect(message).toHaveTextContent("plain");
        expect((window as { hacked?: boolean }).hacked).toBeUndefined();
    });

    it("shows the email in a frame that runs nothing", async () => {
        answer([preview()], ["email"]);
        open();

        const frame = (await screen.findByTitle("Your signature is needed")) as HTMLIFrameElement;
        expect(frame.tagName).toBe("IFRAME");
        expect(frame).toHaveAttribute("sandbox", "");
        expect(frame.srcdoc).toContain("<p>Sign it</p>");
    });

    it("says when the previews can't be loaded", async () => {
        api.GET.mockResolvedValue({ error: { message: "nope" } });
        open();

        expect(await screen.findByRole("alert")).toBeInTheDocument();
    });
});
