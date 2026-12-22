import { IconHome, IconSettings, IconUsers } from "@tabler/icons-react";
import { describe, expect, it } from "vite-plus/test";
import { matchingPages, type SearchPage } from "./SearchSpotlight";

const pages: SearchPage[] = [
    { label: "Overview", group: "Workspace", href: "/dashboard", icon: IconHome },
    { label: "Users", group: "Workspace", href: "/users", icon: IconUsers },
    { label: "Settings", group: "Preferences", href: "/settings", icon: IconSettings },
    {
        label: "Users",
        group: "Platform admin",
        href: "https://paperless.localhost/platform/users",
        icon: IconUsers,
        external: true,
    },
];
const labels = (query: string) => matchingPages(pages, query).map((page) => page.href);

describe("matchingPages", () => {
    it("lists every page before anything is typed", () => {
        expect(labels("")).toHaveLength(4);
    });

    it("matches a page's name or group, whatever the case, word by word", () => {
        expect(labels("SETT")).toEqual(["/settings"]);
        expect(labels("users platform")).toEqual(["https://paperless.localhost/platform/users"]);
        expect(labels("users")).toEqual(["/users", "https://paperless.localhost/platform/users"]);
        expect(labels("users nowhere")).toEqual([]);
    });

    it("lists a page linked twice once", () => {
        expect(matchingPages([...pages, pages[0]], "overview")).toHaveLength(1);
    });
});
