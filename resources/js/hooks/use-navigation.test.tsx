import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vite-plus/test";
import { renderInApp } from "@/test/render";
import { type Navigation, useNavigation } from "./use-navigation";

const api = vi.hoisted(() => ({ GET: vi.fn() }));
vi.mock("@/lib/api", async (original) => ({
    ...(await original<typeof import("@/lib/api")>()),
    api,
}));

vi.mock("@/hooks/use-shared-page-props", () => ({
    useSharedPageProps: () => ({ user_id: "ada", tenant_id: "acme" }),
}));

const navigation = (overrides: Partial<Navigation> = {}): Navigation => ({
    can_view_users: false,
    can_manage_roles: false,
    can_manage_groups: false,
    can_manage_organization: false,
    can_manage_plan: false,
    can_view_all_documents: false,
    can_view_all_workflows: false,
    can_reassign_folders: false,
    can_view_impersonation_logs: false,
    can_manage_notifications: false,
    show_folders: true,
    unread_notifications: 0,
    ...overrides,
});

function Probe() {
    const { loading, can_view_users, unread_notifications } = useNavigation();

    return <p>{loading ? "loading" : `users:${can_view_users} unread:${unread_notifications}`}</p>;
}

describe("useNavigation", () => {
    beforeEach(() => {
        api.GET.mockReset();
    });

    it("is loading until the navigation arrives", async () => {
        api.GET.mockResolvedValue({
            data: navigation({ can_view_users: true, unread_notifications: 3 }),
        });

        renderInApp(<Probe />);

        expect(screen.getByText("loading")).toBeTruthy();
        expect(await screen.findByText("users:true unread:3")).toBeTruthy();
    });
});
