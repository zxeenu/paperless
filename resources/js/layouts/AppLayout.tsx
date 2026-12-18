import { Head, Link, usePage } from "@inertiajs/react";
import {
    ActionIcon,
    AppShell,
    Avatar,
    Box,
    Burger,
    Divider,
    Group,
    Image,
    NavLink,
    ScrollArea,
    Stack,
    Text,
    Tooltip,
    UnstyledButton,
} from "@mantine/core";
import { useDisclosure, useMediaQuery } from "@mantine/hooks";
import {
    IconBell,
    IconBuilding,
    IconDatabase,
    IconFiles,
    IconFlag,
    IconFolder,
    IconGalaxy,
    IconHome,
    IconLayoutSidebarLeftCollapse,
    IconLayoutSidebarLeftExpand,
    IconMail,
    IconSettings,
    IconShieldLock,
    IconSignature,
    IconUserCircle,
    IconUserShare,
    IconUsers,
    IconUsersGroup,
} from "@tabler/icons-react";
import { useEffect, useState } from "react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import ImpersonationBanner, {
    IMPERSONATION_BANNER_HEIGHT,
    useImpersonating,
} from "@/components/ImpersonationBanner";
import NotificationBell from "@/components/NotificationBell";
import TimeZoneNotice from "@/components/TimeZoneNotice";
import UserMenu from "@/components/UserMenu";
import UserNotifications from "@/components/UserNotifications";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { setDisplayTimeZone } from "@/lib/format";
import { isServerMessage, showServerMessage } from "@/lib/messages";

interface AppLayoutProps {
    children: React.ReactNode;
    title?: string;
}

const STORAGE_KEY = "paperless.sidebar.collapsed";

/** `external` links leave this domain, such as to the platform domain, so they skip Inertia. */
type NavigationItem = {
    label: string;
    icon: typeof IconHome;
    href: string;
    external?: boolean;
    /** Active only on its own URL, not on the pages beneath it. */
    exact?: boolean;
    /** Opens in a new tab, for tools outside the app. */
    newTab?: boolean;
};

type LocalTool = { label: string; url: string };

/** The local tools that answer, so a stopped container isn't linked. */
function useRunningTools(tools: LocalTool[]): LocalTool[] {
    const [running, setRunning] = useState<string[]>([]);
    const urls = tools.map((tool) => tool.url).join(" ");

    useEffect(() => {
        if (!urls) return;

        let cancelled = false;
        // An opaque answer is enough to know it's up; only a stopped one fails to connect.
        Promise.all(
            urls.split(" ").map((url) =>
                fetch(url, { mode: "no-cors" }).then(
                    () => url,
                    () => null,
                ),
            ),
        ).then((answered) => {
            if (!cancelled) setRunning(answered.filter((url) => url !== null));
        });

        return () => {
            cancelled = true;
        };
    }, [urls]);

    return tools.filter((tool) => running.includes(tool.url));
}

const navigation: NavigationItem[] = [
    { label: "Overview", icon: IconHome, href: "/dashboard" },
    { label: "Documents", icon: IconFiles, href: "/documents" },
    { label: "Workflows", icon: IconGalaxy, href: "/workflows" },
    { label: "Signatures", icon: IconSignature, href: "/signatures" },
    { label: "Folders", icon: IconFolder, href: "/folders" },
];

const usersNavigation: NavigationItem = { label: "Users", icon: IconUsers, href: "/users" };
const rolesNavigation: NavigationItem = { label: "Roles", icon: IconShieldLock, href: "/roles" };
const groupsNavigation: NavigationItem = { label: "Groups", icon: IconUserCircle, href: "/groups" };
const organizationOverview: NavigationItem = {
    label: "Overview",
    icon: IconBuilding,
    href: "/organization",
    exact: true,
};
const organizationDocuments: NavigationItem = {
    label: "All documents",
    icon: IconFiles,
    href: "/organization/documents",
};
const organizationWorkflows: NavigationItem = {
    label: "All workflows",
    icon: IconGalaxy,
    href: "/organization/workflows",
};
const organizationFolders: NavigationItem = {
    label: "All folders",
    icon: IconFolder,
    href: "/organization/folders",
};
const organizationImpersonationLogs: NavigationItem = {
    label: "Impersonation logs",
    icon: IconUserShare,
    href: "/organization/impersonation-logs",
};
const organizationNotifications: NavigationItem = {
    label: "Notifications",
    icon: IconBell,
    href: "/organization/notifications",
};
const platformNotificationsNavigation: NavigationItem = {
    label: "Notifications",
    icon: IconBell,
    href: "/platform/notifications",
};
const platformImpersonationLogsNavigation: NavigationItem = {
    label: "Impersonation logs",
    icon: IconUserShare,
    href: "/platform/impersonation-logs",
};
const platformUsersNavigation: NavigationItem = {
    label: "All users",
    icon: IconUsersGroup,
    href: "/platform/users",
};
const platformTenantsNavigation: NavigationItem = {
    label: "Organizations",
    icon: IconBuilding,
    href: "/platform/tenants",
};
const platformFeaturesNavigation: NavigationItem = {
    label: "Features",
    icon: IconFlag,
    href: "/platform/features",
};
const platformSettingsNavigation: NavigationItem = {
    label: "Platform settings",
    icon: IconSettings,
    href: "/platform/settings",
};
const platformNavigation = [
    platformUsersNavigation,
    platformTenantsNavigation,
    platformImpersonationLogsNavigation,
    platformNotificationsNavigation,
    platformFeaturesNavigation,
    platformSettingsNavigation,
];

