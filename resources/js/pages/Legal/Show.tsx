import { router } from "@inertiajs/react";
import { Alert, Box, Button, Container, Paper, Stack, Text, Title } from "@mantine/core";
import { IconArrowLeft } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import Markdown from "@/components/Markdown";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["LegalDocumentPageProps"];

/** Back to the page that linked here when it was one of ours, otherwise to the home page. */
function goBack() {
    const fromHere =
        document.referrer !== "" && new URL(document.referrer).origin === window.location.origin;

    if (fromHere && window.history.length > 1) window.history.back();
    else router.visit("/");
}

/** A legal document's version in force, for anyone to read, signed in or not. */
export default function LegalShow({ title, document }: PageProps) {
    const { t } = useTranslation("public");

    return (
        <>
            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineEnd: "var(--mantine-spacing-md)" }}
            >
                <ColorSchemeToggle />
            </Box>

            <Container size={760} my="xl">
                <Stack gap="lg">
                    <Box>
                        <Button
                            variant="subtle"
                            color="gray"
                            px={0}
                            leftSection={<IconArrowLeft size={16} />}
                            onClick={goBack}
                        >
                            {t("legal.back")}
                        </Button>
                    </Box>
                    <Stack gap={4}>
                        <Title order={1}>{title}</Title>
                        {document && (
                            <Text c="dimmed" size="sm">
                                {t("legal.versionInForceSince", { date: document.version })}
                            </Text>
                        )}
                    </Stack>

                    {document ? (
                        <>
                            {document.translated && (
                                <Alert variant="light" color="gray">
                                    {t("legal.englishGoverns")}
                                </Alert>
                            )}
                            <Paper withBorder radius="sm" p="xl">
                                <Markdown dir={document.translated ? "rtl" : "ltr"}>
                                    {document.body}
                                </Markdown>
                            </Paper>
                        </>
                    ) : (
                        <Text c="dimmed">{t("legal.notPublishedYet")}</Text>
                    )}
                </Stack>
            </Container>
        </>
    );
}
