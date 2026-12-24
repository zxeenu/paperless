import { router } from "@inertiajs/react";
import { Anchor, Box, Button, Checkbox, Container, Paper, Stack, Text, Title } from "@mantine/core";
import { IconFileCertificate, IconLogout } from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { AgreementLinks } from "@/components/LegalAgreement";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["LegalAcceptancePageProps"];

/**
 * Asks someone signed in to agree to new versions of the terms before anything else, so it stands
 * alone, without the app's sidebar. They agree, or sign out.
 */
export default function LegalAccept({ documents }: PageProps) {
    const { t } = useTranslation("public");
    const [agreed, setAgreed] = useState(false);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string>();
    const updated = documents.some((document) => document.changes);

    function agree() {
        router.post(
            url.POST("/legal/acceptances"),
            { documents: documents.map((document) => document.sha256) },
            {
                onStart: () => setSaving(true),
                onFinish: () => setSaving(false),
                onError: (errors) => {
                    setError(errors.documents);
                    setAgreed(false);
                    router.reload({ only: ["documents"] });
                },
            },
        );
    }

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
                    {t("legal.signOut")}
                </Button>
            </Box>

            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineEnd: "var(--mantine-spacing-md)" }}
            >
                <ColorSchemeToggle />
            </Box>

            <Container size={560} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        <IconFileCertificate size={40} stroke={1.5} />
                        <Title order={2} ta="center">
                            {updated ? t("legal.weVeUpdatedOurTerms") : t("legal.beforeYouGoOn")}
                        </Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {t("legal.readAndAgree")}
                        </Text>
                    </Stack>

                    {documents.map((document) => (
                        <Paper key={document.sha256} withBorder radius="sm" p="md">
                            <Stack gap="xs">
                                <Text fw={600}>{document.title}</Text>
                                <Text size="xs" c="dimmed">
                                    {t("legal.versionFrom", { date: document.version })}
                                </Text>
                                {document.changes && (
                                    <Text size="sm" style={{ whiteSpace: "pre-line" }}>
                                        {document.changes}
                                    </Text>
                                )}
                                <Anchor href={document.href} target="_blank" size="sm">
                                    {t("legal.readIt")}
                                </Anchor>
                            </Stack>
                        </Paper>
                    ))}

                    <Checkbox
                        checked={agreed}
                        onChange={(event) => setAgreed(event.currentTarget.checked)}
                        error={error}
                        label={
                            <>
                                {t("legal.iAgreeTo")} <AgreementLinks agreements={documents} />
                            </>
                        }
                    />
                    <Button onClick={agree} disabled={!agreed} loading={saving}>
                        {t("legal.agreeAndContinue")}
                    </Button>
                </Stack>
            </Container>
        </>
    );
}
