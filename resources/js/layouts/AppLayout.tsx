import { Head, Link, usePage } from "@inertiajs/react";
import {
    ActionIcon,
    AppShell,
    Avatar,
    Badge,
    Box,
    Burger,
    Divider,
    Group,
    Image,
    Indicator,
    NavLink,
    ScrollArea,
    Skeleton,
    Stack,
    Text,
    Tooltip,
    UnstyledButton,
    useDirection,
} from "@mantine/core";
import { clamp, useDisclosure, useLocalStorage, useMediaQuery, useSplitter } from "@mantine/hooks";
import {
    IconBell,
    IconBug,
    IconBuilding,
    IconCash,
    IconDatabase,
    IconFileCertificate,
    IconFiles,
    IconFileText,
    IconFlag,
    IconFlame,
    IconFolder,
    IconGalaxy,
    IconHome,
    IconLanguage,
    IconLayoutSidebarLeftCollapse,
    IconLayoutSidebarLeftExpand,
    IconMail,
    IconPercentage,
    IconReceipt,
    IconSettings,
    IconShieldCheck,
    IconShieldLock,
    IconSignature,
    IconUserCircle,
    IconUserShare,
    IconUsers,
    IconUsersGroup,
} from "@tabler/icons-react";
import { Fragment, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import ImpersonationBanner, {
    IMPERSONATION_BANNER_HEIGHT,
    useImpersonating,
} from "@/components/ImpersonationBanner";
import LanguagePreviewToggle from "@/components/LanguagePreviewToggle";
import LegalLinks from "@/components/LegalLinks";
import NotificationBell from "@/components/NotificationBell";
import PlatformBanner, {
    PLATFORM_BANNER_HEIGHT,
    usePlatformBanner,
} from "@/components/PlatformBanner";
import SearchSpotlight, {
    PageSearchTrigger,
    type SearchPage,
    SearchTrigger,
} from "@/components/SearchSpotlight";
import TimeZoneNotice from "@/components/TimeZoneNotice";
import UploadTray from "@/components/UploadTray";
import UserMenu from "@/components/UserMenu";
import UserNotifications from "@/components/UserNotifications";
import { useNavigation, useNavigationRefresh, usePlatformNavigation } from "@/hooks/use-navigation";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { directionOf, setDisplayTimeZone } from "@/lib/format";
import { isServerMessage, showServerMessage } from "@/lib/messages";
import { url } from "@/lib/url";

interface AppLayoutProps {
    children: React.ReactNode;
    title?: string;
}

/**
 * The sidebar's widths on larger screens: the icon rail it folds to, and the range it can be dragged
 * to. Dragged narrower than `snap`, it folds to the rail.
 */
const SIDEBAR = { rail: 72, min: 200, default: 260, max: 360, snap: 150 };

/** `external` links leave this domain, such as to the platform domain, so they skip Inertia. */
type NavigationItem = {
    /** A key under `layout:nav`; local tools give their own `name` instead. */
    labelKey?: NavigationKey;
    /** A name shown as given, such as a local tool's from the server. */
    name?: string;
    icon: typeof IconHome;
    href: string;
    external?: boolean;
    /** Active only on its own URL, not on the pages beneath it. */
    exact?: boolean;
    /** Opens in a new tab, for tools outside the app. */
    newTab?: boolean;
    /** How many things there wait for the person, shown beside it when more than none. */
    count?: number;
};

type LocalTool = { label: string; url: string };
type NavigationKey = keyof typeof import("@/i18n/en/layout.json")["nav"];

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
    { labelKey: "overview", icon: IconHome, href: url.GET("/dashboard") },
    { labelKey: "documents", icon: IconFiles, href: url.GET("/documents") },
    { labelKey: "workflows", icon: IconGalaxy, href: url.GET("/workflows") },
    { labelKey: "signatures", icon: IconSignature, href: url.GET("/signatures") },
    { labelKey: "folders", icon: IconFolder, href: url.GET("/folders") },
    { labelKey: "verifications", icon: IconShieldCheck, href: url.GET("/verifications") },
];

