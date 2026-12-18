import { Link, router, useForm } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Box,
    Button,
    Divider,
    Group,
    Paper,
    PasswordInput,
    Select,
    Stack,
    Tabs,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { modals } from "@mantine/modals";
import {
    IconAlertTriangle,
    IconBell,
    IconBrandTelegram,
    IconExternalLink,
    IconLock,
    IconShieldCheck,
    IconUser,
} from "@tabler/icons-react";
import { type FormEvent, type ReactNode, useState } from "react";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["SettingsPageProps"];
type Telegram = components["schemas"]["TelegramSettings"];

const SAVE = { preserveScroll: true, preserveState: true };

function UsernameForm({ telegram, onDone }: { telegram: Telegram; onDone?: () => void }) {
    const form = useForm({ username: telegram.username ? `@${telegram.username}` : "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post("/settings/telegram", { ...SAVE, onSuccess: () => onDone?.() });
    }

    return (
        <form onSubmit={submit}>
            <Group align="flex-end">
                <TextInput
                    label="Your Telegram username"
                    description="In Telegram, under Settings. It starts with @."
                    placeholder="@ada_lovelace"
                    value={form.data.username}
                    onChange={(event) => form.setData("username", event.currentTarget.value)}
                    error={form.errors.username}
                    style={{ flex: 1 }}
                />
                <Button type="submit" loading={form.processing}>
                    Continue
                </Button>
            </Group>
        </form>
    );
}

function CodeForm() {
    const form = useForm({ code: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post("/settings/telegram/verification", { ...SAVE, onSuccess: () => form.reset() });
    }

    return (
        <form onSubmit={submit}>
            <Group align="flex-end">
                <TextInput
                    label="Code from the bot"
                    placeholder="123456"
                    inputMode="numeric"
                    autoComplete="one-time-code"
                    value={form.data.code}
                    onChange={(event) => form.setData("code", event.currentTarget.value)}
                    error={form.errors.code}
                    w={200}
                />
                <Button type="submit" loading={form.processing}>
                    Connect
                </Button>
            </Group>
        </form>
    );
}

/** Connecting Telegram: their username, Start on the bot, then the code the bot sends. */
function TelegramConnection({ telegram }: { telegram: Telegram }) {
    const [changing, setChanging] = useState(false);
    const bot = `@${telegram.bot_username}`;

    function disconnect() {
        modals.openConfirmModal({
            title: "Disconnect Telegram?",
            children: "Notifications stop going to Telegram. You can connect again at any time.",
            labels: { confirm: "Disconnect", cancel: "Cancel" },
            confirmProps: { color: "red" },
            onConfirm: () => router.delete("/settings/telegram", SAVE),
        });
    }

    return (
        <Stack gap="md" mt="md">
            <Text size="sm" c="dimmed">
                Get your notifications as messages from {bot}. Choose which ones under
                Notifications, where Telegram shows once your organization sends notifications
                there.
            </Text>
            {telegram.organization_allows === false && (
                <Alert color="gray">
                    This organization doesn't send notifications to Telegram. You can still connect:
                    organizations that do will use it.
                </Alert>
            )}

            <Paper withBorder radius="sm" p="md">
                {telegram.status === "connected" ? (
                    <Group justify="space-between">
                        <Text size="sm">
                            Connected as <b>@{telegram.username}</b>.
                        </Text>
                        <Button variant="default" color="red" onClick={disconnect}>
                            Disconnect
                        </Button>
                    </Group>
                ) : !telegram.status || changing ? (
                    <UsernameForm telegram={telegram} onDone={() => setChanging(false)} />
                ) : (
                    <Stack gap="md">
                        <Text size="sm">
                            Connecting <b>@{telegram.username}</b>.{" "}
                            <Anchor component="button" size="sm" onClick={() => setChanging(true)}>
                                Use a different username
                            </Anchor>
                        </Text>
                        <Box>
                            <Text size="sm" fw={500}>
                                1. Open {bot} and press Start
                            </Text>
                            <Group mt="xs">
                                <Button
                                    component="a"
                                    href={telegram.start_url ?? undefined}
                                    target="_blank"
                                    rel="noreferrer"
                                    leftSection={<IconBrandTelegram size={16} />}
                                    rightSection={<IconExternalLink size={14} />}
                                    variant="light"
                                >
                                    Open {bot}
                                </Button>
                            </Group>
                        </Box>
                        <Box>
                            <Text size="sm" fw={500}>
                                2. Get a code from the bot
                            </Text>
                            <Group mt="xs">
                                <Button
                                    variant={telegram.status === "code_sent" ? "default" : "filled"}
                                    onClick={() => router.post("/settings/telegram/code", {}, SAVE)}
                                >
                                    {telegram.status === "code_sent"
                                        ? "Send a new code"
                                        : "I've pressed Start"}
                                </Button>
                            </Group>
                        </Box>
                        {telegram.status === "code_sent" && (
                            <Box>
                                <Text size="sm" fw={500} mb="xs">
                                    3. Enter the code
                                </Text>
                                <CodeForm />
                            </Box>
                        )}
                    </Stack>
                )}
            </Paper>
        </Stack>
    );
}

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

function ProfileForm({ profile }: { profile: PageProps["profile"] }) {
    const form = useForm({ name: profile.name, timezone: profile.timezone ?? null });
    // Empty follows the organization's timezone.
    const following = profile.organization_timezone
        ? `The organization's (${profile.organization_timezone})`
        : "UTC";

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch("/settings/profile", SAVE);
    }

    return (
        <form onSubmit={submit}>
            <Section title="Profile" description="How you appear to signatories.">
                <TextInput
                    label="Name"
                    required
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <TextInput
                    label="Email"
                    description="You sign in with it, so it can't be changed. To use another address, ask your organization's administrator to remove this account and invite the new one."
                    value={profile.email}
                    readOnly
                    disabled
                />
                <Select
                    label="Timezone"
                    description="The times you see in Paperless are in this timezone. Signed PDFs use the organization's."
                    data={[{ value: "", label: following }, ...profile.timezones]}
                    value={form.data.timezone ?? ""}
                    onChange={(value) => form.setData("timezone", value ? value : null)}
                    searchable
                    allowDeselect={false}
                    nothingFoundMessage="No timezone by that name"
                    error={form.errors.timezone}
                />
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing} disabled={!form.isDirty}>
                        Save
                    </Button>
                </Group>
            </Section>
        </form>
    );
}

