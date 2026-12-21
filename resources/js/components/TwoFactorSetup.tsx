import { useForm } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Button,
    Code,
    CopyButton,
    Group,
    Paper,
    PasswordInput,
    QRCode,
    SimpleGrid,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconAlertTriangle } from "@tabler/icons-react";
import type { FormEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

/** The pieces of setting up two-factor sign-in, shared by the settings page and the page that
 * asks for it before anything else. */

type Setup = NonNullable<components["schemas"]["TwoFactorPageProps"]["setup"]>;

const KEEP = { preserveScroll: true };

export function Card({ title, children }: { title: string; children: ReactNode }) {
    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="md">
                <Title order={4}>{title}</Title>
                {children}
            </Stack>
        </Paper>
    );
}

/** Asks for the current password before an action that changes how they sign in. */
export function PasswordAction({
    method,
    action,
    label,
    color,
}: {
    method: "post" | "delete";
    action: string;
    label: string;
    color?: string;
}) {
    const { t } = useTranslation("settings");

    const form = useForm({ current_password: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.submit(method, action, { ...KEEP, onFinish: () => form.reset() });
    }

    return (
        <form onSubmit={submit}>
            <Group align="flex-end">
                <PasswordInput
                    label={t("twoFactorSetup.yourPassword")}
                    autoComplete="current-password"
                    required
                    value={form.data.current_password}
                    onChange={(event) =>
                        form.setData("current_password", event.currentTarget.value)
                    }
                    error={form.errors.current_password}
                    style={{ flex: 1 }}
                />
                <Button type="submit" color={color} loading={form.processing}>
                    {label}
                </Button>
            </Group>
        </form>
    );
}

export function SetupSteps({ setup }: { setup: Setup }) {
    const { t } = useTranslation("settings");

    const form = useForm({ code: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/settings/two-factor/confirmation"), {
            ...KEEP,
            onError: () => form.reset(),
        });
    }

    return (
        <Card title={t("twoFactorSetup.addPaperlessToYour")}>
            <Text size="sm">{t("twoFactorSetup.scanThisCodeWith")}</Text>
            {/* Black on white in dark mode too, as authenticator apps' cameras expect. */}
            <QRCode
                value={setup.link}
                size={200}
                color="black"
                bg="white"
                style={{ borderRadius: "var(--mantine-radius-sm)" }}
                role="img"
                aria-label={t("twoFactorSetup.qrCodeForYour")}
            />
            <Text size="sm">
                {t("twoFactorSetup.cantScanIt")}{" "}
                <CopyButton value={setup.secret}>
                    {({ copied, copy }) => (
                        <Anchor component="button" type="button" onClick={copy}>
                            <Code>{setup.secret}</Code>{" "}
                            {copied ? t("twoFactorSetup.copied") : t("twoFactorSetup.copy")}
                        </Anchor>
                    )}
                </CopyButton>
            </Text>
            <form onSubmit={submit}>
                <Group align="flex-end">
                    <TextInput
                        label={t("twoFactorSetup.theCodeYourApp")}
                        placeholder="123456"
                        inputMode="numeric"
                        autoComplete="one-time-code"
                        maxLength={8}
                        required
                        value={form.data.code}
                        onChange={(event) => form.setData("code", event.currentTarget.value)}
                        error={form.errors.code}
                        style={{ flex: 1 }}
                    />
                    <Button type="submit" loading={form.processing}>
                        {t("twoFactorSetup.turnOn")}
                    </Button>
                </Group>
            </form>
        </Card>
    );
}

export function RecoveryCodes({ codes }: { codes: string[] }) {
    const { t } = useTranslation("settings");

    return (
        <Alert
            color="yellow"
            icon={<IconAlertTriangle size={16} />}
            title={t("twoFactorSetup.saveYourRecoveryCodes")}
        >
            <Stack gap="sm">
                <Text size="sm">{t("twoFactorSetup.ifYouLoseYour")}</Text>
                <SimpleGrid cols={{ base: 1, xs: 2 }} spacing="xs">
                    {codes.map((code) => (
                        <Code key={code}>{code}</Code>
                    ))}
                </SimpleGrid>
                <Group>
                    <CopyButton value={codes.join("\n")}>
                        {({ copied, copy }) => (
                            <Button size="xs" variant="light" onClick={copy}>
                                {copied ? t("twoFactorSetup.copied") : t("twoFactorSetup.copyAll")}
                            </Button>
                        )}
                    </CopyButton>
                </Group>
            </Stack>
        </Alert>
    );
}
