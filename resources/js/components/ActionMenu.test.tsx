import { fireEvent, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vite-plus/test";
import { renderInApp } from "@/test/render";
import ActionMenu, { type ActionSection, rowHref, rowProps } from "./ActionMenu";

const router = vi.hoisted(() => ({ visit: vi.fn() }));
vi.mock("@inertiajs/react", () => ({ router }));

interface Doc {
    id: string;
    signed: boolean;
}

const doc: Doc = { id: "d1", signed: false };

function sections(overrides: { download?: boolean; deleting?: string | false } = {}) {
    const remove = vi.fn();
    const rename = vi.fn();
    const list: ActionSection<Doc>[] = [
        {
            actions: [
                { key: "rename", label: "Rename", icon: null, run: rename },
                {
                    key: "delete",
                    label: "Delete",
                    icon: null,
                    color: "red",
                    disabled: () => overrides.deleting ?? false,
                    run: remove,
                },
                {
                    key: "open",
                    label: "Open",
                    icon: null,
                    primary: true,
                    row: true,
                    disabled: (item) => (item.signed ? "It's signed and closed." : false),
                    href: (item) => `/documents/${item.id}`,
                },
                {
                    key: "download",
                    label: "Download",
                    icon: null,
                    hidden: () => overrides.download === false,
                    run: vi.fn(),
                },
            ],
        },
    ];
    return { list, remove, rename };
}

const shown = () =>
    screen
        .getAllByRole("button")
        .map((button) => button.textContent || button.getAttribute("aria-label"));

describe("ActionMenu", () => {
    it("shows the primary action beside the menu, and the rest inside it", async () => {
        renderInApp(<ActionMenu item={doc} sections={sections().list} label="More actions" />);

        expect(shown()).toEqual(["Open", "More actions"]);

        await userEvent.click(screen.getByRole("button", { name: "More actions" }));
        const items = (await screen.findAllByRole("menuitem")).map((item) => item.textContent);
        expect(items).toEqual(["Rename", "Delete", "Download"]);
    });

    it("lets an action that can run go before a primary one that can't, but never a red one", () => {
        renderInApp(
            <ActionMenu
                item={{ ...doc, signed: true }}
                sections={sections().list}
                inline={2}
                label="More"
            />,
        );

        expect(shown()).toEqual(["Rename", "Download", "More"]);
    });

    it("leaves hidden actions out altogether", async () => {
        renderInApp(
            <ActionMenu item={doc} sections={sections({ download: false }).list} label="More" />,
        );

        await userEvent.click(screen.getByRole("button", { name: "More" }));
        const items = (await screen.findAllByRole("menuitem")).map((item) => item.textContent);
        expect(items).not.toContain("Download");
    });

    it("greys out an action that can't run, says why, and doesn't run it", async () => {
        const { list, remove } = sections({ deleting: "Signed documents are kept." });
        renderInApp(<ActionMenu item={doc} sections={list} label="More" />);

        await userEvent.click(screen.getByRole("button", { name: "More" }));
        const deleting = await screen.findByRole("menuitem", { name: /Delete/ });
        expect(deleting).toBeDisabled();
        expect(deleting).toHaveTextContent("Signed documents are kept.");
        await userEvent.click(deleting, { pointerEventsCheck: 0 });
        expect(remove).not.toHaveBeenCalled();
    });

    it("opens the action's page", async () => {
        renderInApp(<ActionMenu item={doc} sections={sections().list} label="More" />);

        await userEvent.click(screen.getByRole("button", { name: "Open" }));
        expect(router.visit).toHaveBeenCalledWith("/documents/d1");
    });

    it("says why a failed action failed", async () => {
        const { list, rename } = sections();
        rename.mockRejectedValue(new Error("Someone renamed it first."));
        renderInApp(<ActionMenu item={doc} sections={list} label="More" />);

        await userEvent.click(screen.getByRole("button", { name: "More" }));
        await userEvent.click(await screen.findByRole("menuitem", { name: "Rename" }));
        expect(await screen.findByText("Someone renamed it first.")).toBeInTheDocument();
        expect(screen.getByText("Rename failed")).toBeInTheDocument();
    });
});

/** A table row or card using its actions' `rowProps`, with a control of its own. */
function Row({ item }: { item: Doc }) {
    return (
        <div data-testid="row" {...rowProps(sections().list, item)}>
            <span>Purchase request.pdf</span>
            <button type="button">Rename</button>
        </div>
    );
}

describe("rowProps", () => {
    it("opens the row's page when the row is clicked, but not from its own buttons", async () => {
        renderInApp(<Row item={doc} />);

        await userEvent.click(screen.getByText("Purchase request.pdf"));
        expect(router.visit).toHaveBeenCalledWith("/documents/d1");

        router.visit.mockClear();
        await userEvent.click(screen.getByRole("button", { name: "Rename" }));
        expect(router.visit).not.toHaveBeenCalled();
    });

    it("opens in a new tab with Ctrl or the middle button", () => {
        const open = vi.spyOn(window, "open").mockImplementation(() => null);
        renderInApp(<Row item={doc} />);

        fireEvent.click(screen.getByText("Purchase request.pdf"), { ctrlKey: true });
        fireEvent(
            screen.getByText("Purchase request.pdf"),
            new MouseEvent("auxclick", { bubbles: true, button: 1 }),
        );
        expect(open).toHaveBeenCalledTimes(2);
        expect(open).toHaveBeenCalledWith("/documents/d1", "_blank", "noopener");
        expect(router.visit).not.toHaveBeenCalled();
    });

    it("says why a row that can't open won't", async () => {
        renderInApp(<Row item={{ ...doc, signed: true }} />);

        await userEvent.click(screen.getByText("Purchase request.pdf"));
        expect(router.visit).not.toHaveBeenCalled();
        expect(await screen.findByText("It's signed and closed.")).toBeInTheDocument();
    });

    it("gives a name a link only when the row can open", () => {
        expect(rowHref(sections().list, doc)).toBe("/documents/d1");
        expect(rowHref(sections().list, { ...doc, signed: true })).toBeNull();
    });
});