function PasswordForm() {
    const form = useForm({ current_password: "", password: "", password_confirmation: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put("/settings/password", { ...SAVE, onFinish: () => form.reset() });
    }

    return (
        <form onSubmit={submit}>
            <Section
                title="Password"
                description="Change the password you sign in with. You stay signed in here; everywhere else you're signed out."
            >
                <PasswordInput
                    label="Current password"
                    required
                    autoComplete="current-password"
                    value={form.data.current_password}
                    onChange={(event) =>
                        form.setData("current_password", event.currentTarget.value)
                    }
                    error={form.errors.current_password}
                />
                <PasswordInput
                    label="New password"
                    required
                    autoComplete="new-password"
                    value={form.data.password}
                    onChange={(event) => form.setData("password", event.currentTarget.value)}
                    error={form.errors.password}
                />
                <PasswordInput
                    label="Confirm new password"
                    required
                    autoComplete="new-password"
                    value={form.data.password_confirmation}
                    onChange={(event) =>
                        form.setData("password_confirmation", event.currentTarget.value)
                    }
                    error={form.errors.password_confirmation}
                />
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing}>
                        Change password
                    </Button>
                </Group>
            </Section>
        </form>
    );
}

function TwoFactorCard({ enabled, warning }: { enabled: boolean; warning?: string | null }) {
    return (
        <Paper withBorder radius="sm" p="md" mt="md">
            {warning && (
                <Alert color="orange" icon={<IconAlertTriangle size={16} />} mb="sm">
                    {warning}
                </Alert>
            )}
            <Group justify="space-between" wrap="nowrap">
                <Box>
                    <Group gap="xs">
                        <Title order={4}>Two-factor sign-in</Title>
                        <Badge color={enabled ? "green" : "gray"} variant="light">
                            {enabled ? "On" : "Off"}
                        </Badge>
                    </Group>
                    <Text size="xs" c="dimmed">
                        Signing in asks for a code from an app on your phone as well as your
                        password.
                    </Text>
                </Box>
                <Button
                    component={Link}
                    href="/settings/two-factor"
                    variant="light"
                    leftSection={<IconShieldCheck size={16} />}
                >
                    {enabled ? "Manage" : "Set up"}
                </Button>
            </Group>
        </Paper>
    );
}

export default function SettingsIndex({
    title,
    profile,
    notifications,
    telegram,
    two_factor_enabled,
    few_recovery_codes,
}: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader title={title} description="Manage your account." />

            <Tabs defaultValue="profile" keepMounted={false}>
                <Tabs.List style={{ overflowX: "auto", flexWrap: "nowrap" }}>
                    <Tabs.Tab value="profile" leftSection={<IconUser size={16} />}>
                        Profile
                    </Tabs.Tab>
                    <Tabs.Tab value="notifications" leftSection={<IconBell size={16} />}>
                        Notifications
                    </Tabs.Tab>
                    {telegram && (
                        <Tabs.Tab value="telegram" leftSection={<IconBrandTelegram size={16} />}>
                            Telegram
                        </Tabs.Tab>
                    )}
                    <Tabs.Tab
                        value="security"
                        leftSection={<IconLock size={16} />}
                        rightSection={
                            few_recovery_codes ? (
                                <Badge size="xs" circle color="orange" aria-label="Needs attention">
                                    !
                                </Badge>
                            ) : undefined
                        }
                    >
                        Security
                    </Tabs.Tab>
                </Tabs.List>

                <Tabs.Panel value="profile">
                    <ProfileForm profile={profile} />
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

                {telegram && (
                    <Tabs.Panel value="telegram">
                        <TelegramConnection telegram={telegram} />
                    </Tabs.Panel>
                )}

                <Tabs.Panel value="security">
                    <TwoFactorCard enabled={two_factor_enabled} warning={few_recovery_codes} />
                    <PasswordForm />
                </Tabs.Panel>
            </Tabs>
        </Stack>
    );
}
