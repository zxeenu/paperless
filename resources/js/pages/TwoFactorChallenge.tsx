import { Link, useForm } from "@inertiajs/react";
import {
    Anchor,
    Box,
    Button,
    Container,
    Image,
    Paper,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconArrowLeft, IconDeviceMobile, IconKey } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["TwoFactorChallengePageProps"];

/** The code step of signing in, after the password was right. */
export default function TwoFactorChallenge({ organization_name, logo_url }: PageProps) {
    const { t } = useTranslation("public");

    const [useRecovery, setUseRecovery] = useState(false);
    const form = useForm({ code: "", recovery_code: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((data) =>
            useRecovery ? { recovery_code: data.recovery_code } : { code: data.code },
        );
        form.post(url.POST("/two-factor-challenge"), {
            replace: true,
            onError: () => form.reset(),
        });
    }

    function switchMode() {
        setUseRecovery((current) => !current);
        form.reset();
        form.clearErrors();
    }

    return (
        <>
            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineStart: "var(--mantine-spacing-md)" }}
            >
                <Button
                    component={Link}
                    href={url.GET("/login")}
                    variant="subtle"
                    color="gray"
                    size="sm"
                    leftSection={<IconArrowLeft size={16} />}
                >
                    {t("twoFactorChallenge.signIn")}
                </Button>
            </Box>

            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineEnd: "var(--mantine-spacing-md)" }}
            >
                <ColorSchemeToggle />
            </Box>

            <Container size={420} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        {logo_url && (
                            <Image
                                src={logo_url}
                                alt={organization_name ?? t("twoFactorChallenge.logo")}
                                h={64}
                                w="auto"
                                fit="contain"
                            />
                        )}
                        <Title order={2}>{t("twoFactorChallenge.twoFactorSignIn")}</Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {useRecovery
                                ? t("twoFactorChallenge.enterOneOfThe")
                                : t("twoFactorChallenge.enterTheSixDigit")}
                        </Text>
                    </Stack>

                    <Paper withBorder shadow="sm" radius="md" p="xl">
                        <form onSubmit={submit}>
                            <Stack gap="md">
                                {useRecovery ? (
                                    <TextInput
                                        key="recovery"
                                        label={t("twoFactorChallenge.recoveryCode")}
                                        placeholder={t("twoFactorChallenge.abcde12345")}
                                        leftSection={<IconKey size={16} />}
                                        autoComplete="off"
                                        autoFocus
                                        required
                                        value={form.data.recovery_code}
                                        onChange={(event) =>
                                            form.setData("recovery_code", event.currentTarget.value)
                                        }
                                        error={form.errors.recovery_code}
                                    />
                                ) : (
                                    <TextInput
                                        key="code"
                                        label={t("twoFactorChallenge.code")}
                                        placeholder="123456"
                                        leftSection={<IconDeviceMobile size={16} />}
                                        inputMode="numeric"
                                        autoComplete="one-time-code"
                                        maxLength={8}
                                        autoFocus
                                        required
                                        value={form.data.code}
                                        onChange={(event) =>
                                            form.setData("code", event.currentTarget.value)
                                        }
                                        error={form.errors.code}
                                    />
                                )}
                                <Button type="submit" fullWidth loading={form.processing}>
                                    {t("twoFactorChallenge.signIn")}
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    <Text c="dimmed" size="sm" ta="center">
                        {useRecovery
                            ? t("twoFactorChallenge.haveYourPhone")
                            : t("twoFactorChallenge.lostYourPhone")}
                        <Anchor component="button" type="button" size="sm" onClick={switchMode}>
                            {useRecovery
                                ? t("twoFactorChallenge.useACodeFrom")
                                : t("twoFactorChallenge.useARecoveryCode")}
                        </Anchor>
                    </Text>
                    <Text c="dimmed" size="xs" ta="center">
                        {t("twoFactorChallenge.noPhoneAndNo")}
                    </Text>
                </Stack>
            </Container>
        </>
    );
}