const usersNavigation: NavigationItem = {
    labelKey: "users",
    icon: IconUsers,
    href: url.GET("/users"),
};
const rolesNavigation: NavigationItem = {
    labelKey: "roles",
    icon: IconShieldLock,
    href: url.GET("/roles"),
};
const groupsNavigation: NavigationItem = {
    labelKey: "groups",
    icon: IconUserCircle,
    href: url.GET("/groups"),
};
const organizationOverview: NavigationItem = {
    labelKey: "organizationOverview",
    icon: IconBuilding,
    href: url.GET("/organization"),
    exact: true,
};
const organizationPlan: NavigationItem = {
    labelKey: "plan",
    icon: IconReceipt,
    href: url.GET("/organization/plan"),
};
const organizationDocuments: NavigationItem = {
    labelKey: "allDocuments",
    icon: IconFiles,
    href: url.GET("/organization/documents"),
};
const organizationWorkflows: NavigationItem = {
    labelKey: "allWorkflows",
    icon: IconGalaxy,
    href: url.GET("/organization/workflows"),
};
const organizationFolders: NavigationItem = {
    labelKey: "allFolders",
    icon: IconFolder,
    href: url.GET("/organization/folders"),
};
const organizationImpersonationLogs: NavigationItem = {
    labelKey: "impersonationLogs",
    icon: IconUserShare,
    href: url.GET("/organization/impersonation-logs"),
};
const organizationNotifications: NavigationItem = {
    labelKey: "notifications",
    icon: IconBell,
    href: url.GET("/organization/notifications"),
};
const platformNotificationsNavigation: NavigationItem = {
    labelKey: "notifications",
    icon: IconBell,
    href: url.GET("/platform/notifications"),
};
const platformImpersonationLogsNavigation: NavigationItem = {
    labelKey: "impersonationLogs",
    icon: IconUserShare,
    href: url.GET("/platform/impersonation-logs"),
};
const platformUsersNavigation: NavigationItem = {
    labelKey: "allUsers",
    icon: IconUsersGroup,
    href: url.GET("/platform/users"),
};
const platformTenantsNavigation: NavigationItem = {
    labelKey: "organizations",
    icon: IconBuilding,
    href: url.GET("/platform/tenants"),
};
const platformFeaturesNavigation: NavigationItem = {
    labelKey: "features",
    icon: IconFlag,
    href: url.GET("/platform/features"),
};
const platformLanguagesNavigation: NavigationItem = {
    labelKey: "languages",
    icon: IconLanguage,
    href: url.GET("/platform/languages"),
};
const platformLegalNavigation: NavigationItem = {
    labelKey: "legalDocuments",
    icon: IconFileCertificate,
    href: url.GET("/platform/legal"),
};
const platformPlansNavigation: NavigationItem = {
    labelKey: "plans",
    icon: IconReceipt,
    href: url.GET("/platform/plans"),
};
const platformBillingNavigation: NavigationItem = {
    labelKey: "billing",
    icon: IconCash,
    href: url.GET("/platform/billing"),
};
const platformTaxesNavigation: NavigationItem = {
    labelKey: "taxes",
    icon: IconPercentage,
    href: url.GET("/platform/tax-rates"),
};
const platformLogsNavigation: NavigationItem = {
    labelKey: "logs",
    icon: IconFileText,
    href: url.GET("/platform/logs"),
};
const platformSettingsNavigation: NavigationItem = {
    labelKey: "platformSettings",
    icon: IconSettings,
    href: url.GET("/platform/settings"),
};
const platformNavigation = [
    platformUsersNavigation,
    platformTenantsNavigation,
    platformPlansNavigation,
    platformBillingNavigation,
    platformTaxesNavigation,
    platformImpersonationLogsNavigation,
    platformNotificationsNavigation,
    platformFeaturesNavigation,
    platformLanguagesNavigation,
    platformLegalNavigation,
    platformLogsNavigation,
    platformSettingsNavigation,
];

const preferences: NavigationItem[] = [
    { labelKey: "settings", icon: IconSettings, href: url.GET("/settings") },
];

function isActive(url: string, href: string) {
    return href === "/" ? url === "/" : url === href || url.startsWith(`${href}/`);
}

