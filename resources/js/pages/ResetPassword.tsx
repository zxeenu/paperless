import { useForm } from "@inertiajs/react";
import {
    Box,
    Button,
    Container,
    Paper,
    PasswordInput,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconLock, IconMail } from "@tabler/icons-react";
import type { FormEvent } from "react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["ResetPasswordPageProps"];

export default function ResetPassword({ token, email }: PageProps) {
    const { t } = useTranslation("public");

    const form = useForm({ token, email, password: "", password_confirmation: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/reset-password"));
    }

    return (
        <>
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
                        <Title order={2}>{t("resetPassword.chooseANewPassword")}</Title>
                        <Text c="dimmed" size="sm">
                            {t("resetPassword.youLlSignIn")}
                        </Text>
                    </Stack>

                    <Paper withBorder shadow="sm" radius="md" p="xl">
                        <form onSubmit={submit}>
                            <Stack gap="md">
                                <TextInput
                                    type="email"
                                    label={t("resetPassword.emailAddress")}
                                    leftSection={<IconMail size={16} />}
                                    autoComplete="username"
                                    readOnly
                                    value={form.data.email}
                                    error={form.errors.email}
                                />
                                <PasswordInput
                                    label={t("resetPassword.newPassword")}
                                    leftSection={<IconLock size={16} />}
                                    autoComplete="new-password"
                                    required
                                    value={form.data.password}
                                    onChange={(event) =>
                                        form.setData("password", event.currentTarget.value)
                                    }
                                    error={form.errors.password}
                                />
                                <PasswordInput
                                    label={t("resetPassword.confirmNewPassword")}
                                    leftSection={<IconLock size={16} />}
                                    autoComplete="new-password"
                                    required
                                    value={form.data.password_confirmation}
                                    onChange={(event) =>
                                        form.setData(
                                            "password_confirmation",
                                            event.currentTarget.value,
                                        )
                                    }
                                />
                                <Button type="submit" fullWidth loading={form.processing}>
                                    {t("resetPassword.resetPassword")}
                                </Button>
                            </Stack>
                        </form>
                    </Paper>
                </Stack>
            </Container>
        </>
    );
}
