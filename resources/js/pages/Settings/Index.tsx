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
import { Trans, useTranslation } from "react-i18next";
import AliasesForm from "@/components/AliasesForm";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["SettingsPageProps"];
type Telegram = components["schemas"]["TelegramSettings"];

const SAVE = { preserveScroll: true, preserveState: true };

function UsernameForm({ telegram, onDone }: { telegram: Telegram; onDone?: () => void }) {
    const { t } = useTranslation("settings");

    const form = useForm({ username: telegram.username ? `@${telegram.username}` : "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/settings/telegram"), { ...SAVE, onSuccess: () => onDone?.() });
    }

    return (
        <form onSubmit={submit}>
            <Group align="flex-end">
                <TextInput
                    label={t("index.yourTelegramUsername")}
                    description={t("index.inTelegramUnderSettings")}
                    placeholder={t("index.usernameExample")}
                    value={form.data.username}
                    onChange={(event) => form.setData("username", event.currentTarget.value)}
                    error={form.errors.username}
                    style={{ flex: 1 }}
                />
                <Button type="submit" loading={form.processing}>
                    {t("index.continue")}
                </Button>
            </Group>
        </form>
    );
}

function CodeForm() {
    const { t } = useTranslation("settings");

    const form = useForm({ code: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/settings/telegram/verification"), {
            ...SAVE,
            onSuccess: () => form.reset(),
        });
    }

    return (
        <form onSubmit={submit}>
            <Group align="flex-end">
                <TextInput
                    label={t("index.codeFromTheBot")}
                    placeholder="123456"
                    inputMode="numeric"
                    autoComplete="one-time-code"
                    value={form.data.code}
                    onChange={(event) => form.setData("code", event.currentTarget.value)}
                    error={form.errors.code}
                    w={200}
                />
                <Button type="submit" loading={form.processing}>
                    {t("index.connect")}
                </Button>
            </Group>
        </form>
    );
}

