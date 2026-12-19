import { router } from "@inertiajs/react";
import { Tabs } from "@mantine/core";

import i18n from "@/i18n";
import { url } from "@/lib/url";

const TABS = [
    { value: "members", label: i18n.t("users:usersTabs.members"), href: url.GET("/users") },
    { value: "removed", label: i18n.t("users:usersTabs.removed"), href: url.GET("/users/removed") },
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
