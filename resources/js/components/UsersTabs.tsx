import { router } from "@inertiajs/react";
import { Tabs } from "@mantine/core";

const TABS = [
    { value: "members", label: "Members", href: "/users" },
    { value: "removed", label: "Removed", href: "/users/removed" },
] as const;

/** Switches the Users page between current members and people removed from the organization. */
export default function UsersTabs({ current }: { current: (typeof TABS)[number]["value"] }) {
    return (
        <Tabs
            value={current}
            onChange={(value) => {
                const tab = TABS.find((tab) => tab.value === value);
                if (tab && tab.value !== current) router.get(tab.href);
            }}
        >
            <Tabs.List>
                {TABS.map((tab) => (
                    <Tabs.Tab key={tab.value} value={tab.value}>
                        {tab.label}
                    </Tabs.Tab>
                ))}
            </Tabs.List>
        </Tabs>
    );
}
