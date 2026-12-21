import { router } from "@inertiajs/react";
import { Box, Button, Container, Stack, Text, Title } from "@mantine/core";
import { IconLogout, IconShieldLock } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { Card, PasswordAction, SetupSteps } from "@/components/TwoFactorSetup";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["TwoFactorPageProps"];

/**
 * Setting up two-factor sign-in for someone who must have it before anything else, so it stands
 * alone, without the app's sidebar: nothing there opens until it's done. Once it's on, they're on
 * the settings page with their recovery codes.
 */
export default function TwoFactorRequired({ setup }: PageProps) {
    const { t } = useTranslation("public");

    return (
        <>
            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineStart: "var(--mantine-spacing-md)" }}
            >
                <Button
                    variant="subtle"
                    color="gray"
                    size="sm"
                    leftSection={<IconLogout size={16} />}
                    onClick={() => router.post(url.POST("/logout"))}
                >
                    {t("twoFactorRequired.signOut")}
                </Button>
            </Box>

            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineEnd: "var(--mantine-spacing-md)" }}
            >
                <ColorSchemeToggle />
            </Box>

            <Container size={520} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        <IconShieldLock size={40} stroke={1.5} />
                        <Title order={2} ta="center">
                            {t("twoFactorRequired.setUpTwoFactor")}
                        </Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {t("twoFactorRequired.youNeedTwoFactor")}
                        </Text>
                    </Stack>

                    {setup ? (
                        <>
                            <SetupSteps setup={setup} />
                            <Card title={t("twoFactorRequired.startAgain")}>
                                <PasswordAction
                                    method="delete"
                                    action={url.DELETE("/settings/two-factor")}
                                    label={t("twoFactorRequired.cancelSetup")}
                                    color="gray"
                                />
                            </Card>
                        </>
                    ) : (
                        <Card title={t("twoFactorRequired.confirmItSYou")}>
                            <Text size="sm">{t("twoFactorRequired.enterYourPasswordTo")}</Text>
                            <PasswordAction
                                method="post"
                                action={url.POST("/settings/two-factor")}
                                label={t("twoFactorRequired.begin")}
                            />
                        </Card>
                    )}
                </Stack>
            </Container>
        </>
    );
}
