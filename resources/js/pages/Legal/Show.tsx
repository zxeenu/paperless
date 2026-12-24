import { Alert, Box, Container, Paper, Stack, Text, Title } from "@mantine/core";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import Markdown from "@/components/Markdown";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["LegalDocumentPageProps"];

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
