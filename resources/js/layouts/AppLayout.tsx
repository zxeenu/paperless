import { Head, Link, usePage } from "@inertiajs/react";
import { AppShell, Burger, Group, NavLink, ScrollArea, Text, Title } from "@mantine/core";
import { useDisclosure } from "@mantine/hooks";
import {
    IconFiles,
    IconFolder,
    IconGalaxy,
    IconHome,
    IconSettings,
    IconSignature,
} from "@tabler/icons-react";

interface AppLayoutProps {
    children: React.ReactNode;
    title?: string;
}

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

export default function AppLayout({ children, title = "Paperless" }: AppLayoutProps) {
    const [opened, { toggle }] = useDisclosure();
    const { url } = usePage();

    return (
        <>
            <Head title={title} />

            <AppShell
                header={{ height: 64 }}
                navbar={{
                    width: 260,
                    breakpoint: "sm",
                    collapsed: { mobile: !opened },
                }}
                padding="lg"
            >
                <AppShell.Header>
                    <Group h="100%" px="md" justify="space-between">
                        <Group>
                            <Burger opened={opened} onClick={toggle} hiddenFrom="sm" size="sm" />
                            <Title order={3}>Paperless</Title>
                        </Group>

                        <Group>
                            <Text size="sm" c="dimmed">
                                v0.0.1
                            </Text>
                        </Group>
                    </Group>
                </AppShell.Header>

                <AppShell.Navbar p="md">
                    <AppShell.Section grow component={ScrollArea}>
                        <Text size="xs" fw={700} c="dimmed" mb="sm" tt="uppercase">
                            Workspace
                        </Text>

                        {navigation.map((item) => (
                            <NavLink
                                key={item.href}
                                component={Link}
                                href={item.href}
                                label={item.label}
                                leftSection={<item.icon size={18} stroke={1.5} />}
                                active={isActive(url, item.href)}
                                onClick={() => opened && toggle()}
                            />
                        ))}
                    </AppShell.Section>

                    <AppShell.Section>
                        <NavLink
                            component={Link}
                            href="/settings"
                            label="Settings"
                            leftSection={<IconSettings size={18} stroke={1.5} />}
                            active={isActive(url, "/settings")}
                            onClick={() => opened && toggle()}
                        />
                    </AppShell.Section>
                </AppShell.Navbar>

                <AppShell.Main>{children}</AppShell.Main>
            </AppShell>
        </>
    );
}