/** The product, with the organization it's serving underneath. */
function Brand({ logoUrl, subtitle }: { logoUrl?: string | null; subtitle?: string }) {
    const { t } = useTranslation("layout");
    // Small spaced capitals suit an English name, not a Dhivehi one.
    const thaana = subtitle !== undefined && directionOf(subtitle) === "rtl";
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
            variant="filled"
            color="forest.9"
            radius="md"
            size={36}
        />
    );

    return (
        <UnstyledButton
            component={Link}
            href={url.GET("/dashboard")}
            aria-label={t("home")}
            style={{ minWidth: 0 }}
        >
            <Group gap="sm" wrap="nowrap" style={{ minWidth: 0 }}>
                {mark}
                {/* On a phone the mark alone, so the controls beside it keep their room. */}
                <Stack gap={2} style={{ minWidth: 0 }} visibleFrom="xs">
                    <Text
                        fw={800}
                        size="lg"
                        lh={1}
                        truncate="end"
                        style={{ letterSpacing: "-0.02em" }}
                    >
                        Paperless
                    </Text>
                    {subtitle && (
                        <Text
                            size={thaana ? "xs" : "10px"}
                            fw={600}
                            c="dimmed"
                            tt={thaana ? undefined : "uppercase"}
                            lh={1.2}
                            truncate="end"
                            maw={{ base: 140, sm: 240 }}
                            style={thaana ? undefined : { letterSpacing: "0.08em" }}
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
    const { t } = useTranslation("layout");
    const [opened, { toggle, close }] = useDisclosure();
    const [collapsed, setCollapsed] = useLocalStorage({
        key: "paperless.sidebar.collapsed",
        defaultValue: false,
        getInitialValueInEffect: false,
    });

    const { url: currentUrl, flash } = usePage();
    useNavigationRefresh();
    const {
        can_view_users: canViewUsers,
        can_manage_roles: canManageRoles,
        can_manage_groups: canManageGroups,
        can_manage_organization: canManageOrganization,
        can_manage_plan: canManagePlan,
        can_view_all_documents: canViewAllDocuments,
        can_view_all_workflows: canViewAllWorkflows,
        can_reassign_folders: canReassignFolders,
        can_view_impersonation_logs: canViewImpersonationLogs,
        can_manage_notifications: canManageNotifications,
        show_folders: showFolders,
        loading: navigationLoading,
    } = useNavigation();
    const {
        on_platform: onPlatform,
        platform_url: platformUrl,
        local_tools: localTools,
        organization_name: organizationName,
        organization_logo_url: organizationLogoUrl,
        timezone,
    } = useSharedPageProps();
    const { billingWaiting } = usePlatformNavigation(onPlatform);
    // Before the page renders, so every time on it is shown in the person's timezone.
    setDisplayTimeZone(timezone);

    // Actions that redirect back flash a `message` for the user.
    useEffect(() => {
        if (isServerMessage(flash.message)) showServerMessage(flash.message);
    }, [flash]);
    const organizationNavigation = [
        ...(canManageOrganization ? [organizationOverview] : []),
        ...(canManagePlan ? [organizationPlan] : []),
        ...(canViewAllDocuments ? [organizationDocuments] : []),
        ...(canViewAllWorkflows ? [organizationWorkflows] : []),
        ...(canReassignFolders ? [organizationFolders] : []),
        ...(canViewImpersonationLogs ? [organizationImpersonationLogs] : []),
        ...(canManageNotifications ? [organizationNotifications] : []),
    ];

    // Local tools reach only platform admins in development, as does the route that fails on
    // purpose. It's linked, never probed like the tools: each visit fails, and alerts.
    const testError = (panic: boolean) => {
        const path = url.GET("/platform/test-error", { params: { query: { panic } } });

        return platformUrl ? new URL(path, platformUrl).toString() : path;
    };
    const localToolsNavigation: NavigationItem[] = [
        ...useRunningTools(localTools).map((tool) => ({
            name: tool.label,
            icon: tool.label === "Mailpit" ? IconMail : IconDatabase,
            href: tool.url,
            external: true,
            newTab: true,
        })),
        ...(localTools.length > 0
            ? [
                  {
                      labelKey: "testError" as const,
                      icon: IconBug,
                      href: testError(false),
                      external: true,
                      newTab: true,
                  },
                  {
                      labelKey: "testPanic" as const,
                      icon: IconFlame,
                      href: testError(true),
                      external: true,
                      newTab: true,
                  },
              ]
            : []),
    ];

    const impersonating = useImpersonating();
    const banner = usePlatformBanner();
    // The mobile drawer has room for labels, so it always shows them.
    const isMobile = useMediaQuery("(max-width: 48em)", false);
    const { dir } = useDirection();
    const [sidebarWidth, setSidebarWidth] = useLocalStorage({
        key: "paperless.sidebar.width",
        defaultValue: SIDEBAR.default,
        getInitialValueInEffect: false,
    });
    // The width while the sidebar's edge is dragged, before it settles.
    const [dragWidth, setDragWidth] = useState<number | null>(null);
    const dragging = useRef(false);
    const railShown = !isMobile && (dragWidth !== null ? dragWidth < SIDEBAR.snap : collapsed);
    const navbarWidth = railShown
        ? SIDEBAR.rail
        : clamp(dragWidth ?? sidebarWidth, SIDEBAR.min, SIDEBAR.max);

    /** Settles a dragged or keyed width: folded to the rail below `snap`, else kept for next time. */
    function settle(width: number) {
        setDragWidth(null);
        if (width < SIDEBAR.snap) return setCollapsed(true);
        setCollapsed(false);
        setSidebarWidth(Math.round(clamp(width, SIDEBAR.min, SIDEBAR.max)));
    }

    // The sidebar is fixed in place, so the splitter measures the whole shell and moves its edge.
    const sidebarSplitter = useSplitter({
        panels: [
            {
                defaultSize: `${SIDEBAR.default}px`,
                min: `${SIDEBAR.rail}px`,
                max: `${SIDEBAR.max}px`,
            },
            { defaultSize: 1 },
        ],
        sizes: [`${navbarWidth}px`, 1],
        onResizeStart: () => {
            dragging.current = true;
        },
        onSizeChange: (sizes) => {
            const width = Number.parseFloat(String(sizes[0]));
            if (dragging.current) return setDragWidth(width);
            // The arrow keys resize in steps, without a drag to end, and step straight across
            // the gap between the rail and the narrowest open sidebar.
            if (width > navbarWidth) settle(railShown ? SIDEBAR.min : width);
            else settle(width < SIDEBAR.min ? SIDEBAR.rail : width);
        },
        onResizeEnd: (_, sizes) => {
            dragging.current = false;
            settle(Number.parseFloat(String(sizes[0])));
        },
        step: "16px",
        shiftStep: "64px",
        dir,
        resetOnDoubleClick: false,
        enabled: !isMobile,
    });

    const labelOf = (item: NavigationItem) =>
        item.labelKey ? t(`nav.${item.labelKey}`) : (item.name ?? "");

    const workspaceNavigation = [
        ...navigation.filter((item) => showFolders || item.href !== url.GET("/folders")),
        ...(canViewUsers ? [usersNavigation] : []),
        ...(canManageRoles ? [rolesNavigation] : []),
        ...(canManageGroups ? [groupsNavigation] : []),
    ];
    const platformLinks = platformUrl
        ? platformNavigation.map((item) => ({
              ...item,
              href: new URL(item.href, platformUrl).toString(),
              external: true,
          }))
        : [];

    // The sidebar's groups, in order, leaving out any with nothing in them.
    const groups = (
        onPlatform
            ? [
                  {
                      label: t("groups.platformAdmin"),
                      items: platformNavigation.map((item) =>
                          item === platformBillingNavigation
                              ? { ...item, count: billingWaiting }
                              : item,
                      ),
                  },
                  { label: t("groups.localTools"), items: localToolsNavigation },
              ]
            : [
                  { label: t("groups.workspace"), items: workspaceNavigation },
                  { label: t("groups.platformAdmin"), items: platformLinks },
                  { label: t("groups.organization"), items: organizationNavigation },
                  { label: t("groups.preferences"), items: preferences },
                  { label: t("groups.localTools"), items: localToolsNavigation },
              ]
    ).filter((group) => group.items.length > 0);

    // Every page the sidebar links to, for the search to go to by name.
    const searchPages: SearchPage[] = groups.flatMap(({ label: group, items }) =>
        items.map((item) => ({
            label: labelOf(item),
            group,
            href: item.href,
            icon: item.icon,
            external: item.external,
            newTab: item.newTab,
        })),
    );

    function renderNavLink(item: NavigationItem) {
        const Icon = item.icon;
        const label = labelOf(item);
        const active =
            !item.external &&
            (item.exact ? currentUrl.split("?")[0] === item.href : isActive(currentUrl, item.href));
        // Mantine's polymorphic props take one component type, so the plain anchor is cast to it.
        const linkProps = {
            component: (item.external ? "a" : Link) as typeof Link,
            href: item.href,
            ...(item.newTab ? { target: "_blank", rel: "noreferrer" } : {}),
        };

        if (!railShown) {
            return (
                <NavLink
                    key={item.href}
                    {...linkProps}
                    label={label}
                    leftSection={<Icon size={20} stroke={1.5} />}
                    rightSection={
                        item.count ? (
                            <Badge size="sm" variant="filled" circle={item.count < 10}>
                                {item.count}
                            </Badge>
                        ) : undefined
                    }
                    active={active}
                    onClick={close}
                    variant="light"
                />
            );
        }

        return (
            <Tooltip key={item.href} label={label} position="right" withArrow>
                <ActionIcon
                    {...linkProps}
                    onClick={close}
                    size={44}
                    radius="md"
                    variant={active ? "light" : "subtle"}
                    color={active ? undefined : "gray"}
                    aria-label={label}
                    aria-current={active ? "page" : undefined}
                >
                    <Indicator disabled={!item.count} size={8} offset={2}>
                        <Icon size={20} stroke={1.5} />
                    </Indicator>
                </ActionIcon>
            </Tooltip>
        );
    }

    function renderGroup(label: string, items: NavigationItem[], first: boolean) {
        return (
            <Stack key={label} gap={railShown ? 6 : 2} align={railShown ? "center" : "stretch"}>
                {/* The first group's divider would sit under nothing, so it gets none. */}
                {railShown ? (
                    !first && <Divider w={32} my={6} />
                ) : (
                    <Text
                        size="xs"
                        fw={700}
                        c="dimmed"
                        tt="uppercase"
                        mt={first ? undefined : "md"}
                        mb={6}
                    >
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
                header={{
                    height:
                        64 +
                        (impersonating ? IMPERSONATION_BANNER_HEIGHT : 0) +
                        (banner ? PLATFORM_BANNER_HEIGHT : 0),
                }}
                ref={sidebarSplitter.ref}
                navbar={{
                    width: navbarWidth,
                    breakpoint: "sm",
                    collapsed: { mobile: !opened },
                }}
                padding="lg"
                // Follows the pointer at once while the sidebar's edge is dragged.
                transitionDuration={dragWidth === null ? 200 : 0}
                transitionTimingFunction="ease"
            >
                <AppShell.Header
                    style={
                        impersonating
                            ? { borderBottomColor: "var(--mantine-color-orange-6)" }
                            : undefined
                    }
                >
                    <PlatformBanner />
                    <ImpersonationBanner />

                    <Group h={64} px="md" justify="space-between" wrap="nowrap" gap="xs">
                        {/*
                          The two sides share the width equally, so the search between them sits in
                          the middle of the page. The brand gives way to the controls on narrow
                          screens, the organization's name first.
                        */}
                        <Group
                            wrap="nowrap"
                            gap="sm"
                            style={{ flex: "1 1 0", minWidth: 0, overflow: "hidden" }}
                        >
                            <Burger opened={opened} onClick={toggle} hiddenFrom="sm" size="sm" />

                            <Brand
                                logoUrl={organizationLogoUrl}
                                subtitle={
                                    onPlatform
                                        ? t("groups.platformAdmin")
                                        : (organizationName ?? undefined)
                                }
                            />
                        </Group>

                        {!onPlatform && (
                            <>
                                <SearchSpotlight pages={searchPages} />
                                <Box
                                    visibleFrom="sm"
                                    px="md"
                                    style={{ flex: "0 1 720px", minWidth: 0 }}
                                >
                                    <SearchTrigger />
                                </Box>
                            </>
                        )}

                        <Group gap={6} wrap="nowrap" justify="flex-end" style={{ flex: "1 0 0" }}>
                            {!onPlatform && (
                                <Box hiddenFrom="sm">
                                    <SearchTrigger compact />
                                </Box>
                            )}
                            <NotificationBell />
                            <LanguagePreviewToggle />
                            <UserMenu />
                        </Group>
                    </Group>
                </AppShell.Header>

                <AppShell.Navbar p={railShown ? "sm" : "md"}>
                    {/* Scrolls when the links are taller than the window, such as when collapsed, with its
                        scrollbar showing so the links below aren't missed. */}
                    <AppShell.Section
                        grow
                        component={ScrollArea}
                        type="auto"
                        scrollbarSize={6}
                        mx={railShown ? "-sm" : "-md"}
                        px={railShown ? "sm" : "md"}
                    >
                        {!onPlatform && (
                            <Stack
                                align={railShown ? "center" : "stretch"}
                                mb={railShown ? 6 : "md"}
                            >
                                <PageSearchTrigger compact={railShown} onOpen={close} />
                            </Stack>
                        )}

                        {groups.map(({ label, items }, index) => (
                            <Fragment key={label}>
                                {renderGroup(label, items, index === 0)}
                                {index === 0 && navigationLoading && !onPlatform && (
                                    <NavigationSkeleton rail={railShown} />
                                )}
                            </Fragment>
                        ))}
                    </AppShell.Section>

                    {!isMobile && (
                        // biome-ignore lint/a11y/useSemanticElements: an <hr> can't take focus or be dragged.
                        <div
                            className="sidebar-resizer"
                            {...sidebarSplitter.getHandleProps({ index: 0 })}
                            role="separator"
                            aria-orientation="vertical"
                            aria-label={t("sidebar.resize")}
                            title={t("sidebar.dragToResize")}
                            data-active={sidebarSplitter.activeHandle === 0 || undefined}
                            onDoubleClick={() => {
                                setCollapsed(false);
                                setSidebarWidth(SIDEBAR.default);
                            }}
                        />
                    )}

                    <AppShell.Section visibleFrom="sm" pt="sm">
                        <Group justify={railShown ? "center" : "flex-end"}>
                            <Tooltip
                                label={collapsed ? t("sidebar.expand") : t("sidebar.collapse")}
                                position="right"
                                withArrow
                            >
                                <ActionIcon
                                    onClick={() => setCollapsed(!collapsed)}
                                    variant="subtle"
                                    color="gray"
                                    size={railShown ? 44 : "lg"}
                                    radius="md"
                                    aria-label={
                                        collapsed ? t("sidebar.expand") : t("sidebar.collapse")
                                    }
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
                    <Box component="footer" mt="xl" pt="md" pb="xs">
                        <LegalLinks justify="center" />
                    </Box>
                </AppShell.Main>
            </AppShell>
            <UploadTray />
        </>
    );
}

const SKELETON_ROWS = ["a", "b", "c", "d"];

/**
 * Where the links someone's permissions decide will go, until their navigation has loaded: on a
 * tab's first page, as later pages keep it.
 */
function NavigationSkeleton({ rail }: { rail: boolean }) {
    return (
        <Stack
            gap={rail ? 6 : 2}
            align={rail ? "center" : "stretch"}
            mt={rail ? 6 : "md"}
            aria-busy
        >
            {SKELETON_ROWS.map((row) =>
                rail ? (
                    <Skeleton key={row} height={44} width={44} radius="md" />
                ) : (
                    <Skeleton key={row} height={36} radius="sm" />
                ),
            )}
        </Stack>
    );
}