const preferences: NavigationItem[] = [
    { label: "Settings", icon: IconSettings, href: "/settings" },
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

/** The product, with the organization it's serving underneath. */
function Brand({ logoUrl, subtitle }: { logoUrl?: string | null; subtitle?: string }) {
    const mark = logoUrl ? (
        <Box
            w={36}
            h={36}
            p={4}
            style={{
                borderRadius: "var(--mantine-radius-md)",
                border: "1px solid var(--mantine-color-default-border)",
                background: "var(--mantine-color-body)",
                display: "grid",
                placeItems: "center",
                flexShrink: 0,
            }}
        >
            <Image src={logoUrl} alt="" h="100%" w="100%" fit="contain" />
        </Box>
    ) : (
        <Avatar
            name={subtitle ?? "Paperless"}
            variant="gradient"
            gradient={{ from: "indigo", to: "cyan", deg: 135 }}
            radius="md"
            size={36}
        />
    );

    return (
        <UnstyledButton component={Link} href="/dashboard" aria-label="Paperless home">
            <Group gap="sm" wrap="nowrap">
                {mark}
                <Stack gap={2} style={{ minWidth: 0 }}>
                    <Text fw={800} size="lg" lh={1} style={{ letterSpacing: "-0.02em" }}>
                        Paperless
                    </Text>
                    {subtitle && (
                        <Text
                            size="10px"
                            fw={600}
                            c="dimmed"
                            tt="uppercase"
                            lh={1.2}
                            truncate="end"
                            maw={{ base: 140, sm: 240 }}
                            style={{ letterSpacing: "0.08em" }}
                        >
                            {subtitle}
                        </Text>
                    )}
                </Stack>
            </Group>
        </UnstyledButton>
    );
}

export default function AppLayout({ children, title = "Paperless" }: AppLayoutProps) {
    const [opened, { toggle, close }] = useDisclosure();
    const [collapsed, setCollapsed] = useState(getInitialSidebarState);

    const { url, flash } = usePage();
    const {
        can_view_users: canViewUsers,
        can_manage_roles: canManageRoles,
        can_manage_groups: canManageGroups,
        can_manage_organization: canManageOrganization,
        can_view_all_documents: canViewAllDocuments,
        can_view_all_workflows: canViewAllWorkflows,
        can_reassign_folders: canReassignFolders,
        can_view_impersonation_logs: canViewImpersonationLogs,
        can_manage_notifications: canManageNotifications,
        show_folders: showFolders,
        on_platform: onPlatform,
        platform_url: platformUrl,
        local_tools: localTools,
        organization_name: organizationName,
        organization_logo_url: organizationLogoUrl,
        timezone,
    } = useSharedPageProps();
    // Before the page renders, so every time on it is shown in the person's timezone.
    setDisplayTimeZone(timezone);

    // Actions that redirect back flash a `message` for the user.
    useEffect(() => {
        if (isServerMessage(flash.message)) showServerMessage(flash.message);
    }, [flash]);
    const organizationNavigation = [
        ...(canManageOrganization ? [organizationOverview] : []),
        ...(canViewAllDocuments ? [organizationDocuments] : []),
        ...(canViewAllWorkflows ? [organizationWorkflows] : []),
        ...(canReassignFolders ? [organizationFolders] : []),
        ...(canViewImpersonationLogs ? [organizationImpersonationLogs] : []),
        ...(canManageNotifications ? [organizationNotifications] : []),
    ];

    const localToolsNavigation: NavigationItem[] = useRunningTools(localTools).map((tool) => ({
        label: tool.label,
        icon: tool.label === "Mailpit" ? IconMail : IconDatabase,
        href: tool.url,
        external: true,
        newTab: true,
    }));

    const impersonating = useImpersonating();
    // The mobile drawer has room for labels, so it always shows them.
    const isMobile = useMediaQuery("(max-width: 48em)", false);
    const compact = collapsed && !isMobile;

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

    function renderNavLink(item: NavigationItem) {
        const Icon = item.icon;
        const active =
            !item.external &&
            (item.exact ? url.split("?")[0] === item.href : isActive(url, item.href));
        // Mantine's polymorphic props take one component type, so the plain anchor is cast to it.
        const linkProps = {
            component: (item.external ? "a" : Link) as typeof Link,
            href: item.href,
            ...(item.newTab ? { target: "_blank", rel: "noreferrer" } : {}),
        };

        if (!compact) {
            return (
                <NavLink
                    key={item.href}
                    {...linkProps}
                    label={item.label}
                    leftSection={<Icon size={20} stroke={1.5} />}
                    active={active}
                    onClick={close}
                    variant="light"
                />
            );
        }

        return (
            <Tooltip key={item.href} label={item.label} position="right" withArrow>
                <ActionIcon
                    {...linkProps}
                    onClick={close}
                    size={44}
                    radius="md"
                    variant={active ? "light" : "subtle"}
                    color={active ? undefined : "gray"}
                    aria-label={item.label}
                    aria-current={active ? "page" : undefined}
                >
                    <Icon size={20} stroke={1.5} />
                </ActionIcon>
            </Tooltip>
        );
    }

    function renderGroup(label: string, items: NavigationItem[]) {
        return (
            <Stack gap={compact ? 6 : 2} align={compact ? "center" : "stretch"}>
                {compact ? (
                    <Divider w={32} my={6} />
                ) : (
                    <Text size="xs" fw={700} c="dimmed" tt="uppercase" mt="md" mb={6}>
                        {label}
                    </Text>
                )}

                {items.map(renderNavLink)}
            </Stack>
        );
    }

    return (
        <>
            <Head title={title} />
            <UserNotifications />

            <AppShell
                header={{ height: impersonating ? 64 + IMPERSONATION_BANNER_HEIGHT : 64 }}
                navbar={{
                    width: collapsed ? 72 : 260,
                    breakpoint: "sm",
                    collapsed: { mobile: !opened },
                }}
                padding="lg"
                transitionDuration={200}
                transitionTimingFunction="ease"
            >
                <AppShell.Header
                    style={
                        impersonating
                            ? { borderBottomColor: "var(--mantine-color-orange-6)" }
                            : undefined
                    }
                >
                    <ImpersonationBanner />

                    <Group h={64} px="md" justify="space-between">
                        <Group>
                            <Burger opened={opened} onClick={toggle} hiddenFrom="sm" size="sm" />

                            <Brand
                                logoUrl={organizationLogoUrl}
                                subtitle={
                                    onPlatform ? "Platform admin" : (organizationName ?? undefined)
                                }
                            />
                        </Group>

                        <Group gap="sm">
                            <Text size="sm" c="dimmed">
                                v0.0.1
                            </Text>

                            <NotificationBell />
                            <ColorSchemeToggle />
                            <UserMenu />
                        </Group>
                    </Group>
                </AppShell.Header>

                <AppShell.Navbar p={compact ? "sm" : "md"}>
                    {/* Scrolls when the links are taller than the window, such as when collapsed. */}
                    <AppShell.Section
                        grow
                        component={ScrollArea}
                        type="scroll"
                        scrollbarSize={6}
                        mx={compact ? "-sm" : "-md"}
                        px={compact ? "sm" : "md"}
                    >
                        {/* The first group's divider would sit under nothing, so it gets none. */}
                        <Stack gap={compact ? 6 : 2} align={compact ? "center" : "stretch"}>
                            {!compact && (
                                <Text size="xs" fw={700} c="dimmed" tt="uppercase" mb={6}>
                                    {onPlatform ? "Platform admin" : "Workspace"}
                                </Text>
                            )}

                            {onPlatform
                                ? platformNavigation.map(renderNavLink)
                                : [
                                      ...navigation.filter(
                                          (item) => showFolders || item.href !== "/folders",
                                      ),
                                      ...(canViewUsers ? [usersNavigation] : []),
                                      ...(canManageRoles ? [rolesNavigation] : []),
                                      ...(canManageGroups ? [groupsNavigation] : []),
                                  ].map(renderNavLink)}
                        </Stack>

                        {!onPlatform &&
                            platformUrl &&
                            renderGroup(
                                "Platform admin",
                                platformNavigation.map((item) => ({
                                    ...item,
                                    href: new URL(item.href, platformUrl).toString(),
                                    external: true,
                                })),
                            )}

                        {!onPlatform &&
                            organizationNavigation.length > 0 &&
                            renderGroup("Organization", organizationNavigation)}

                        {!onPlatform && renderGroup("Preferences", preferences)}

                        {localToolsNavigation.length > 0 &&
                            renderGroup("Local tools", localToolsNavigation)}
                    </AppShell.Section>

                    <AppShell.Section visibleFrom="sm" pt="sm">
                        <Group justify={compact ? "center" : "flex-end"}>
                            <Tooltip
                                label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
                                position="right"
                                withArrow
                            >
                                <ActionIcon
                                    onClick={toggleSidebar}
                                    variant="subtle"
                                    color="gray"
                                    size={compact ? 44 : "lg"}
                                    radius="md"
                                    aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
                                >
                                    {collapsed ? (
                                        <IconLayoutSidebarLeftExpand size={20} stroke={1.5} />
                                    ) : (
                                        <IconLayoutSidebarLeftCollapse size={20} stroke={1.5} />
                                    )}
                                </ActionIcon>
                            </Tooltip>
                        </Group>
                    </AppShell.Section>
                </AppShell.Navbar>

                <AppShell.Main>
                    <TimeZoneNotice />
                    {children}
                </AppShell.Main>
            </AppShell>
        </>
    );
}