/** Connecting Telegram: their username, Start on the bot, then the code the bot sends. */
function TelegramConnection({ telegram }: { telegram: Telegram }) {
    const { t } = useTranslation("settings");

    const [changing, setChanging] = useState(false);
    const bot = `@${telegram.bot_username}`;

    function disconnect() {
        modals.openConfirmModal({
            title: t("index.disconnectTelegram"),
            children: t("index.notificationsStopGoingTo"),
            labels: { confirm: t("index.disconnect"), cancel: t("index.cancel") },
            confirmProps: { color: "red" },
            onConfirm: () => router.delete(url.DELETE("/settings/telegram"), SAVE),
        });
    }

    return (
        <Stack gap="md" mt="md">
            <Text size="sm" c="dimmed">
                {t("index.getYourNotificationsAs", { bot })}
            </Text>
            {telegram.organization_allows === false && (
                <Alert color="gray">{t("index.thisOrganizationDoesnT")}</Alert>
            )}

            <Paper withBorder radius="sm" p="md">
                {telegram.status === "connected" ? (
                    <Group justify="space-between">
                        <Text size="sm">
                            <Trans
                                t={t}
                                i18nKey="index.connectedAs"
                                values={{ username: telegram.username }}
                                components={{ b: <b /> }}
                            />
                        </Text>
                        <Button variant="default" color="red" onClick={disconnect}>
                            {t("index.disconnect")}
                        </Button>
                    </Group>
                ) : !telegram.status || changing ? (
                    <UsernameForm telegram={telegram} onDone={() => setChanging(false)} />
                ) : (
                    <Stack gap="md">
                        <Text size="sm">
                            <Trans
                                t={t}
                                i18nKey="index.connecting"
                                values={{ username: telegram.username }}
                                components={{ b: <b /> }}
                            />{" "}
                            <Anchor component="button" size="sm" onClick={() => setChanging(true)}>
                                {t("index.useADifferentUsername")}
                            </Anchor>
                        </Text>
                        <Box>
                            <Text size="sm" fw={500}>
                                {t("index.n1OpenAndPress", { bot })}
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
                                    {t("index.open", { bot })}
                                </Button>
                            </Group>
                        </Box>
                        <Box>
                            <Text size="sm" fw={500}>
                                {t("index.n2GetACode")}
                            </Text>
                            <Group mt="xs">
                                <Button
                                    variant={telegram.status === "code_sent" ? "default" : "filled"}
                                    onClick={() =>
                                        router.post(url.POST("/settings/telegram/code"), {}, SAVE)
                                    }
                                >
                                    {telegram.status === "code_sent"
                                        ? t("index.sendANewCode")
                                        : t("index.iVePressedStart")}
                                </Button>
                            </Group>
                        </Box>
                        {telegram.status === "code_sent" && (
                            <Box>
                                <Text size="sm" fw={500} mb="xs">
                                    {t("index.n3EnterTheCode")}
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
    const { t } = useTranslation("settings");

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
                        {t("index.saveChanges")}
                    </Button>
                </Group>
            </Stack>
        </Paper>
    );
}

function ProfileForm({ profile }: { profile: PageProps["profile"] }) {
    const { t } = useTranslation("settings");

    const form = useForm({ name: profile.name, timezone: profile.timezone ?? null });
    // Empty follows the organization's timezone.
    const following = profile.organization_timezone
        ? t("index.theOrganizationS", { organizationTimezone: profile.organization_timezone })
        : "UTC";

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch(url.PATCH("/settings/profile"), SAVE);
    }

    return (
        <form onSubmit={submit}>
            <Section title={t("index.profile")} description={t("index.howYouAppearTo")}>
                <TextInput
                    label={t("index.name")}
                    required
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <TextInput
                    type="email"
                    label={t("index.email")}
                    description={t("index.youSignInWith")}
                    value={profile.email}
                    readOnly
                    disabled
                />
                <Select
                    label={t("index.timezone")}
                    description={t("index.theTimesYouSee")}
                    data={[{ value: "", label: following }, ...profile.timezones]}
                    value={form.data.timezone ?? ""}
                    onChange={(value) => form.setData("timezone", value ? value : null)}
                    searchable
                    allowDeselect={false}
                    nothingFoundMessage={t("index.noTimezoneByThat")}
                    error={form.errors.timezone}
                />
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing} disabled={!form.isDirty}>
                        {t("index.save")}
                    </Button>
                </Group>
            </Section>
        </form>
    );
}

function PasswordForm() {
    const { t } = useTranslation("settings");

    const form = useForm({ current_password: "", password: "", password_confirmation: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(url.PUT("/settings/password"), { ...SAVE, onFinish: () => form.reset() });
    }

    return (
        <form onSubmit={submit}>
            <Section title={t("index.password")} description={t("index.changeThePasswordYou")}>
                <PasswordInput
                    label={t("index.currentPassword")}
                    required
                    autoComplete="current-password"
                    value={form.data.current_password}
                    onChange={(event) =>
                        form.setData("current_password", event.currentTarget.value)
                    }
                    error={form.errors.current_password}
                />
                <PasswordInput
                    label={t("index.newPassword")}
                    required
                    autoComplete="new-password"
                    value={form.data.password}
                    onChange={(event) => form.setData("password", event.currentTarget.value)}
                    error={form.errors.password}
                />
                <PasswordInput
                    label={t("index.confirmNewPassword")}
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
                        {t("index.changePassword")}
                    </Button>
                </Group>
            </Section>
        </form>
    );
}

function TwoFactorCard({ enabled, warning }: { enabled: boolean; warning?: string | null }) {
    const { t } = useTranslation("settings");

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
                        <Title order={4}>{t("index.twoFactorSignIn")}</Title>
                        <Badge color={enabled ? "green" : "gray"} variant="light">
                            {enabled ? t("index.on") : t("index.off")}
                        </Badge>
                    </Group>
                    <Text size="xs" c="dimmed">
                        {t("index.signingInAsksFor")}
                    </Text>
                </Box>
                <Button
                    component={Link}
                    href={url.GET("/settings/two-factor")}
                    variant="light"
                    leftSection={<IconShieldCheck size={16} />}
                >
                    {enabled ? t("index.manage") : t("index.setUp")}
                </Button>
            </Group>
        </Paper>
    );
}

export default function SettingsIndex({
    profile,
    notifications,
    telegram,
    two_factor_enabled,
    few_recovery_codes,
    aliases,
}: PageProps) {
    const { t } = useTranslation("settings");

    return (
        <Stack gap="lg">
            <PageHeader title={t("index.title")} description={t("index.manageYourAccount")} />

            <Tabs defaultValue="profile" keepMounted={false}>
                <Tabs.List style={{ overflowX: "auto", flexWrap: "nowrap" }}>
                    <Tabs.Tab value="profile" leftSection={<IconUser size={16} />}>
                        {t("index.profile")}
                    </Tabs.Tab>
                    <Tabs.Tab value="notifications" leftSection={<IconBell size={16} />}>
                        {t("index.notifications")}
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
                                <Badge
                                    size="xs"
                                    circle
                                    color="orange"
                                    aria-label={t("index.needsAttention")}
                                >
                                    !
                                </Badge>
                            ) : undefined
                        }
                    >
                        {t("index.security")}
                    </Tabs.Tab>
                </Tabs.List>

                <Tabs.Panel value="profile">
                    <ProfileForm profile={profile} />
                    {aliases.length > 0 && (
                        <Section
                            title={t("index.namesInOtherLanguages")}
                            description={t("index.howYourNameIs")}
                        >
                            <AliasesForm fields={aliases} path={url.PUT("/settings/aliases")} />
                        </Section>
                    )}
                </Tabs.Panel>

                <Tabs.Panel value="notifications">
                    <Stack gap="sm" mt="md">
                        <Text size="sm" c="dimmed">
                            {t("index.chooseWhatYouRe")}
                        </Text>
                        {notifications.length > 0 ? (
                            <NotificationSettingsGrid items={notifications} level="member" />
                        ) : (
                            <Text size="sm">{t("index.openSettingsFromAn")}</Text>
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
