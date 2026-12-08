import {
    Box,
    Button,
    Divider,
    Group,
    Paper,
    PasswordInput,
    Stack,
    Tabs,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconBell, IconLock, IconUser } from "@tabler/icons-react";
import type { ReactNode } from "react";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import PlaceholderNotice from "@/components/PlaceholderNotice";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["SettingsPageProps"];

function Section({
    title,
    description,
    children,
}: {
    title: string;
    description: string;
    children: ReactNode;
}) {
    return (
        <Paper withBorder radius="sm" p="md" mt="md">
            <Stack gap="md">
                <Box>
                    <Title order={4}>{title}</Title>
                    <Text size="xs" c="dimmed">
                        {description}
                    </Text>
                </Box>

                {children}

                <Divider />

                <Group justify="flex-end">
                    <Button size="sm" disabled>
                        Save changes
                    </Button>
                </Group>
            </Stack>
        </Paper>
    );
}

export default function SettingsIndex({ title, notifications }: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader title={title} description="Manage your account." />

            <PlaceholderNotice>Profile and password can't be changed here yet.</PlaceholderNotice>

            <Tabs defaultValue="profile" keepMounted={false}>
                <Tabs.List style={{ overflowX: "auto", flexWrap: "nowrap" }}>
                    <Tabs.Tab value="profile" leftSection={<IconUser size={16} />}>
                        Profile
                    </Tabs.Tab>
                    <Tabs.Tab value="notifications" leftSection={<IconBell size={16} />}>
                        Notifications
                    </Tabs.Tab>
                    <Tabs.Tab value="security" leftSection={<IconLock size={16} />}>
                        Security
                    </Tabs.Tab>
                </Tabs.List>

                <Tabs.Panel value="profile">
                    <Section title="Profile" description="How you appear to signatories.">
                        <TextInput label="Name" placeholder="Your name" disabled />
                        <TextInput label="Email" placeholder="you@example.com" disabled />
                    </Section>
                </Tabs.Panel>

                <Tabs.Panel value="notifications">
                    <Stack gap="sm" mt="md">
                        <Text size="sm" c="dimmed">
                            Choose what you're told about in this organization, and how. Changes
                            save at once. Your organization or the platform decides some of these
                            for everyone.
                        </Text>
                        {notifications.length > 0 ? (
                            <NotificationSettingsGrid items={notifications} level="member" />
                        ) : (
                            <Text size="sm">
                                Open Settings from an organization to choose its notifications.
                            </Text>
                        )}
                    </Stack>
                </Tabs.Panel>

                <Tabs.Panel value="security">
                    <Section title="Password" description="Change the password you sign in with.">
                        <PasswordInput label="Current password" disabled />
                        <PasswordInput label="New password" disabled />
                        <PasswordInput label="Confirm new password" disabled />
                    </Section>
                </Tabs.Panel>
            </Tabs>
        </Stack>
    );
}
