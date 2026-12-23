import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vite-plus/test";
import { renderInApp } from "@/test/render";
import type { components } from "@/types/api";
import RecallApprovalForm from "./RecallApprovalForm";

/** What saving sends, and the errors the server answers it with. */
const server = vi.hoisted(() => ({
    put: vi.fn(),
    errors: {} as Record<string, string>,
}));

// Inertia's form, kept in React state; saving answers with `server.errors`, as a `422` would.
vi.mock("@inertiajs/react", async () => {
    const { useState } = await import("react");

    return {
        useForm<T extends Record<string, unknown>>(initial: T) {
            const [data, setAll] = useState(initial);
            const [errors, setErrors] = useState<Record<string, string>>({});

            return {
                data,
                errors,
                processing: false,
                setData: (key: keyof T, value: unknown) =>
                    setAll((now) => ({ ...now, [key]: value })),
                clearErrors: (...keys: string[]) =>
                    setErrors((now) =>
                        Object.fromEntries(
                            Object.entries(now).filter(([key]) => !keys.includes(key)),
                        ),
                    ),
                put: (url: string) => {
                    server.put(url, data);
                    setErrors(server.errors);
                },
            };
        },
    };
});

const policy: components["schemas"]["RecallApproval"] = {
    scope: "off",
    user_ids: [],
    members: [
        { id: "u1", name: "Aisha Ahmed", email: "aisha@example.com" },
        { id: "u2", name: "Ben Brown", email: "ben@example.com" },
    ],
    decider_count: 1,
};

const save = () => screen.getByRole("button", { name: "Save" });

async function choose(name: string) {
    await userEvent.click(
        screen.getByRole("combobox", { name: "Members whose recalls need approval" }),
    );
    // By text: Mantine's dropdown is still fading in, so its options have no accessible name yet.
    // A chosen member's name is on their pill too.
    const option = (await screen.findAllByText(name)).find((element) =>
        element.closest('[role="option"]'),
    );
    if (!option) throw new Error(`${name} isn't offered`);
    await userEvent.click(option);
}

describe("RecallApprovalForm", () => {
    beforeEach(() => {
        server.put.mockClear();
        server.errors = {};
    });

    it("saves only a change, and only selected members once someone is chosen", async () => {
        renderInApp(<RecallApprovalForm policy={policy} />);
        expect(save()).toBeDisabled();

        await userEvent.click(
            screen.getByRole("radio", { name: "Selected members need approval" }),
        );
        expect(save()).toBeDisabled();

        await choose("Aisha Ahmed (aisha@example.com)");
        expect(save()).toBeEnabled();

        await userEvent.click(save());
        expect(server.put).toHaveBeenCalledWith(
            expect.stringContaining("/organization/recall-policy"),
            {
                scope: "selected",
                user_ids: ["u1"],
            },
        );
    });

    it("shows the server's error on the members until they're changed", async () => {
        server.errors = { user_ids: "Only members of this organization can be chosen." };
        renderInApp(
            <RecallApprovalForm policy={{ ...policy, scope: "selected", user_ids: ["u1"] }} />,
        );

        await choose("Ben Brown (ben@example.com)");
        await userEvent.click(save());
        expect(
            screen.getByText("Only members of this organization can be chosen."),
        ).toBeInTheDocument();

        await choose("Aisha Ahmed (aisha@example.com)");
        expect(
            screen.queryByText("Only members of this organization can be chosen."),
        ).not.toBeInTheDocument();
    });

    it("warns when approval is on and nobody may decide", async () => {
        renderInApp(<RecallApprovalForm policy={{ ...policy, decider_count: 0 }} />);
        expect(screen.queryByText(/Nobody here may decide/)).not.toBeInTheDocument();

        await userEvent.click(screen.getByRole("radio", { name: "Everyone needs approval" }));
        expect(screen.getByText(/Nobody here may decide/)).toBeInTheDocument();
    });
});
