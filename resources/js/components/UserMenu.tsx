import { Link, router } from "@inertiajs/react";
import { Avatar, Group, Menu, Text, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconLogout, IconUserCircle } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

/** The signed-in user, with their profile and a way to log out. */
export default function UserMenu() {
    const { t } = useTranslation("layout");
    const { user_name: name, tenant_id: tenantId } = useSharedPageProps();

    if (!name) return null;

    return (
        <Menu position="bottom-end" width={200} withArrow>
            <Menu.Target>
                <UnstyledButton aria-label={t("userMenu.label")}>
                    <Group gap={6} wrap="nowrap">
                        <Avatar size="sm" radius="xl">
                            {initials(name)}
                        </Avatar>
                        <Text size="sm" fw={500} visibleFrom="sm" truncate="end" maw={200}>
                            {name}
                        </Text>
                        <IconChevronDown size={14} />
                    </Group>
                </UnstyledButton>
            </Menu.Target>

            <Menu.Dropdown>
                <Menu.Label>{name}</Menu.Label>
                {/* The profile shows abilities in an organization, so it needs one. */}
                {tenantId && (
                    <Menu.Item
                        component={Link}
                        href={url.GET("/profile")}
                        leftSection={<IconUserCircle size={16} />}
                    >
                        {t("userMenu.profile")}
                    </Menu.Item>
                )}
                <Menu.Item
                    color="red"
                    leftSection={<IconLogout size={16} />}
                    onClick={() => router.post(url.POST("/logout"))}
                >
                    {t("userMenu.logOut")}
                </Menu.Item>
            </Menu.Dropdown>
        </Menu>
    );
}
