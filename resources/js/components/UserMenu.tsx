import { Link, router } from "@inertiajs/react";
import { Avatar, Group, Menu, Text, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconLogout, IconUserCircle } from "@tabler/icons-react";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";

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
    const { user_name: name, tenant_id: tenantId } = useSharedPageProps();

    if (!name) return null;

    return (
        <Menu position="bottom-end" width={200} withArrow>
            <Menu.Target>
                <UnstyledButton aria-label="Account menu">
                    <Group gap={6} wrap="nowrap">
                        <Avatar size="sm" radius="xl">
                            {initials(name)}
                        </Avatar>
                        <Text size="sm" fw={500} visibleFrom="sm" lineClamp={1} maw={160}>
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
                        href="/profile"
                        leftSection={<IconUserCircle size={16} />}
                    >
                        Profile
                    </Menu.Item>
                )}
                <Menu.Item
                    color="red"
                    leftSection={<IconLogout size={16} />}
                    onClick={() => router.post("/logout")}
                >
                    Log out
                </Menu.Item>
            </Menu.Dropdown>
        </Menu>
    );
}
