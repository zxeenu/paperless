import { Link, useForm } from "@inertiajs/react";
import { Alert, Box, Button, Container, Paper, Stack, Text, TextInput, Title } from "@mantine/core";
import { IconArrowLeft, IconMail } from "@tabler/icons-react";
import type { FormEvent } from "react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type FindOrganizationForm = components["schemas"]["FindOrganization"];

export default function FindOrganization() {
    const { t } = useTranslation("public");

    const { status } = useSharedPageProps();
    const form = useForm<FindOrganizationForm>({ email: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/find-organization"), { onSuccess: () => form.reset() });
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
                    {t("findOrganization.signIn")}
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
                        <Title order={2}>{t("findOrganization.findWhereToSign")}</Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {t("findOrganization.eachOrganizationHasIts")}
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
                                    label={t("findOrganization.emailAddress")}
                                    placeholder={t("findOrganization.youExampleCom")}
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
                                    {t("findOrganization.emailMeMySign")}
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    <Text c="dimmed" size="xs" ta="center">
                        {t("findOrganization.theEmailOnlyLists")}
                    </Text>
                </Stack>
            </Container>
        </>
    );
}
