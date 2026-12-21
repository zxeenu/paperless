import { Link, useForm } from "@inertiajs/react";
import {
    Alert,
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
import { IconArrowLeft, IconMail } from "@tabler/icons-react";
import type { FormEvent } from "react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type ForgotPasswordForm = components["schemas"]["ForgotPassword"];
type PageProps = components["schemas"]["ForgotPasswordPageProps"];

export default function ForgotPassword({ organization_name, logo_url }: PageProps) {
    const { t } = useTranslation("public");

    const { status } = useSharedPageProps();
    const form = useForm<ForgotPasswordForm>({ email: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/forgot-password"), { onSuccess: () => form.reset() });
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
                    {t("forgotPassword.signIn")}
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
                                alt={organization_name ?? t("forgotPassword.logo")}
                                h={64}
                                w="auto"
                                fit="contain"
                            />
                        )}
                        <Title order={2}>{t("forgotPassword.forgotYourPassword")}</Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {organization_name
                                ? t("forgotPassword.enterTheEmailYou", {
                                      organizationName: organization_name,
                                  })
                                : t("forgotPassword.enterYourEmailAnd")}
                        </Text>
                    </Stack>

                    {status && (
                        <Alert color="green" variant="light">
                            {status}
                        </Alert>
                    )}

                    <Paper withBorder shadow="sm" radius="md" p="xl">
                        <form onSubmit={submit}>
                            <Stack gap="md">
                                <TextInput
                                    label={t("forgotPassword.emailAddress")}
                                    placeholder={t("forgotPassword.youExampleCom")}
                                    leftSection={<IconMail size={16} />}
                                    type="email"
                                    autoComplete="email"
                                    required
                                    value={form.data.email}
                                    onChange={(event) =>
                                        form.setData("email", event.currentTarget.value)
                                    }
                                    error={form.errors.email}
                                />
                                <Button type="submit" fullWidth loading={form.processing}>
                                    {t("forgotPassword.emailMeAReset")}
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    <Text c="dimmed" size="xs" ta="center">
                        {t("forgotPassword.theLinkWorksFor")}
                    </Text>
                </Stack>
            </Container>
        </>
    );
}
