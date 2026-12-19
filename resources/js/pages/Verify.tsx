import { Head, Link } from "@inertiajs/react";
import {
    Box,
    Button,
    Container,
    Group,
    Text,
    UnstyledButton,
    useComputedColorScheme,
} from "@mantine/core";
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { brandPalette, ghostButton, ink, muted, paper, Wordmark } from "@/components/Brand";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import LanguagePreviewToggle from "@/components/LanguagePreviewToggle";
import VerifyPanel from "@/components/VerifyPanel";
import { url } from "@/lib/url";

/**
 * The PDF checker as a page of its own, on an organization's domain; the platform's shows it over
 * its landing page instead.
 */
export default function Verify() {
    const { t } = useTranslation("public");
    const computedColorScheme = useComputedColorScheme("light", { getInitialValueInEffect: false });

    return (
        <>
            <Head title={t("verifyPdf.title")} />

            <Box
                data-mantine-color-scheme={computedColorScheme}
                mih="100vh"
                style={
                    {
                        background: paper,
                        color: ink,
                        display: "flex",
                        flexDirection: "column",
                        ...brandPalette(computedColorScheme === "dark"),
                    } as CSSProperties
                }
            >
                <Container size="xl" w="100%">
                    <Group h={82} justify="space-between">
                        <UnstyledButton
                            component={Link}
                            href={url.GET("/")}
                            aria-label={t("verifyPdf.home")}
                        >
                            <Wordmark />
                        </UnstyledButton>
                        <Group gap="sm">
                            <Button
                                component={Link}
                                href={url.GET("/login")}
                                variant="subtle"
                                radius="xl"
                                visibleFrom="xs"
                                style={ghostButton}
                            >
                                {t("verifyPdf.signIn")}
                            </Button>
                            <LanguagePreviewToggle />
                            <ColorSchemeToggle />
                        </Group>
                    </Group>
                </Container>

                <Container size={720} w="100%" py={{ base: 40, md: 72 }} style={{ flex: 1 }}>
                    <VerifyPanel />
                </Container>

                <Box py="xl" style={{ borderTop: "1px solid var(--landing-border)" }}>
                    <Container size="xl">
                        <Group justify="space-between" gap="md">
                            <Wordmark />
                            <Text size="xs" c={muted}>
                                © {new Date().getFullYear()} Paperless
                            </Text>
                        </Group>
                    </Container>
                </Box>
            </Box>
        </>
    );
}
