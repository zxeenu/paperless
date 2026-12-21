import { Link, router } from "@inertiajs/react";
import {
    Avatar,
    Group,
    Menu,
    Text,
    UnstyledButton,
    useComputedColorScheme,
    useMantineColorScheme,
} from "@mantine/core";
import {
    IconChevronDown,
    IconLogout,
    IconMoon,
    IconSun,
    IconUserCircle,
} from "@tabler/icons-react";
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

/**
 * The signed-in user, with their profile, light or dark, and a way to log out; and, at its foot, the
 * version, which only matters when reporting a problem.
 */
export default function UserMenu() {
    const { t } = useTranslation("layout");
    const { t: common } = useTranslation();
    const { user_name: name, tenant_id: tenantId, app_version: version } = useSharedPageProps();
    const { setColorScheme } = useMantineColorScheme();
    const dark = useComputedColorScheme("light", { getInitialValueInEffect: false }) === "dark";

    if (!name) return null;

    return (
        <Menu position="bottom-end" width={220} withArrow>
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
                    leftSection={dark ? <IconSun size={16} /> : <IconMoon size={16} />}
                    onClick={() => setColorScheme(dark ? "light" : "dark")}
                >
                    {dark ? common("colorScheme.toLight") : common("colorScheme.toDark")}
                </Menu.Item>
                <Menu.Divider />
                <Menu.Item
                    color="red"
                    leftSection={<IconLogout size={16} />}
                    onClick={() => router.post(url.POST("/logout"))}
                >
                    {t("userMenu.logOut")}
                </Menu.Item>
                {version && (
                    <Menu.Label>
                        {/* i18n-ignore: a version number */}
                        Paperless v{version}
                    </Menu.Label>
                )}
            </Menu.Dropdown>
        </Menu>
    );
}
