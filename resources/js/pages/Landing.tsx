import { Head, Link, router } from "@inertiajs/react";
import {
    Accordion,
    ActionIcon,
    Anchor,
    Badge,
    Box,
    Button,
    type ButtonProps,
    Container,
    Grid,
    Group,
    Modal,
    Paper,
    SegmentedControl,
    SimpleGrid,
    Stack,
    Stat,
    Text,
    ThemeIcon,
    Title,
    UnstyledButton,
    useComputedColorScheme,
    useDirection,
} from "@mantine/core";
import {
    IconArrowDownRight,
    IconArrowRight,
    IconArrowsExchange,
    IconArrowUpRight,
    IconBell,
    IconBolt,
    IconBuildingSkyscraper,
    IconCheck,
    IconChevronLeft,
    IconChevronRight,
    IconClock,
    IconDeviceMobile,
    IconFileCertificate,
    IconFileText,
    IconFingerprint,
    IconFolder,
    IconGitBranch,
    IconHistory,
    IconKey,
    IconLanguage,
    IconLock,
    IconMail,
    IconMailCheck,
    IconSearch,
    IconShieldCheck,
    IconShieldLock,
    IconShieldSearch,
    IconSignature,
    IconUserShare,
    IconUsers,
    IconX,
} from "@tabler/icons-react";
import { type CSSProperties, type MouseEvent, useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { Trans, useTranslation } from "react-i18next";
import {
    brandPalette,
    fixedInk,
    ghostButton,
    green,
    ink,
    muted,
    paper,
    solidButton,
    Wordmark,
} from "@/components/Brand";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import LanguagePreviewToggle from "@/components/LanguagePreviewToggle";
import LegalLinks from "@/components/LegalLinks";
import RegisterShutters from "@/components/RegisterShutters";
import VerifyShutters from "@/components/VerifyShutters";
import i18n, { language } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

/**
 * The landing page's headings are set tight for Latin letters. Thaana's marks above and below the
 * letters need the room, so in Dhivehi the lines are taller and the letters keep their spacing.
 */
const thaana = language === "dv";
const headingLineHeight = (latin: number) => (thaana ? 1.5 : latin);
const tracking = (latin: string) => (thaana ? "normal" : latin);

type PageProps = components["schemas"]["LandingPageProps"];

const onGreenButton = {
    "--button-bg": fixedInk,
    "--button-hover": "#000",
    "--button-color": "#fff",
} as CSSProperties;

const onGreenOutlineButton = {
    "--button-color": fixedInk,
    "--button-bd": `1px solid ${fixedInk}`,
    "--button-hover": "rgba(24, 35, 31, .08)",
} as CSSProperties;

const processSteps: {
    number: string;
    title: string;
    description: string;
    icon: typeof IconFileText;
}[] = [
    {
        number: "01",
        title: i18n.t("public:landing.uploadTheDocument"),
        description: i18n.t("public:landing.eachPdfIsValidated"),
        icon: IconFileText,
    },
    {
        number: "02",
        title: i18n.t("public:landing.setTheApprovalPath"),
        description: i18n.t("public:landing.chooseWhoSignsIn"),
        icon: IconUsers,
    },
    {
        number: "03",
        title: i18n.t("public:landing.reviewAndSign"),
        description: i18n.t("public:landing.eachSignatoryIsNotified"),
        icon: IconSignature,
    },
    {
        number: "04",
        title: i18n.t("public:landing.keepTheSignedCopy"),
        description: i18n.t("public:landing.signaturesAreStampedIn"),
        icon: IconHistory,
    },
];

type TourLanguage = "en" | "dv";

/**
 * The same approval in both languages, taken by the end-to-end tests (`e2e/`): the app's screens in
 * the page's colour scheme, the signed PDF's pages as they are.
 */
const tourImage = (shown: TourLanguage, name: string, scheme?: "light" | "dark") =>
    scheme ? `/images/${shown}/${scheme}/${name}.jpg` : `/images/${shown}/${name}.jpg`;

const tour: { image: string; title: string; description: string }[] = [
    {
        image: "1-documents",
        title: i18n.t("public:landing.uploadTheDocument"),
        description: i18n.t("public:landing.eachPdfIsValidated"),
    },
    {
        image: "2-signature-placement",
        title: i18n.t("public:landing.placeTheSignatureBoxes"),
        description: i18n.t("public:landing.assignEachSignatoryAnd"),
    },
    {
        image: "6-review",
        title: i18n.t("public:landing.reviewAndSign"),
        description: i18n.t("public:landing.whenTheirTurnComes"),
    },
    {
        image: "7-approvals-signed",
        title: i18n.t("public:landing.downloadTheSignedCopy"),
        description: i18n.t("public:landing.theSignedPdfThe"),
    },
];

/** A picture in the tour's viewer, with the words shown over it. */
interface Slide {
    src: string;
    title: string;
    description?: string;
    aspectRatio?: string;
}

/**
 * A screenshot in a soft frame, so it reads as a picture of the app rather than the page. Clicking
 * it opens the tour's viewer on it.
 */
function Screenshot({ slide, onOpen }: { slide: Slide; onOpen: () => void }) {
    const { t } = useTranslation("public");

    return (
        <UnstyledButton
            onClick={onOpen}
            aria-label={t("landing.enlarge", { alt: slide.title })}
            display="block"
            w="100%"
            style={{ cursor: "zoom-in" }}
        >
            <Box
                component="img"
                src={slide.src}
                alt={slide.title}
                loading="lazy"
                w="100%"
                display="block"
                style={{
                    // Holds its place until it loads, so the page doesn't move.
                    aspectRatio: slide.aspectRatio ?? "8 / 5",
                    borderRadius: 12,
                    border: "1px solid var(--landing-border)",
                    boxShadow: "0 18px 50px rgba(24, 35, 31, .12)",
                    background: "#fff",
                }}
            />
        </UnstyledButton>
    );
}

/**
 * The tour's pictures full screen, one at a time: fitted to the window with their words over them,
 * or, clicked, at full size to read. The arrow keys and the buttons at the sides move through them,
 * the way the page reads, and round from the last to the first.
 */
function Lightbox({
    slides,
    index,
    onChange,
    onClose,
}: {
    slides: Slide[];
    index: number | null;
    onChange: (index: number) => void;
    onClose: () => void;
}) {
    const { t } = useTranslation("public");
    const { dir } = useDirection();
    const [zoomed, setZoomed] = useState(false);
    const slide = index === null ? null : slides[index];

    const step = (by: number) => {
        if (index === null) return;
        setZoomed(false);
        onChange((index + by + slides.length) % slides.length);
    };

    useEffect(() => {
        if (index === null) return;
        const onKey = (event: KeyboardEvent) => {
            if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
            event.preventDefault();
            const forward = (event.key === "ArrowRight") === (dir === "ltr");
            setZoomed(false);
            onChange((index + (forward ? 1 : -1) + slides.length) % slides.length);
        };
        window.addEventListener("keydown", onKey);
        return () => window.removeEventListener("keydown", onKey);
    }, [index, dir, slides.length, onChange]);

    // Zooms in on the spot that was clicked, rather than the top left corner.
    const toggleZoom = (event: MouseEvent<HTMLImageElement>) => {
        if (zoomed) return setZoomed(false);

        const image = event.currentTarget;
        const bounds = image.getBoundingClientRect();
        const x = (event.clientX - bounds.left) / bounds.width;
        const y = (event.clientY - bounds.top) / bounds.height;
        flushSync(() => setZoomed(true));

        const viewport = image.closest<HTMLElement>("[data-lightbox-viewport]");
        viewport?.scrollTo(
            x * image.offsetWidth - viewport.clientWidth / 2,
            y * image.offsetHeight - viewport.clientHeight / 2,
        );
    };

    const [Previous, Next] =
        dir === "rtl" ? [IconChevronRight, IconChevronLeft] : [IconChevronLeft, IconChevronRight];
    const sideButton = (by: number, label: string, Icon: typeof IconChevronLeft) => (
        <ActionIcon
            variant="default"
            radius="xl"
            size="xl"
            aria-label={label}
            onClick={() => step(by)}
            pos="absolute"
            top="50%"
            style={{
                transform: "translateY(-50%)",
                zIndex: 1,
                [by < 0 ? "insetInlineStart" : "insetInlineEnd"]: 16,
            }}
        >
            <Icon size={22} stroke={1.6} />
        </ActionIcon>
    );

    return (
        <Modal
            opened={slide !== null}
            onClose={onClose}
            onExitTransitionEnd={() => setZoomed(false)}
            title={
                index !== null &&
                t("landing.slideCount", { current: index + 1, total: slides.length })
            }
            fullScreen
            styles={{
                body: {
                    position: "relative",
                    height: "calc(100dvh - 60px)",
                    padding: 0,
                },
            }}
        >
            {slide && (
                <>
                    {sideButton(-1, t("landing.previousScreenshot"), Previous)}
                    {sideButton(1, t("landing.nextScreenshot"), Next)}
                    <Box
                        data-lightbox-viewport
                        h="100%"
                        display="flex"
                        style={{ overflow: "auto" }}
                    >
                        <Box
                            m="auto"
                            pos="relative"
                            style={zoomed ? undefined : { maxWidth: "100%", maxHeight: "100%" }}
                        >
                            <Box
                                component="img"
                                src={slide.src}
                                alt={slide.title}
                                onClick={toggleZoom}
                                display="block"
                                style={
                                    zoomed
                                        ? { cursor: "zoom-out", maxWidth: "none" }
                                        : {
                                              cursor: "zoom-in",
                                              maxWidth: "100%",
                                              maxHeight: "calc(100dvh - 60px)",
                                              objectFit: "contain",
                                          }
                                }
                            />
                            {!zoomed && (
                                <Box
                                    pos="absolute"
                                    bottom={0}
                                    left={0}
                                    right={0}
                                    px="lg"
                                    pt={48}
                                    pb="md"
                                    style={{
                                        // Clicks reach the picture beneath, to zoom it.
                                        pointerEvents: "none",
                                        color: "#fff",
                                        background:
                                            "linear-gradient(to top, rgba(12, 20, 17, .88), rgba(12, 20, 17, .6) 60%, transparent)",
                                    }}
                                >
                                    <Text fw={650} size="lg" c="inherit">
                                        {slide.title}
                                    </Text>
                                    {slide.description && (
                                        <Text size="sm" lh={1.6} mt={4} c="inherit" maw={720}>
                                            {slide.description}
                                        </Text>
                                    )}
                                </Box>
                            )}
                        </Box>
                    </Box>
                </>
            )}
        </Modal>
    );
}

/** One approval in pictures, in English or Dhivehi whatever language the page itself is in. */
function Tour() {
    const { t } = useTranslation("public");
    const [shown, setShown] = useState<TourLanguage>(language === "dv" ? "dv" : "en");
    const scheme = useComputedColorScheme("light", { getInitialValueInEffect: false });
    const [opened, setOpened] = useState<number | null>(null);

    const slides: Slide[] = [
        ...tour.map(({ image, title, description }) => ({
            src: tourImage(shown, image, scheme),
            title,
            description,
        })),
        {
            src: tourImage(shown, "8-signed-page"),
            title: t("landing.aSignedPageWith"),
            description: t("landing.eachSignatureIsStamped"),
            aspectRatio: "210 / 297",
        },
        {
            src: tourImage(shown, "9-audit-trail"),
            title: t("landing.theAuditTrailPage"),
            description: t("landing.eachSignatureIsStamped"),
            aspectRatio: "210 / 297",
        },
    ];
    const signedPage = tour.length;

    return (
        <Container size="xl" pt={{ base: 76, md: 112 }} id="tour">
            <Text size="sm" fw={650} c="#668b5b">
                {t("landing.seeItInAction")}
            </Text>
            <Title
                order={2}
                c={ink}
                fz="clamp(2.2rem, 4vw, 3.7rem)"
                lh={headingLineHeight(1.08)}
                mt="md"
                maw={720}
                style={{ letterSpacing: tracking("-.065em") }}
            >
                {t("landing.oneAgreementFromStart")}
            </Title>

            <Group justify="space-between" align="flex-end" gap="lg" mt="md">
                <Box maw={620}>
                    <Text c={muted} lh={1.7}>
                        {t("landing.selectAnyScreenshotTo")}
                    </Text>
                    {shown === "dv" && (
                        <Text c={muted} size="sm" lh={1.7} mt={4}>
                            {t("landing.dhivehiInPreview")}
                        </Text>
                    )}
                </Box>
                <SegmentedControl
                    aria-label={t("landing.screenshotLanguage")}
                    value={shown}
                    onChange={(value) => setShown(value as TourLanguage)}
                    data={[
                        // i18n-ignore: a language is named in itself, whatever the page is in.
                        { value: "en", label: "English" },
                        // i18n-ignore: a language is named in itself, whatever the page is in.
                        { value: "dv", label: <span lang="dv">ދިވެހި</span> },
                    ]}
                />
            </Group>

            <SimpleGrid cols={{ base: 1, md: 2 }} spacing={40} mt={40}>
                {tour.map(({ title, description }, index) => (
                    <Stack key={title} gap="md">
                        <Screenshot slide={slides[index]} onOpen={() => setOpened(index)} />
                        <Group gap="sm" wrap="nowrap" align="flex-start">
                            <Text c="#668b5b" fw={700} size="sm">
                                {String(index + 1).padStart(2, "0")}
                            </Text>
                            <Box>
                                <Text fw={650} c={ink}>
                                    {title}
                                </Text>
                                <Text c={muted} size="sm" lh={1.7} mt={4}>
                                    {description}
                                </Text>
                            </Box>
                        </Group>
                    </Stack>
                ))}
            </SimpleGrid>

            <Grid mt={{ base: 60, md: 90 }} gap="xl" align="center">
                <Grid.Col span={{ base: 12, md: 4 }}>
                    <ThemeIcon size={44} radius="md" variant="light" color="green" mb="md">
                        <IconFileCertificate size={22} stroke={1.6} />
                    </ThemeIcon>
                    <Title order={3} c={ink} style={{ letterSpacing: tracking("-.04em") }}>
                        {t("landing.theSignedCopy")}
                    </Title>
                    <Text c={muted} lh={1.7} mt="sm">
                        {t("landing.eachSignatureIsStamped")}
                    </Text>
                </Grid.Col>
                <Grid.Col span={{ base: 6, md: 4 }}>
                    <Screenshot slide={slides[signedPage]} onOpen={() => setOpened(signedPage)} />
                </Grid.Col>
                <Grid.Col span={{ base: 6, md: 4 }}>
                    <Screenshot
                        slide={slides[signedPage + 1]}
                        onOpen={() => setOpened(signedPage + 1)}
                    />
                </Grid.Col>
            </Grid>

            <Lightbox
                slides={slides}
                index={opened}
                onChange={setOpened}
                onClose={() => setOpened(null)}
            />
        </Container>
    );
}

const features = [
    {
        icon: IconFileText,
        title: i18n.t("public:landing.documentsCheckedOnArrival"),
        description: i18n.t("public:landing.pdfsGoStraightTo"),
    },
    {
        icon: IconGitBranch,
        title: i18n.t("public:landing.approvalsWithAClear"),
        description: i18n.t("public:landing.arrangeSignatoriesIntoSequential"),
    },
    {
        icon: IconFileCertificate,
        title: i18n.t("public:landing.aSignedCopyYou"),
        description: i18n.t("public:landing.onceEveryoneHasApproved"),
    },
    {
        icon: IconBell,
        title: i18n.t("public:landing.notifiedAtTheRight"),
        description: i18n.t("public:landing.inTheAppAnd"),
    },
    {
        icon: IconFolder,
        title: i18n.t("public:landing.foldersForEveryTeam"),
        description: i18n.t("public:landing.foldersForEveryTeamText"),
    },
    {
        icon: IconClock,
        title: i18n.t("public:landing.timeToSign"),
        description: i18n.t("public:landing.timeToSignText"),
    },
    {
        icon: IconLanguage,
        title: i18n.t("public:landing.inYourLanguages"),
        description: i18n.t("public:landing.inYourLanguagesText"),
    },
    {
        icon: IconShieldSearch,
        title: i18n.t("public:landing.anyoneCanCheck"),
        description: i18n.t("public:landing.anyoneCanCheckText"),
    },
    {
        icon: IconSearch,
        title: i18n.t("public:landing.featureSearch"),
        description: i18n.t("public:landing.featureSearchText"),
    },
    {
        icon: IconBolt,
        title: i18n.t("public:landing.featureLive"),
        description: i18n.t("public:landing.featureLiveText"),
    },
    {
        icon: IconDeviceMobile,
        title: i18n.t("public:landing.featurePhone"),
        description: i18n.t("public:landing.featurePhoneText"),
    },
    {
        icon: IconArrowsExchange,
        title: i18n.t("public:landing.featureChanges"),
        description: i18n.t("public:landing.featureChangesText"),
    },
];

/** What Paperless is for: approvals among an organization's own members. */
const fitFor = [
    i18n.t("public:landing.internalPdfApprovalsPolicies"),
    i18n.t("public:landing.orderedApprovalLevelsWith"),
    i18n.t("public:landing.accountabilityInsideYourOrganization"),
    i18n.t("public:landing.anAuditTrailYou"),
    i18n.t("public:landing.workingInMoreThanOneLanguage"),
];

/** What it doesn't do today, so nobody adopts it for the wrong job. */
const notFor = [
    i18n.t("public:landing.sendingDocumentsToPeople"),
    i18n.t("public:landing.aCertificatePerSignatory"),
    i18n.t("public:landing.advancedOrQualifiedElectronic"),
    i18n.t("public:landing.aPublicSigningNetwork"),
];

const trustPoints: { icon: typeof IconFileText; title: string; description: string }[] = [
    {
        icon: IconFingerprint,
        title: i18n.t("public:landing.fingerprintedFiles"),
        description: i18n.t("public:landing.everyDocumentAndSignature"),
    },
    {
        icon: IconHistory,
        title: i18n.t("public:landing.anAuditTrailIn"),
        description: i18n.t("public:landing.whoApprovedWhenAnd"),
    },
    {
        icon: IconBuildingSkyscraper,
        title: i18n.t("public:landing.organizationsKeptSeparate"),
        description: i18n.t("public:landing.eachOrganizationHasIts"),
    },
    {
        icon: IconShieldCheck,
        title: i18n.t("public:landing.rolesAndPermissions"),
        description: i18n.t("public:landing.eachOrganizationDefinesIts"),
    },
    {
        icon: IconUserShare,
        title: i18n.t("public:landing.transparentSupportAccess"),
        description: i18n.t("public:landing.whenSupportActsOn"),
    },
    {
        icon: IconLock,
        title: i18n.t("public:landing.changesOnRecord"),
        description: i18n.t("public:landing.changesOnRecordText"),
    },
    {
        icon: IconShieldLock,
        title: i18n.t("public:landing.uploadsScanned"),
        description: i18n.t("public:landing.uploadsScannedText"),
    },
    {
        icon: IconKey,
        title: i18n.t("public:landing.twoFactor"),
        description: i18n.t("public:landing.twoFactorText"),
    },
    {
        icon: IconMailCheck,
        title: i18n.t("public:landing.invitationOnly"),
        description: i18n.t("public:landing.invitationOnlyText"),
    },
];

/** What the shared instance gives an organization. */
const hostingPoints = [
    i18n.t("public:landing.yourOrganizationOnIts"),
    i18n.t("public:landing.itsDocumentsMembersAnd"),
    i18n.t("public:landing.updatesMonitoringAndBackups"),
];

const faqs: { question: string; answer: string }[] = [
    {
        question: i18n.t("public:landing.whereDoesPaperlessRun"),
        answer: i18n.t("public:landing.paperlessCurrentlyRunsOn"),
    },
    {
        question: i18n.t("public:landing.canITakeA"),
        answer: i18n.t("public:landing.takeBackAnswer"),
    },
    {
        question: i18n.t("public:landing.canOurOrganizationRequire"),
        answer: i18n.t("public:landing.requireApprovalAnswer"),
    },
    {
        question: i18n.t("public:landing.canWeChooseWhich"),
        answer: i18n.t("public:landing.yesForEachKind"),
    },
    {
        question: i18n.t("public:landing.whatIfSomeoneDoesntSign"),
        answer: i18n.t("public:landing.whatIfSomeoneDoesntSignAnswer"),
    },
    {
        question: i18n.t("public:landing.signatoryAway"),
        answer: i18n.t("public:landing.signatoryAwayAnswer"),
    },
    {
        question: i18n.t("public:landing.whatHappensWhenSomeone"),
        answer: i18n.t("public:landing.theWorkflowStopsAt"),
    },
    {
        question: i18n.t("public:landing.canIFixA"),
        answer: i18n.t("public:landing.fixAMistakeAnswer"),
    },
    {
        question: i18n.t("public:landing.howDoSignaturesWork"),
        answer: i18n.t("public:landing.eachMemberDrawsTheir"),
    },
    {
        question: i18n.t("public:landing.areTheseDigitalSignatures"),
        answer: i18n.t("public:landing.digitalSignaturesAnswer"),
    },
    {
        question: i18n.t("public:landing.howCanSomeoneCheck"),
        answer: i18n.t("public:landing.paperlessRecordsTheSha"),
    },
    {
        question: i18n.t("public:landing.whichLanguages"),
        answer: i18n.t("public:landing.whichLanguagesAnswer"),
    },
    {
        question: i18n.t("public:landing.whoCanSeeOur"),
        answer: i18n.t("public:landing.eachOrganizationWorksOn"),
    },
];

function ProductPreview() {
    const { t } = useTranslation("public");

    return (
        <Box pos="relative" maw={610} mx="auto" w="100%" style={{ transform: "rotate(1deg)" }}>
            <Box
                pos="absolute"
                top={-18}
                right={-18}
                bottom={-18}
                left={-18}
                style={{
                    border: "1px solid var(--landing-border)",
                    borderRadius: 24,
                    transform: "rotate(-3deg)",
                }}
            />
            <Paper
                radius="xl"
                shadow="0 28px 80px rgba(10, 24, 17, .22)"
                p={0}
                bg="var(--landing-card)"
                style={{ overflow: "hidden", border: "1px solid rgba(255,255,255,.14)" }}
            >
                <Group
                    h={54}
                    px="lg"
                    justify="space-between"
                    style={{ background: "#202c26", color: "#fff" }}
                >
                    <Group gap={8}>
                        <Box w={7} h={7} bg="#e8a18a" style={{ borderRadius: 99 }} />
                        <Box w={7} h={7} bg="#e8d18a" style={{ borderRadius: 99 }} />
                        <Box w={7} h={7} bg="#a8d79a" style={{ borderRadius: 99 }} />
                    </Group>
                    <Text size="xs" c="rgba(255,255,255,.68)" fw={600}>
                        {t("landing.acmeWorkspace")}
                    </Text>
                    <Box w={42} />
                </Group>

                <Box
                    p={{ base: "md", sm: "xl" }}
                    style={{ background: "var(--landing-card)", color: ink }}
                >
                    <Box mb="xl">
                        <Title order={3} c={ink} style={{ letterSpacing: tracking("-.04em") }}>
                            {t("landing.previewTitle")}
                        </Title>
                        <Text size="sm" c={muted} mt={4}>
                            {t("landing.previewDescription")}
                        </Text>
                    </Box>

                    <Group gap="xl" mb="lg" wrap="nowrap">
                        {[
                            [12, t("landing.inProgress")],
                            [3, t("landing.drafts")],
                            [28, t("landing.approvedThisMonth")],
                        ].map(([value, label]) => (
                            <Stat
                                key={label}
                                size="sm"
                                label={label}
                                value={value}
                                styles={{ label: { color: muted }, value: { color: ink } }}
                            />
                        ))}
                    </Group>

                    <Paper
                        withBorder
                        radius="md"
                        p="md"
                        mb="sm"
                        bg="var(--landing-card-inner)"
                        style={{ borderColor: "var(--landing-border)" }}
                    >
                        <Group justify="space-between" mb="md">
                            <Text fw={700} size="sm" c={ink}>
                                {t("landing.waitingForYourSignature")}
                            </Text>
                            <Text size="xs" c={muted}>
                                {t("landing.viewAll")}
                            </Text>
                        </Group>
                        {[
                            [t("landing.supplierAgreementPdf"), t("landing.requestedByMorganLee")],
                            [t("landing.budgetApprovalPdf"), t("landing.requestedByJamieChen")],
                        ].map(([name, by]) => (
                            <Group
                                key={name}
                                justify="space-between"
                                py="sm"
                                wrap="nowrap"
                                style={{ borderTop: "1px solid var(--landing-border)" }}
                            >
                                <Group gap="sm" wrap="nowrap" style={{ minWidth: 0 }}>
                                    <ThemeIcon color="gray" variant="light" radius="md">
                                        <IconFileText size={17} />
                                    </ThemeIcon>
                                    <Box style={{ minWidth: 0 }}>
                                        <Text size="sm" fw={600} c={ink} lineClamp={1}>
                                            {name}
                                        </Text>
                                        <Text size="xs" c={muted} lineClamp={1}>
                                            {by}
                                        </Text>
                                    </Box>
                                </Group>
                                <Badge color="orange" variant="light">
                                    {t("landing.review")}
                                </Badge>
                            </Group>
                        ))}
                    </Paper>

                    <Paper
                        withBorder
                        radius="md"
                        p="md"
                        bg="var(--landing-card-inner)"
                        style={{ borderColor: "var(--landing-border)" }}
                    >
                        <Group justify="space-between" mb="sm">
                            <Text fw={700} size="sm" c={ink}>
                                {t("landing.contractRenewal")}
                            </Text>
                            <Badge color="blue" variant="light">
                                {t("landing.inProgress")}
                            </Badge>
                        </Group>
                        <Group gap={6} mb={7}>
                            {[1, 2, 3, 4].map((step) => (
                                <Box
                                    key={step}
                                    h={5}
                                    style={{
                                        flex: 1,
                                        borderRadius: 99,
                                        background: step < 3 ? "#8ab77b" : "var(--landing-border)",
                                    }}
                                />
                            ))}
                        </Group>
                        <Group justify="space-between">
                            <Text size="xs" c={muted}>
                                {t("landing.n2Of4Approvals")}
                            </Text>
                            <Text size="xs" c={muted}>
                                {t("landing.level3Next")}
                            </Text>
                        </Group>
                    </Paper>

                    <Paper
                        withBorder
                        radius="md"
                        p="md"
                        mt="sm"
                        bg="var(--landing-card-inner)"
                        style={{ borderColor: "var(--landing-border)" }}
                    >
                        <Group justify="space-between" wrap="nowrap">
                            <Group gap="sm" wrap="nowrap" style={{ minWidth: 0 }}>
                                <ThemeIcon color="teal" variant="light" radius="md">
                                    <IconFileCertificate size={17} />
                                </ThemeIcon>
                                <Box style={{ minWidth: 0 }}>
                                    <Text size="sm" fw={600} c={ink} lineClamp={1}>
                                        {t("landing.leaseRenewalSignedPdf")}
                                    </Text>
                                    <Text size="xs" c={muted} ff="monospace" lineClamp={1}>
                                        {/* i18n-ignore: a sample fingerprint */}
                                        sha256 9f86d081…0f00a08
                                    </Text>
                                </Box>
                            </Group>
                            <Badge color="teal" variant="light">
                                {t("landing.signed")}
                            </Badge>
                        </Group>
                    </Paper>
                </Box>
            </Paper>

            <Paper
                radius="lg"
                p="sm"
                shadow="lg"
                pos="absolute"
                bottom={-22}
                left={-28}
                visibleFrom="sm"
                bg="var(--landing-card-inner)"
                style={{ border: "1px solid var(--landing-border)" }}
            >
                <Group gap="xs">
                    <ThemeIcon color="blue" variant="light" radius="xl">
                        <IconBell size={15} />
                    </ThemeIcon>
                    <Box>
                        <Text size="xs" fw={700} c={ink}>
                            {t("landing.yourSignatureIsNeeded")}
                        </Text>
                        <Text size="xs" c={muted}>
                            {t("landing.morganAskedYouTo")}
                        </Text>
                    </Box>
                </Group>
            </Paper>
        </Box>
    );
}

/** A link to the demo, which may be on another host, so it's a plain link rather than Inertia's. */
type LandingPlan = PageProps["plans"][number];

/** The plans on offer, a term length at a time, the free plan in both. */
function Pricing({ plans, tax }: { plans: LandingPlan[]; tax: PageProps["tax"] }) {
    const { t } = useTranslation("public");
    const { t: tBilling } = useTranslation("billing");
    const { t: tWorkflows } = useTranslation("workflows");
    const intervals = (["month", "year"] as const).filter((interval) =>
        plans.some((plan) => !plan.free && plan.interval === interval),
    );
    const [interval, setInterval] = useState<"month" | "year">(intervals[0] ?? "month");
    const shown = plans.filter((plan) => plan.free || plan.interval === interval);
    const typeLabel = (type: LandingPlan["workflows"][number]["workflow_type"]) =>
        ({ electronic_signature: tWorkflows("workflows.electronicSignature") })[type];

    return (
        <Container size="xl" pb={{ base: 76, md: 112 }} id="pricing">
            <Grid mb={40} align="end">
                <Grid.Col span={{ base: 12, md: 7 }}>
                    <Text size="sm" fw={650} c="#668b5b">
                        {t("landing.pricing")}
                    </Text>
                    <Title
                        order={2}
                        c={ink}
                        fz="clamp(2.2rem, 4vw, 3.7rem)"
                        lh={headingLineHeight(1.08)}
                        mt="md"
                        style={{ letterSpacing: tracking("-.065em") }}
                    >
                        {t("landing.pricingTitle")}
                    </Title>
                </Grid.Col>
                <Grid.Col span={{ base: 12, md: 5 }}>
                    <Text c={muted} lh={1.7} maw={430} ml="auto">
                        {t("landing.pricingBody")}
                    </Text>
                </Grid.Col>
            </Grid>

            {intervals.length > 1 && (
                <SegmentedControl
                    mb="lg"
                    radius="xl"
                    aria-label={t("landing.termLength")}
                    value={interval}
                    onChange={(value) => setInterval(value as typeof interval)}
                    data={[
                        { value: "month", label: t("landing.monthly") },
                        { value: "year", label: t("landing.yearly") },
                    ]}
                />
            )}

            <SimpleGrid cols={{ base: 1, sm: 2, md: Math.min(shown.length, 4) }} spacing="lg">
                {shown.map((plan) => (
                    <Paper
                        key={plan.name}
                        p="lg"
                        radius="lg"
                        bg="var(--landing-card)"
                        style={{ border: "1px solid var(--landing-border)" }}
                    >
                        <Stack gap="sm">
                            <Text fw={650} c={ink} style={{ letterSpacing: tracking("-.02em") }}>
                                {plan.name}
                            </Text>
                            <Text c={ink} fz={28} fw={700} lh={1.1}>
                                {plan.free ? tBilling("free") : plan.total}
                            </Text>
                            {!plan.free && (
                                <Text c={muted} size="sm" mt={-8}>
                                    {plan.interval === "year"
                                        ? t("landing.perYear")
                                        : t("landing.perMonth")}
                                    {tax &&
                                        ` · ${t("landing.plusTax", { price: plan.price, name: tax.name, rate: tax.rate })}`}
                                </Text>
                            )}
                            {plan.description && (
                                <Text c={muted} size="sm" lh={1.6}>
                                    {plan.description}
                                </Text>
                            )}
                            <Stack gap={6} mt="xs">
                                {[
                                    plan.max_seats != null
                                        ? tBilling("seatsLimit", { count: plan.max_seats })
                                        : tBilling("anySeats"),
                                    plan.max_storage_bytes != null
                                        ? tBilling("storageLimit", {
                                              size: formatBytes(plan.max_storage_bytes),
                                          })
                                        : tBilling("anyStorage"),
                                    ...plan.workflows.map((row) =>
                                        row.limit != null
                                            ? tBilling("workflowLimit", {
                                                  count: row.limit,
                                                  type: typeLabel(row.workflow_type),
                                              })
                                            : tBilling("anyWorkflows", {
                                                  type: typeLabel(row.workflow_type),
                                              }),
                                    ),
                                ].map((line) => (
                                    <Group key={line} gap="xs" wrap="nowrap" align="flex-start">
                                        <ThemeIcon
                                            size={18}
                                            radius="xl"
                                            color="green"
                                            variant="light"
                                        >
                                            <IconCheck size={11} />
                                        </ThemeIcon>
                                        <Text c={ink} size="sm" lh={1.5}>
                                            {line}
                                        </Text>
                                    </Group>
                                ))}
                            </Stack>
                        </Stack>
                    </Paper>
                ))}
            </SimpleGrid>
        </Container>
    );
}

function DemoButton({ href, label, ...props }: { href: string; label?: string } & ButtonProps) {
    const { t } = useTranslation("public");

    return (
        <Button component="a" href={href} {...props}>
            {label ?? t("landing.tryTheDemo")}
        </Button>
    );
}

/** Starts the sign-up, shown only while the platform takes them. */
function RegisterButton({ label, ...props }: { label?: string } & ButtonProps) {
    const { t } = useTranslation("public");

    return (
        <Button
            component={Link}
            href={url.GET("/register")}
            preserveScroll
            preserveState
            {...props}
        >
            {label ?? t("landing.createYourOrganization")}
        </Button>
    );
}

export default function Landing({
    contact_email: contactEmail,
    demo_url: demoUrl,
    registration_open: registrationOpen,
    verifying,
    registering,
    plans,
    tax,
}: PageProps) {
    const { t } = useTranslation("public");

    const computedColorScheme = useComputedColorScheme("light", { getInitialValueInEffect: false });
    const isDark = computedColorScheme === "dark";
    const close = () => router.visit(url.GET("/"), { preserveScroll: true, preserveState: true });

    const stepTitles = {
        account: t("account.createYourAccount"),
        verify: t("verify.checkYourEmail"),
        organization: t("organization.nameYourOrganization"),
    };
    const title = registering
        ? t("registrationLayout.createYourOrganization", { title: stepTitles[registering.step] })
        : verifying
          ? t("verifyPdf.title")
          : t("landing.internalPdfApprovals");

    return (
        <>
            <Head title={title}>
                <meta name="description" content={t("landing.paperlessProvidesInternalPdf")} />
            </Head>

            <Box
                data-mantine-color-scheme={computedColorScheme}
                style={
                    {
                        background: paper,
                        color: "var(--landing-ink)",
                        overflow: "hidden",
                        ...brandPalette(isDark),
                    } as CSSProperties
                }
            >
                <Container size="xl">
                    <Group h={82} justify="space-between" wrap="nowrap">
                        <Wordmark />
                        <Group gap="lg" wrap="nowrap" visibleFrom="md">
                            <Anchor href="#platform" c={muted} size="sm" fw={600}>
                                {t("landing.platform")}
                            </Anchor>
                            <Anchor href="#how-it-works" c={muted} size="sm" fw={600}>
                                {t("landing.howItWorks")}
                            </Anchor>
                            <Anchor href="#tour" c={muted} size="sm" fw={600} visibleFrom="lg">
                                {t("landing.tour")}
                            </Anchor>
                            <Anchor href="#trust" c={muted} size="sm" fw={600} visibleFrom="lg">
                                {t("landing.trust")}
                            </Anchor>
                            <Anchor
                                href="#deployment"
                                c={muted}
                                size="sm"
                                fw={600}
                                visibleFrom="lg"
                            >
                                {t("landing.deployment")}
                            </Anchor>
                            {plans.length > 0 && (
                                <Anchor href="#pricing" c={muted} size="sm" fw={600}>
                                    {t("landing.pricing")}
                                </Anchor>
                            )}
                            <Anchor
                                href="#organizations"
                                c={muted}
                                size="sm"
                                fw={600}
                                visibleFrom="lg"
                            >
                                {t("landing.forOrganizations")}
                            </Anchor>
                            <Anchor href="#faq" c={muted} size="sm" fw={600}>
                                {t("landing.faq")}
                            </Anchor>
                            <Anchor
                                component={Link}
                                href={url.GET("/verify")}
                                preserveScroll
                                preserveState
                                c={muted}
                                size="sm"
                                fw={600}
                                style={{ whiteSpace: "nowrap" }}
                            >
                                {t("landing.checkAPdf")}
                            </Anchor>
                        </Group>
                        <Group gap="xs" wrap="nowrap">
                            <Button
                                component={Link}
                                href={url.GET("/login")}
                                variant="subtle"
                                radius="xl"
                                style={ghostButton}
                            >
                                {t("landing.signIn")}
                            </Button>
                            {/* On a phone the hero's own button starts the sign-up, so the header keeps
                                Sign in for people coming back. */}
                            {registrationOpen ? (
                                <RegisterButton
                                    label={t("landing.getStarted")}
                                    visibleFrom="xs"
                                    radius="xl"
                                    style={solidButton}
                                    rightSection={<IconArrowRight size={16} />}
                                />
                            ) : (
                                <DemoButton
                                    href={demoUrl}
                                    visibleFrom="xs"
                                    radius="xl"
                                    style={solidButton}
                                    rightSection={<IconArrowUpRight size={16} />}
                                />
                            )}
                            <LanguagePreviewToggle />
                            <ColorSchemeToggle />
                        </Group>
                    </Group>

                    <Grid my={{ base: 48, md: 70 }} align="center" py={{ base: 54, md: 100 }}>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Badge
                                variant="light"
                                color="dark"
                                radius="xl"
                                size="lg"
                                tt="none"
                                c={ink}
                                leftSection={
                                    <Box w={7} h={7} bg="#78a96a" style={{ borderRadius: 99 }} />
                                }
                            >
                                {t("landing.internalPdfApprovals2")}
                            </Badge>
                            <Title
                                order={1}
                                mt="xl"
                                c={ink}
                                fz="clamp(3.2rem, 6.4vw, 5.7rem)"
                                lh={headingLineHeight(0.99)}
                                fw={650}
                                style={{ letterSpacing: tracking("-.075em") }}
                            >
                                {t("landing.headlineDocuments")}
                                <br />
                                {t("landing.workflows")}
                                <br />
                                {t("landing.headlineAccountability")}
                            </Title>
                            <Text
                                c={muted}
                                fz={{ base: "md", md: "lg" }}
                                lh={1.7}
                                mt="xl"
                                maw={470}
                            >
                                {t("landing.paperlessReplacesExpensiveEnterprise")}
                            </Text>
                            <Group mt={32} gap="sm">
                                {registrationOpen ? (
                                    <>
                                        <RegisterButton
                                            size="lg"
                                            radius="xl"
                                            style={solidButton}
                                            rightSection={<IconArrowRight size={18} />}
                                        />
                                        <DemoButton
                                            href={demoUrl}
                                            size="lg"
                                            radius="xl"
                                            variant="subtle"
                                            style={ghostButton}
                                            rightSection={<IconArrowUpRight size={18} />}
                                        />
                                    </>
                                ) : (
                                    <>
                                        <DemoButton
                                            href={demoUrl}
                                            size="lg"
                                            radius="xl"
                                            style={solidButton}
                                            rightSection={<IconArrowUpRight size={18} />}
                                        />
                                        <Button
                                            component="a"
                                            href="#platform"
                                            size="lg"
                                            radius="xl"
                                            variant="subtle"
                                            style={ghostButton}
                                            rightSection={<IconArrowDownRight size={18} />}
                                        >
                                            {t("landing.exploreThePlatform")}
                                        </Button>
                                    </>
                                )}
                            </Group>
                            {registrationOpen && (
                                <Text size="sm" c={muted} mt="md">
                                    {t("landing.freeToTryYour")}
                                </Text>
                            )}
                            <Group mt={36} gap="xs" wrap="nowrap" align="flex-start">
                                <ThemeIcon size={22} radius="xl" color="green" variant="light">
                                    <IconLock size={13} />
                                </ThemeIcon>
                                <Text size="xs" c={muted}>
                                    {t("landing.everySignedCopyIncludes")}
                                </Text>
                            </Group>
                        </Grid.Col>

                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <ProductPreview />
                        </Grid.Col>
                    </Grid>
                </Container>

                <Container size="xl" pt={{ base: 76, md: 112 }} id="fit">
                    <Grid align="start">
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text size="sm" fw={650} c="#668b5b">
                                {t("landing.whoItSFor")}
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={headingLineHeight(1.08)}
                                mt="md"
                                style={{ letterSpacing: tracking("-.065em") }}
                            >
                                {t("landing.approvalsInsideYourOrganization")}
                            </Title>
                            <Text c={muted} lh={1.7} mt="lg" maw={470}>
                                {t("landing.enterpriseESignTools")}
                            </Text>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <SimpleGrid cols={{ base: 1, sm: 2 }} spacing="xl">
                                <Box>
                                    <Text fw={700} c={ink} mb="sm">
                                        {t("landing.aGoodFitWhen")}
                                    </Text>
                                    <Stack gap="sm">
                                        {fitFor.map((point) => (
                                            <Group
                                                key={point}
                                                gap="sm"
                                                wrap="nowrap"
                                                align="flex-start"
                                            >
                                                <ThemeIcon
                                                    size={22}
                                                    radius="xl"
                                                    color="green"
                                                    variant="light"
                                                >
                                                    <IconCheck size={13} />
                                                </ThemeIcon>
                                                <Text size="sm" c={muted} lh={1.6}>
                                                    {point}
                                                </Text>
                                            </Group>
                                        ))}
                                    </Stack>
                                </Box>
                                <Box>
                                    <Text fw={700} c={ink} mb="sm">
                                        {t("landing.notBuiltForYet")}
                                    </Text>
                                    <Stack gap="sm">
                                        {notFor.map((point) => (
                                            <Group
                                                key={point}
                                                gap="sm"
                                                wrap="nowrap"
                                                align="flex-start"
                                            >
                                                <ThemeIcon
                                                    size={22}
                                                    radius="xl"
                                                    color="gray"
                                                    variant="light"
                                                >
                                                    <IconX size={13} />
                                                </ThemeIcon>
                                                <Text size="sm" c={muted} lh={1.6}>
                                                    {point}
                                                </Text>
                                            </Group>
                                        ))}
                                    </Stack>
                                </Box>
                            </SimpleGrid>
                        </Grid.Col>
                    </Grid>
                </Container>

                <Container size="xl" py={{ base: 76, md: 112 }} id="platform">
                    <Grid my="xl" mb={50} align="end">
                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <Text size="sm" fw={650} c="#668b5b">
                                {t("landing.thePlatform")}
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={headingLineHeight(1.08)}
                                mt="md"
                                style={{ letterSpacing: tracking("-.065em") }}
                            >
                                {t("landing.lessChasing")}
                                <br />
                                {t("landing.aClearView")}
                            </Title>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text c={muted} lh={1.7} maw={430} ml="auto">
                                {t("landing.everyDocumentHasA")}
                            </Text>
                        </Grid.Col>
                    </Grid>

                    <SimpleGrid cols={{ base: 1, sm: 2, md: 4 }} spacing={{ base: "xl", md: 30 }}>
                        {features.map(({ icon: Icon, title, description }) => (
                            <Box
                                key={title}
                                pt="lg"
                                style={{
                                    borderTop: "1px solid var(--landing-border)",
                                }}
                            >
                                <Icon size={21} stroke={1.5} color="#668b5b" />
                                <Title
                                    order={3}
                                    c={ink}
                                    fz={21}
                                    mt="md"
                                    style={{ letterSpacing: tracking("-.045em") }}
                                >
                                    {title}
                                </Title>
                                <Text c={muted} size="sm" lh={1.75} mt="sm">
                                    {description}
                                </Text>
                            </Box>
                        ))}
                    </SimpleGrid>
                </Container>

                <Box
                    id="how-it-works"
                    py={{ base: 76, md: 106 }}
                    style={{ background: "var(--landing-deep)", color: "#fff" }}
                >
                    <Container size="xl">
                        <Grid my={60} align="center">
                            <Grid.Col span={{ base: 12, md: 5 }}>
                                <Text size="sm" fw={650} c={green}>
                                    {t("landing.howItWorks2")}
                                </Text>
                                <Title
                                    order={2}
                                    fz="clamp(2.3rem, 4.4vw, 4rem)"
                                    lh={headingLineHeight(1.05)}
                                    mt="md"
                                    c="#fff"
                                    style={{ letterSpacing: tracking("-.065em") }}
                                >
                                    {t("landing.fromUploadToSigned")}
                                </Title>
                                <Text c="rgba(255,255,255,.65)" lh={1.8} mt="lg" maw={430}>
                                    {t("landing.eachWorkflowMovesIn")}
                                </Text>
                                <DemoButton
                                    href={demoUrl}
                                    label={t("landing.exploreTheDemo")}
                                    mt="xl"
                                    color="lime"
                                    c={fixedInk}
                                    radius="xl"
                                    rightSection={<IconArrowUpRight size={17} />}
                                />
                            </Grid.Col>
                            <Grid.Col span={{ base: 12, md: 7 }}>
                                <Stack gap={0}>
                                    {processSteps.map(
                                        ({ number, title, description, icon: Icon }, index) => (
                                            <Group
                                                key={number}
                                                align="flex-start"
                                                gap="lg"
                                                py="lg"
                                                style={{
                                                    borderBottom: "1px solid rgba(255,255,255,.13)",
                                                }}
                                            >
                                                <Text c={green} fw={700} size="sm" pt={5}>
                                                    {number}
                                                </Text>
                                                <ThemeIcon
                                                    size={42}
                                                    radius="md"
                                                    color="gray"
                                                    variant="light"
                                                    style={{
                                                        background: "rgba(255,255,255,.09)",
                                                        color: "#dcebd5",
                                                    }}
                                                >
                                                    <Icon size={20} stroke={1.5} />
                                                </ThemeIcon>
                                                <Box style={{ flex: 1 }}>
                                                    <Text fw={650} c="#fff">
                                                        {title}
                                                    </Text>
                                                    <Text
                                                        size="sm"
                                                        c="rgba(255,255,255,.58)"
                                                        mt={4}
                                                    >
                                                        {description}
                                                    </Text>
                                                </Box>
                                                {index === 3 && (
                                                    <ThemeIcon
                                                        color="lime"
                                                        variant="light"
                                                        radius="xl"
                                                    >
                                                        <IconCheck size={16} />
                                                    </ThemeIcon>
                                                )}
                                            </Group>
                                        ),
                                    )}
                                </Stack>
                            </Grid.Col>
                        </Grid>
                    </Container>
                </Box>

                <Tour />

                <Container size="xl" py={{ base: 76, md: 112 }} id="trust">
                    <Grid mb={50} align="end">
                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <Text size="sm" fw={650} c="#668b5b">
                                {t("landing.builtForTrust")}
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={headingLineHeight(1.08)}
                                mt="md"
                                style={{ letterSpacing: tracking("-.065em") }}
                            >
                                {t("landing.aRecordThatHolds")}
                            </Title>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text c={muted} lh={1.7} maw={430} ml="auto">
                                {t("landing.anApprovalIsOnly")}
                            </Text>
                        </Grid.Col>
                    </Grid>

                    <SimpleGrid cols={{ base: 1, sm: 2, md: 3 }} spacing="lg">
                        {trustPoints.map(({ icon: Icon, title, description }) => (
                            <Paper
                                key={title}
                                p="lg"
                                radius="lg"
                                bg="var(--landing-card)"
                                style={{ border: "1px solid var(--landing-border)" }}
                            >
                                <ThemeIcon
                                    size={40}
                                    radius="md"
                                    variant="light"
                                    color="green"
                                    mb="md"
                                >
                                    <Icon size={20} stroke={1.6} />
                                </ThemeIcon>
                                <Text
                                    fw={650}
                                    c={ink}
                                    style={{ letterSpacing: tracking("-.02em") }}
                                >
                                    {title}
                                </Text>
                                <Text c={muted} size="sm" lh={1.7} mt={6}>
                                    {description}
                                </Text>
                            </Paper>
                        ))}
                    </SimpleGrid>
                </Container>

                <Container size="xl" pb={{ base: 76, md: 112 }} id="deployment">
                    <Grid mb={50} align="end">
                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <Text size="sm" fw={650} c="#668b5b">
                                {t("landing.hosting")}
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={headingLineHeight(1.08)}
                                mt="md"
                                style={{ letterSpacing: tracking("-.065em") }}
                            >
                                {t("landing.useOurSharedInstance")}
                            </Title>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text c={muted} lh={1.7} maw={430} ml="auto">
                                {t("landing.paperlessIsHostedAnd")}
                            </Text>
                        </Grid.Col>
                    </Grid>

                    <SimpleGrid
                        cols={{ base: 1, sm: 3 }}
                        spacing={{ base: "md", md: 30 }}
                        pt="lg"
                        style={{ borderTop: "1px solid var(--landing-border)" }}
                    >
                        {hostingPoints.map((point) => (
                            <Group key={point} gap="sm" wrap="nowrap" align="flex-start">
                                <ThemeIcon size={22} radius="xl" color="green" variant="light">
                                    <IconCheck size={13} />
                                </ThemeIcon>
                                <Text c={ink} lh={1.6}>
                                    {point}
                                </Text>
                            </Group>
                        ))}
                    </SimpleGrid>
                    <Text c={muted} mt={40}>
                        {t("landing.haveSpecificRequirements")}{" "}
                        {contactEmail ? (
                            <Anchor href={`mailto:${contactEmail}`} c={ink} fw={650}>
                                {t("landing.contactUsToDiscuss")}
                            </Anchor>
                        ) : (
                            t("landing.contactUsToDiscuss")
                        )}
                    </Text>
                </Container>

                {plans.length > 0 && <Pricing plans={plans} tax={tax} />}

                <Box
                    id="organizations"
                    py={{ base: 76, md: 108 }}
                    style={{ background: "var(--landing-section)" }}
                >
                    <Container size="xl">
                        <Grid align="center" mx={{ base: "xl", md: 80 }}>
                            <Grid.Col span={{ base: 12, md: 5 }}>
                                <Text size="sm" fw={650} c="#668b5b">
                                    {t("landing.forOrganizations2")}
                                </Text>
                                <Title
                                    order={2}
                                    c={ink}
                                    fz="clamp(2.2rem, 4vw, 3.5rem)"
                                    lh={headingLineHeight(1.08)}
                                    mt="md"
                                    style={{ letterSpacing: tracking("-.065em") }}
                                >
                                    {registrationOpen
                                        ? t("landing.startOnYourOwn")
                                        : t("landing.setUpAroundYour")}
                                </Title>
                            </Grid.Col>
                            <Grid.Col span={{ base: 12, md: 7 }}>
                                <Text c={muted} fz={{ base: "md", md: "lg" }} lh={1.8} maw={650}>
                                    {registrationOpen
                                        ? t("landing.createYourOrganizationIn")
                                        : t("landing.paperlessIsIntroducedOne")}
                                </Text>
                                {contactEmail ? (
                                    <Group mt="lg" gap="md">
                                        <Button
                                            component="a"
                                            href={`mailto:${contactEmail}`}
                                            radius="xl"
                                            style={solidButton}
                                            leftSection={<IconMail size={17} />}
                                        >
                                            {t("landing.contactUs")}
                                        </Button>
                                        <Text size="sm" c={muted}>
                                            {contactEmail}
                                        </Text>
                                    </Group>
                                ) : (
                                    !registrationOpen && (
                                        <Text c={ink} fw={650} mt="lg">
                                            {t("landing.interestedInPaperlessTry")}
                                        </Text>
                                    )
                                )}
                            </Grid.Col>
                        </Grid>
                    </Container>
                </Box>

                <Container size="xl" py={{ base: 76, md: 112 }} id="faq">
                    <Grid gap={{ base: "xl", md: 60 }}>
                        <Grid.Col span={{ base: 12, md: 4 }}>
                            <Text size="sm" fw={650} c="#668b5b">
                                {t("landing.questions")}
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.5rem)"
                                lh={headingLineHeight(1.08)}
                                mt="md"
                                style={{ letterSpacing: tracking("-.065em") }}
                            >
                                {t("landing.whatYouCanDo")}
                            </Title>
                            <Text c={muted} lh={1.7} mt="md">
                                {t("landing.theQuestionsOrganizationsAsk")}
                            </Text>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 8 }}>
                            <Accordion
                                variant="separated"
                                radius="lg"
                                chevronPosition="right"
                                styles={{
                                    item: {
                                        background: "var(--landing-card)",
                                        border: "1px solid var(--landing-border)",
                                    },
                                    control: { color: ink },
                                    label: { fontWeight: 650, letterSpacing: tracking("-.01em") },
                                    content: { color: muted, lineHeight: 1.75 },
                                }}
                            >
                                {faqs.map(({ question, answer }) => (
                                    <Accordion.Item key={question} value={question}>
                                        <Accordion.Control>{question}</Accordion.Control>
                                        <Accordion.Panel>
                                            <Text size="sm" c={muted} lh={1.75}>
                                                {answer}
                                            </Text>
                                        </Accordion.Panel>
                                    </Accordion.Item>
                                ))}
                            </Accordion>
                        </Grid.Col>
                    </Grid>
                </Container>

                <Container size="xl" pb={90}>
                    <Paper
                        radius="xl"
                        p={{ base: "xl", md: 54 }}
                        style={{
                            background: green,
                            color: fixedInk,
                            overflow: "hidden",
                            position: "relative",
                        }}
                    >
                        <Box
                            pos="absolute"
                            right={-35}
                            top={-100}
                            w={300}
                            h={300}
                            style={{
                                border: "1px solid rgba(24,35,31,.13)",
                                borderRadius: "50%",
                            }}
                        />
                        <Box
                            pos="absolute"
                            right={25}
                            top={-55}
                            w={220}
                            h={220}
                            style={{
                                border: "1px solid rgba(24,35,31,.13)",
                                borderRadius: "50%",
                            }}
                        />
                        <Box pos="relative">
                            <Text size="sm" fw={650} c={fixedInk}>
                                {t("landing.takeACloserLook")}
                            </Text>
                            <Title
                                order={2}
                                c={fixedInk}
                                fz="clamp(2.2rem, 4.4vw, 4rem)"
                                lh={headingLineHeight(1.05)}
                                mt="md"
                                maw={650}
                                style={{ letterSpacing: tracking("-.065em") }}
                            >
                                {t("landing.seeWhatAClearer")}
                            </Title>
                            <Group mt="xl">
                                {registrationOpen && (
                                    <RegisterButton
                                        size="lg"
                                        radius="xl"
                                        style={onGreenButton}
                                        rightSection={<IconArrowRight size={18} />}
                                    />
                                )}
                                <DemoButton
                                    href={demoUrl}
                                    size="lg"
                                    radius="xl"
                                    variant={registrationOpen ? "outline" : "filled"}
                                    style={registrationOpen ? onGreenOutlineButton : onGreenButton}
                                    rightSection={<IconArrowUpRight size={18} />}
                                />
                                {contactEmail && (
                                    <Text size="sm" c="rgba(24,35,31,.75)">
                                        <Trans
                                            t={t}
                                            i18nKey="landing.forHelpSettingUp"
                                            components={{
                                                link: (
                                                    <Anchor
                                                        href={`mailto:${contactEmail}`}
                                                        c={fixedInk}
                                                        fw={700}
                                                    />
                                                ),
                                            }}
                                        />
                                    </Text>
                                )}
                            </Group>
                        </Box>
                    </Paper>
                </Container>

                <Box py="xl" style={{ borderTop: "1px solid var(--landing-border)" }}>
                    <Container size="xl">
                        <Group justify="space-between" gap="md">
                            <Wordmark />
                            <Anchor
                                component={Link}
                                size="xs"
                                href={url.GET("/verify")}
                                preserveScroll
                                preserveState
                                c={muted}
                            >
                                {t("landing.checkASignedPdf")}
                            </Anchor>
                            <LegalLinks c={muted} />
                            {contactEmail && (
                                <Anchor size="xs" href={`mailto:${contactEmail}`} c={muted}>
                                    {contactEmail}
                                </Anchor>
                            )}
                            <Text size="xs" c={muted}>
                                © {new Date().getFullYear()} Paperless
                            </Text>
                        </Group>
                    </Container>
                </Box>
            </Box>
            {/* `/verify` and `/register` on this domain open over the page, which closing goes back to. */}
            <VerifyShutters opened={verifying} onClose={close} />
            <RegisterShutters step={registering ?? null} onClose={close} />
        </>
    );
}
