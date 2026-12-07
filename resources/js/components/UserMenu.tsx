import { router } from "@inertiajs/react";
import { Avatar, Group, Menu, Text, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconLogout } from "@tabler/icons-react";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

/** The signed-in user, with a way to log out. */
export default function UserMenu() {
    const { user_name: name } = useSharedPageProps();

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
