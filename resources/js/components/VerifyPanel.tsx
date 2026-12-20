import { Link } from "@inertiajs/react";
import { Anchor, Box, Group, SimpleGrid, Stack, Text, ThemeIcon, Title } from "@mantine/core";
import {
    IconCircleCheck,
    IconCircleX,
    IconDeviceLaptop,
    IconFileCertificate,
    IconFingerprint,
} from "@tabler/icons-react";
import type { ReactNode } from "react";
import { Trans, useTranslation } from "react-i18next";
import { fixedInk, green, ink, muted } from "@/components/Brand";
import PdfVerifier, { SealDetails } from "@/components/PdfVerifier";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { language } from "@/i18n";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type Answer = components["schemas"]["PublicVerificationResponse"];

/** As on the landing page: Thaana's marks need taller lines and normal letter spacing. */
const thaana = language === "dv";

async function check(sha256: string): Promise<Answer> {
    const { data, error } = await api.GET("/verify/{sha256}", { params: { path: { sha256 } } });
    if (error || !data) throw new Error(error?.message);
    return data;
}

/** One answer, set apart: green for a signed copy Paperless issued, quiet otherwise. */
function Verdict({ found, children }: { found: boolean; children: ReactNode }) {
    return (
        <Group
            gap="sm"
            wrap="nowrap"
            align="flex-start"
            p="md"
            style={{
                borderRadius: 16,
                background: found ? green : "var(--landing-soft)",
                color: found ? fixedInk : ink,
                border: found ? "none" : "1px solid var(--landing-border)",
            }}
        >
            {found ? (
                <IconCircleCheck size={22} style={{ flexShrink: 0 }} />
            ) : (
                <IconCircleX size={22} style={{ flexShrink: 0, color: "var(--landing-muted)" }} />
            )}
            <Text size="sm" fw={found ? 650 : 500} lh={1.6}>
                {children}
            </Text>
        </Group>
    );
}

function usePoints() {
    const { t } = useTranslation("public");
    return [
        {
            icon: IconDeviceLaptop,
            title: t("verifyPdf.staysHere"),
            text: t("verifyPdf.staysHereText"),
        },
        {
            icon: IconFingerprint,
            title: t("verifyPdf.exactMatch"),
            text: t("verifyPdf.exactMatchText"),
        },
        {
            icon: IconFileCertificate,
            title: t("verifyPdf.onlyTheDate"),
            text: t("verifyPdf.onlyTheDateText"),
        },
    ];
}

/** The heading and what the check is for, centred or set to the start. */
export function VerifyHeading({ centered = true }: { centered?: boolean }) {
    const { t } = useTranslation("public");

    return (
        <Stack
            gap="md"
            align={centered ? "center" : "flex-start"}
            ta={centered ? "center" : undefined}
        >
            <Title
                order={1}
                c={ink}
                fz="clamp(2.4rem, 5vw, 3.6rem)"
                lh={thaana ? 1.5 : 1.05}
                fw={650}
                style={{ letterSpacing: thaana ? "normal" : "-.06em" }}
            >
                <Trans
                    t={t}
                    i18nKey="verifyPdf.heading"
                    components={{
                        accent: (
                            <Text
                                span
                                inherit
                                c="#668b5b"
                                style={{
                                    fontFamily: "var(--font-serif)",
                                    fontWeight: 400,
                                    fontStyle: "italic",
                                }}
                            />
                        ),
                    }}
                />
            </Title>
            <Text c={muted} fz={{ base: "md", md: "lg" }} lh={1.7} maw={540}>
                {t("verifyPdf.description")}
            </Text>
        </Stack>
    );
}

/** The checker in its card, with its answer. */
export function VerifyChecker() {
    const { t } = useTranslation("public");

    return (
        <Box
            p={{ base: "lg", md: "xl" }}
            style={{
                borderRadius: 24,
                background: "var(--landing-card)",
                border: "1px solid var(--landing-border)",
                boxShadow: "0 24px 60px -32px rgba(24, 35, 31, .35)",
            }}
        >
            <PdfVerifier check={check} brand>
                {(answer, seal) =>
                    answer.signed_copy ? (
                        <>
                            <Verdict found>
                                {t("verifyPdf.isASignedCopy", {
                                    approvedAt: formatDate(answer.signed_copy.approved_at),
                                })}
                            </Verdict>
                            {answer.signed_copy.seal && (
                                <SealDetails seal={answer.signed_copy.seal} />
                            )}
                        </>
                    ) : (
                        <Verdict found={false}>
                            {seal === "changed"
                                ? t("pdfVerifier.sealChanged")
                                : seal === "intact"
                                  ? t("pdfVerifier.sealUnknown")
                                  : t("verifyPdf.notASignedCopy")}
                        </Verdict>
                    )
                }
            </PdfVerifier>
        </Box>
    );
}

/** On an organization's domain, where to see a file's workflow once signed in. */
export function VerifySignedInLink() {
    const { t } = useTranslation("public");
    const { tenant_id: tenantId } = useSharedPageProps();
    if (!tenantId) return null;

    return (
        <Text size="sm" c={muted} ta="center">
            {t("verifyPdf.signedIn")}{" "}
            <Anchor component={Link} href={url.GET("/verifications")} c={ink} fw={650}>
                {t("verifyPdf.checkItThere")}
            </Anchor>
        </Text>
    );
}

/** What the check does and doesn't tell, side by side or one under another. */
export function VerifyPoints({ stacked = false }: { stacked?: boolean }) {
    const points = usePoints();

    return (
        <SimpleGrid cols={stacked ? 1 : { base: 1, sm: 3 }} spacing="lg">
            {points.map(({ icon: Icon, title, text }) => (
                <Group key={title} gap="md" align="flex-start" wrap="nowrap">
                    <ThemeIcon
                        size={38}
                        radius="md"
                        variant="filled"
                        style={{ background: "var(--landing-soft)", color: ink, flexShrink: 0 }}
                    >
                        <Icon size={20} />
                    </ThemeIcon>
                    <Stack gap={4}>
                        <Text fw={700} c={ink}>
                            {title}
                        </Text>
                        <Text size="sm" c={muted} lh={1.6}>
                            {text}
                        </Text>
                    </Stack>
                </Group>
            ))}
        </SimpleGrid>
    );
}

/**
 * The public PDF checker in the landing page's style, all in one column: on its own page, and on
 * small screens over the landing page. Needs `brandPalette` above.
 */
export default function VerifyPanel() {
    return (
        <Stack gap="xl">
            <VerifyHeading />
            <VerifyChecker />
            <VerifySignedInLink />
            <VerifyPoints />
        </Stack>
    );
}
