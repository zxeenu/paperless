import { Head, Link, usePage } from "@inertiajs/react";
import {
    AppShell,
    Burger,
    Group,
    NavLink,
    Text,
    Title,
    Tooltip,
    UnstyledButton,
} from "@mantine/core";
import { useDisclosure } from "@mantine/hooks";
import {
    IconFiles,
    IconFolder,
    IconGalaxy,
    IconHome,
    IconLayoutSidebarLeftCollapse,
    IconLayoutSidebarLeftExpand,
    IconSettings,
    IconSignature,
} from "@tabler/icons-react";
import { useState } from "react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import UserNotifications from "@/components/UserNotifications";

interface AppLayoutProps {
    children: React.ReactNode;
    title?: string;
}

const STORAGE_KEY = "paperless.sidebar.collapsed";

const navigation = [
    { label: "Overview", icon: IconHome, href: "/" },
    { label: "Documents", icon: IconFiles, href: "/documents" },
    { label: "Workflows", icon: IconGalaxy, href: "/workflows" },
    { label: "Signatures", icon: IconSignature, href: "/signatures" },
    { label: "Folders", icon: IconFolder, href: "/folders" },
];

function isActive(url: string, href: string) {
    return href === "/" ? url === "/" : url === href || url.startsWith(`${href}/`);
}

function getInitialSidebarState() {
    if (typeof window === "undefined") {
        return false;
    }

    try {
        return window.localStorage.getItem(STORAGE_KEY) === "true";
    } catch {
        return false;
    }
}

export default function AppLayout({ children, title = "Paperless" }: AppLayoutProps) {
    const [opened, { toggle, close }] = useDisclosure();
    const [collapsed, setCollapsed] = useState(getInitialSidebarState);

    const { url } = usePage();

    function toggleSidebar() {
        setCollapsed((current) => {
            const next = !current;

            try {
                window.localStorage.setItem(STORAGE_KEY, String(next));
            } catch {
                // Ignore unavailable localStorage.
            }

            return next;
        });
    }

    function renderNavLink(item: (typeof navigation)[number]) {
        const Icon = item.icon;

        const link = (
            <NavLink
                component={Link}
                href={item.href}
                label={collapsed ? undefined : item.label}
                leftSection={<Icon size={20} stroke={1.5} />}
                active={isActive(url, item.href)}
                onClick={close}
                variant="light"
                styles={
                    collapsed
                        ? {
                              root: {
                                  justifyContent: "center",
                                  paddingInline: 0,
                              },
                              section: {
                                  marginInlineEnd: 0,
                              },
                          }
                        : undefined
                }
            />
        );

        return collapsed ? (
            <Tooltip key={item.href} label={item.label} position="right" withArrow>
                {link}
            </Tooltip>
        ) : (
            <div key={item.href}>{link}</div>
        );
    }

    return (
        <>
            <Head title={title} />
            <UserNotifications />

            <AppShell
                header={{ height: 64 }}
                navbar={{
                    width: collapsed ? 72 : 260,
                    breakpoint: "sm",
                    collapsed: { mobile: !opened },
                }}
                padding="lg"
                transitionDuration={200}
                transitionTimingFunction="ease"
            >
                <AppShell.Header>
                    <Group h="100%" px="md" justify="space-between">
                        <Group>
                            <Burger opened={opened} onClick={toggle} hiddenFrom="sm" size="sm" />

                            <Title order={3}>Paperless</Title>
                        </Group>

                        <Group gap="sm">
                            <Text size="sm" c="dimmed">
                                v0.0.1
                            </Text>

                            <ColorSchemeToggle />
                        </Group>
                    </Group>
                </AppShell.Header>

                <AppShell.Navbar p={collapsed ? "xs" : "md"}>
                    <AppShell.Section mb="md">
                        <Group
                            justify={collapsed ? "center" : "space-between"}
                            align="center"
                            wrap="nowrap"
                        >
                            {!collapsed && (
                                <Text size="xs" fw={700} c="dimmed" tt="uppercase">
                                    Workspace
                                </Text>
                            )}

                            <Tooltip
                                label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
                                position="right"
                                withArrow
                            >
                                <UnstyledButton
                                    onClick={toggleSidebar}
                                    p="xs"
                                    style={{ display: "flex" }}
                                >
                                    {collapsed ? (
                                        <IconLayoutSidebarLeftExpand size={20} stroke={1.5} />
                                    ) : (
                                        <IconLayoutSidebarLeftCollapse size={20} stroke={1.5} />
                                    )}
                                </UnstyledButton>
                            </Tooltip>
                        </Group>
                    </AppShell.Section>

                    <AppShell.Section>
                        {navigation.map(renderNavLink)}

                        <div style={{ marginTop: 24 }}>
                            {!collapsed && (
                                <Text size="xs" fw={700} c="dimmed" mb="sm" tt="uppercase">
                                    Preferences
                                </Text>
                            )}

                            {collapsed ? (
                                <Tooltip label="Settings" position="right" withArrow>
                                    <NavLink
                                        component={Link}
                                        href="/settings"
                                        leftSection={<IconSettings size={20} stroke={1.5} />}
                                        active={isActive(url, "/settings")}
                                        onClick={close}
                                        styles={{
                                            root: {
                                                justifyContent: "center",
                                                paddingInline: 0,
                                            },
                                            section: {
                                                marginInlineEnd: 0,
                                            },
                                        }}
                                    />
                                </Tooltip>
                            ) : (
                                <NavLink
                                    component={Link}
                                    href="/settings"
                                    label="Settings"
                                    leftSection={<IconSettings size={20} stroke={1.5} />}
                                    active={isActive(url, "/settings")}
                                    onClick={close}
                                />
                            )}
                        </div>
                    </AppShell.Section>
                </AppShell.Navbar>

                <AppShell.Main>{children}</AppShell.Main>
            </AppShell>
        </>
    );
}
