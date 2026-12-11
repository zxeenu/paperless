import { Head, Link } from "@inertiajs/react";
import {
    Accordion,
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
    SimpleGrid,
    Stack,
    Text,
    ThemeIcon,
    Title,
    UnstyledButton,
    useComputedColorScheme,
} from "@mantine/core";
import { useDisclosure } from "@mantine/hooks";
import {
    IconArrowDownRight,
    IconArrowRight,
    IconArrowUpRight,
    IconBell,
    IconBuildingFactory2,
    IconBuildingSkyscraper,
    IconCheck,
    IconCloud,
    IconFileCertificate,
    IconFileText,
    IconFingerprint,
    IconGitBranch,
    IconHistory,
    IconLock,
    IconMail,
    IconServer2,
    IconShieldCheck,
    IconSignature,
    IconUserShare,
    IconUsers,
    IconX,
} from "@tabler/icons-react";
import { type CSSProperties, type MouseEvent, useState } from "react";
import { flushSync } from "react-dom";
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
import type { components } from "@/types/api";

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
        title: "Upload the document",
        description: "Each PDF is validated and fingerprinted the moment it arrives.",
        icon: IconFileText,
    },
    {
        number: "02",
        title: "Set the approval path",
        description: "Choose who signs, in which order, and where each signature goes.",
        icon: IconUsers,
    },
    {
        number: "03",
        title: "Review and sign",
        description: "Each signatory is notified as soon as it is their turn.",
        icon: IconSignature,
    },
    {
        number: "04",
        title: "Keep the signed copy",
        description: "Signatures are stamped in and a full audit trail is attached.",
        icon: IconHistory,
    },
];

const tour: { image: string; title: string; description: string }[] = [
    {
        image: "/images/2-signature-placement.jpg",
        title: "Place the signature boxes",
        description: "Assign each signatory and mark exactly where they sign on the page.",
    },
    {
        image: "/images/6-review.jpg",
        title: "Review and sign",
        description:
            "When their turn comes, each signatory reads the document and signs it in one step.",
    },
    {
        image: "/images/7-approvals-signed.jpg",
        title: "Download the signed copy",
        description:
            "The signed PDF, the untouched original and the full history stay together with the workflow.",
    },
];

/**
 * A screenshot in a soft frame, so it reads as a picture of the app rather than the page. Clicking
 * it opens it full screen, fitted to the window; clicking again shows it at full size to read.
 */
function Screenshot({ src, alt }: { src: string; alt: string }) {
    const [opened, { open, close }] = useDisclosure(false);
    const [zoomed, setZoomed] = useState(false);

    // Zooms in on the spot that was clicked, rather than the top left corner.
    const toggleZoom = (event: MouseEvent<HTMLImageElement>) => {
        if (zoomed) return setZoomed(false);

        const image = event.currentTarget;
        const bounds = image.getBoundingClientRect();
        const x = (event.clientX - bounds.left) / bounds.width;
        const y = (event.clientY - bounds.top) / bounds.height;
        flushSync(() => setZoomed(true));

        const viewport = image.parentElement;
        viewport?.scrollTo(
            x * image.offsetWidth - viewport.clientWidth / 2,
            y * image.offsetHeight - viewport.clientHeight / 2,
        );
    };

    return (
        <>
            <UnstyledButton
                onClick={open}
                aria-label={`Enlarge: ${alt}`}
                display="block"
                w="100%"
                style={{ cursor: "zoom-in" }}
            >
                <Box
                    component="img"
                    src={src}
                    alt={alt}
                    loading="lazy"
                    w="100%"
                    display="block"
                    style={{
                        borderRadius: 12,
                        border: "1px solid var(--landing-border)",
                        boxShadow: "0 18px 50px rgba(24, 35, 31, .12)",
                        background: "#fff",
                    }}
                />
            </UnstyledButton>

            <Modal
                opened={opened}
                onClose={close}
                onExitTransitionEnd={() => setZoomed(false)}
                title={alt}
                fullScreen
                styles={{
                    body: {
                        display: "flex",
                        height: "calc(100dvh - 60px)",
                        overflow: "auto",
                        padding: 0,
                    },
                }}
            >
                <Box
                    component="img"
                    src={src}
                    alt={alt}
                    onClick={toggleZoom}
                    m="auto"
                    display="block"
                    style={
                        zoomed
                            ? { cursor: "zoom-out", maxWidth: "none" }
                            : {
                                  cursor: "zoom-in",
                                  maxWidth: "100%",
                                  maxHeight: "100%",
                                  objectFit: "contain",
                              }
                    }
                />
            </Modal>
        </>
    );
}

const features = [
    {
        icon: IconFileText,
        number: "01",
        title: "Documents, checked on arrival",
        description:
            "PDFs go straight to secure storage, where each one is checked to be a valid, unlocked file within your size limit and fingerprinted with SHA-256.",
    },
    {
        icon: IconGitBranch,
        number: "02",
        title: "Approvals with a clear path",
        description:
            "Arrange signatories into sequential levels. Each level opens only when the one before it is complete, so it is always clear who is next.",
    },
    {
        icon: IconFileCertificate,
        number: "03",
        title: "A signed copy you can trust",
        description:
            "Once everyone has approved, each signature is stamped where it was placed and an audit trail is added to the end of the PDF. The original is never modified.",
    },
    {
        icon: IconBell,
        number: "04",
        title: "Notified at the right moment",
        description:
            "In the app and by email. Each organization decides which notifications are required, and members choose the rest.",
    },
];

/** What Paperless is for: approvals among an organization's own members. */
const fitFor = [
    "Internal PDF approvals: policies, purchases, payments, sign-offs",
    "Ordered approval levels, with every decision on record",
    "Accountability inside your organization: roles, permissions, who signed when",
    "An audit trail you host yourself, attached to every signed copy",
];

/** What it doesn't do today, so nobody adopts it for the wrong job. */
const notFor = [
    "Sending documents to people outside your organization to sign",
    "Certificate-based digital signatures that PDF readers verify",
    "Advanced or qualified electronic signatures (eIDAS)",
    "A public signing network or signer identity checks",
];

const trustPoints: { icon: typeof IconFileText; title: string; description: string }[] = [
    {
        icon: IconFingerprint,
        title: "Fingerprinted files",
        description:
            "Every document and signature is hashed. If anything changes after approval, no signed copy is produced.",
    },
    {
        icon: IconHistory,
        title: "An audit trail in the PDF",
        description:
            "Who approved, when, and from which account is part of the signed copy itself, not only a record in the app.",
    },
    {
        icon: IconBuildingSkyscraper,
        title: "Organizations kept separate",
        description:
            "Each organization has its own address, members, documents and workflows, isolated from every other.",
    },
    {
        icon: IconShieldCheck,
        title: "Roles and permissions",
        description:
            "Each organization defines its own roles and permissions, and its administrators can never be locked out.",
    },
    {
        icon: IconUserShare,
        title: "Transparent support access",
        description:
            "When support acts on a member's behalf, every action is logged and named in the audit trail.",
    },
    {
        icon: IconLock,
        title: "No changes mid-process",
        description:
            "A workflow cannot be edited once it is running, and cannot be reopened once it is finished.",
    },
];

/** Where Paperless can run: the same application in each. */
const deployments: {
    icon: typeof IconFileText;
    title: string;
    summary: string;
    points: string[];
}[] = [
    {
        icon: IconCloud,
        title: "Shared instance",
        summary: "Start quickly on our hosted Paperless.",
        points: [
            "Your organization on its own address",
            "Its documents, members and workflows kept separate from every other",
            "Updates, monitoring and backups run by us",
        ],
    },
    {
        icon: IconServer2,
        title: "Dedicated instance",
        summary: "A Paperless of your own, hosted by us.",
        points: [
            "Its own database, storage and address",
            "Nothing shared with other organizations",
            "Updates, monitoring and backups run by us",
        ],
    },
    {
        icon: IconBuildingFactory2,
        title: "On premises",
        summary: "Run it on your own servers or private cloud.",
        points: [
            "Documents never leave your network",
            "Fits your own infrastructure, access and backup rules",
            "Set up with our help, run by your team",
        ],
    },
];

const faqs: { question: string; answer: string }[] = [
    {
        question: "Where does Paperless run?",
        answer: "Wherever suits you. Use our shared instance, where your organization gets its own address and is kept separate from every other. Choose a dedicated instance, a Paperless of your own with its own database and storage, which we host and look after. Or run it on premises, on your own servers or private cloud, so documents never leave your network. It's the same Paperless in each, and you can move between them later.",
    },
    {
        question: "Can I take a workflow back after sending it?",
        answer: "Yes. While a workflow is still waiting for signatures, its creator can recall it from the approvals page, giving a reason. Every signatory is told, levels that hadn't started are skipped, and approvals already given stay in the history.",
    },
    {
        question: "Can our organization require approval before a recall?",
        answer: "Yes. An administrator can require approval for everyone's recalls or only for selected members. A recall then waits, with signing paused, until someone allowed to decide recall requests approves or refuses it. If it's refused, the workflow carries on where it was. The requester can withdraw the request at any time, but can never approve their own.",
    },
    {
        question: "Can we choose which notifications people get?",
        answer: "Yes, for each kind of notification and for in-app and email separately. Platform defaults apply first. Your organization can switch a notification on or off for its members and decide whether they may change it. Members then choose for themselves wherever they're allowed. Administrators can see every notification that was sent or skipped, and why.",
    },
    {
        question: "What happens when someone rejects a document?",
        answer: "The workflow stops at that level and later levels are skipped. The person who started it is told who rejected it and why. They can fix the document and start a new workflow on it.",
    },
    {
        question: "Can I fix a mistake before anyone is asked to sign?",
        answer: "Yes. Until it's started, a workflow is a draft. You can change its name, levels and signatories, move signature boxes, or discard it and start again. Once it's running, it can't be edited, only recalled.",
    },
    {
        question: "How do signatures work?",
        answer: "Each member draws their signature once, or uploads it as a PNG, and it's kept with their account. When they approve, it's placed in the boxes the requester marked. After the final approval, Paperless makes a signed copy with every signature stamped in and an audit trail appended.",
    },
    {
        question: "Are these digital signatures?",
        answer: "No. Paperless currently supports electronic signature workflows only: your saved signature is stamped into the PDF, backed by an audit trail and SHA-256 fingerprints. They aren't digital signatures, as the PDF carries no certificate-based signature, and they aren't advanced or qualified electronic signatures, which need verified signer identity and signing keys. Check that a simple electronic signature is enough for your documents.",
    },
    {
        question: "How can someone check a signed copy hasn't been altered?",
        answer: "Paperless records the SHA-256 fingerprint of the original when the workflow starts and checks it again before making the signed copy. Both fingerprints are shown with the documents and in the signed copy's audit trail, so anyone can compare a file against them.",
    },
    {
        question: "Who can see our documents?",
        answer: "Each organization works on its own address and sees only its own documents. Within an organization, members see what they uploaded and the workflows they're part of. Wider access, such as seeing every workflow, comes from roles and permissions your administrators give.",
    },
];

function ProductPreview() {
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
                        ACME / WORKSPACE
                    </Text>
                    <Box w={42} />
                </Group>

                <Box
                    p={{ base: "md", sm: "xl" }}
                    style={{ background: "var(--landing-card)", color: ink }}
                >
                    <Group justify="space-between" mb="xl">
                        <Box>
                            <Text size="xs" c={muted} fw={700} tt="uppercase" lts={1}>
                                Tuesday, 08 December
                            </Text>
                            <Title order={3} c={ink} mt={5} style={{ letterSpacing: "-.04em" }}>
                                Good morning, Alex.
                            </Title>
                        </Box>
                        <Badge color="green" variant="light" radius="xl">
                            Workspace
                        </Badge>
                    </Group>

                    <SimpleGrid cols={3} spacing="sm" mb="lg">
                        {[
                            ["04", "Needs you"],
                            ["12", "In progress"],
                            ["28", "Completed"],
                        ].map(([value, label]) => (
                            <Paper
                                key={label}
                                p="sm"
                                radius="md"
                                withBorder
                                bg="var(--landing-card-inner)"
                                style={{ borderColor: "var(--landing-border)" }}
                            >
                                <Text fw={750} fz={25} c={ink} style={{ letterSpacing: "-.05em" }}>
                                    {value}
                                </Text>
                                <Text size="xs" c={muted}>
                                    {label}
                                </Text>
                            </Paper>
                        ))}
                    </SimpleGrid>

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
                                Waiting for your review
                            </Text>
                            <Text size="xs" c={muted}>
                                View all
                            </Text>
                        </Group>
                        {[
                            ["Supplier agreement.pdf", "Requested by Morgan Lee", "Review"],
                            ["Q4 budget approval.pdf", "Requested by Jamie Chen", "Review"],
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
                                    Review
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
                                Contract renewal
                            </Text>
                            <Badge color="blue" variant="light">
                                In progress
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
                                2 of 4 approvals complete
                            </Text>
                            <Text size="xs" c={muted}>
                                Level 3 next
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
                                        Lease renewal-signed.pdf
                                    </Text>
                                    <Text size="xs" c={muted} ff="monospace" lineClamp={1}>
                                        sha256 9f86d081…0f00a08
                                    </Text>
                                </Box>
                            </Group>
                            <Badge color="teal" variant="light">
                                Signed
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
                            Your signature is needed
                        </Text>
                        <Text size="xs" c={muted}>
                            Morgan asked you to sign “Supplier agreement.pdf”
                        </Text>
                    </Box>
                </Group>
            </Paper>
        </Box>
    );
}

/** A link to the demo, which may be on another host, so it's a plain link rather than Inertia's. */
function DemoButton({
    href,
    label = "Try the demo",
    ...props
}: { href: string; label?: string } & ButtonProps) {
    return (
        <Button component="a" href={href} {...props}>
            {label}
        </Button>
    );
}

/** Starts the sign-up, shown only while the platform takes them. */
function RegisterButton({
    label = "Create your organization",
    ...props
}: { label?: string } & ButtonProps) {
    return (
        <Button component={Link} href="/register" {...props}>
            {label}
        </Button>
    );
}

export default function Landing({
    contact_email: contactEmail,
    demo_url: demoUrl,
    registration_open: registrationOpen,
}: PageProps) {
    const computedColorScheme = useComputedColorScheme("light", { getInitialValueInEffect: false });
    const isDark = computedColorScheme === "dark";

    return (
        <>
            <Head title="Internal PDF approvals">
                <meta
                    name="description"
                    content="Paperless replaces expensive enterprise e-sign tooling for internal PDF approvals: organizational workflows, accountability and an audit trail you control. Use our shared instance, a dedicated instance, or run it on your own servers."
                />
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
                    <Group h={82} justify="space-between">
                        <Wordmark />
                        <Group gap="xl" visibleFrom="sm">
                            <Anchor href="#platform" c={muted} size="sm" fw={600}>
                                Platform
                            </Anchor>
                            <Anchor href="#how-it-works" c={muted} size="sm" fw={600}>
                                How it works
                            </Anchor>
                            <Anchor href="#tour" c={muted} size="sm" fw={600}>
                                Tour
                            </Anchor>
                            <Anchor href="#trust" c={muted} size="sm" fw={600}>
                                Trust
                            </Anchor>
                            <Anchor href="#deployment" c={muted} size="sm" fw={600}>
                                Deployment
                            </Anchor>
                            <Anchor href="#organizations" c={muted} size="sm" fw={600}>
                                For organizations
                            </Anchor>
                            <Anchor href="#faq" c={muted} size="sm" fw={600}>
                                FAQ
                            </Anchor>
                        </Group>
                        <Group gap="sm">
                            <Button
                                component={Link}
                                href="/login"
                                variant="subtle"
                                radius="xl"
                                visibleFrom="xs"
                                style={ghostButton}
                            >
                                Sign in
                            </Button>
                            {registrationOpen ? (
                                <RegisterButton
                                    label="Get started"
                                    radius="xl"
                                    style={solidButton}
                                    rightSection={<IconArrowRight size={16} />}
                                />
                            ) : (
                                <DemoButton
                                    href={demoUrl}
                                    radius="xl"
                                    style={solidButton}
                                    rightSection={<IconArrowUpRight size={16} />}
                                />
                            )}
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
                                c={ink}
                                leftSection={
                                    <Box w={7} h={7} bg="#78a96a" style={{ borderRadius: 99 }} />
                                }
                            >
                                INTERNAL PDF APPROVALS
                            </Badge>
                            <Title
                                order={1}
                                mt="xl"
                                c={ink}
                                fz="clamp(3.2rem, 6.4vw, 5.7rem)"
                                lh={0.99}
                                fw={650}
                                style={{ letterSpacing: "-.075em" }}
                            >
                                Documents.
                                <br />
                                <Text
                                    span
                                    inherit
                                    c="#668b5b"
                                    style={{
                                        fontFamily: "var(--font-serif)",
                                        fontWeight: 400,
                                        fontStyle: "italic",
                                    }}
                                >
                                    Workflows.
                                </Text>
                                <br />
                                Accountability.
                            </Title>
                            <Text
                                c={muted}
                                fz={{ base: "md", md: "lg" }}
                                lh={1.7}
                                mt="xl"
                                maw={470}
                            >
                                Paperless replaces expensive enterprise e-sign tooling for internal
                                PDF approvals, when you need organizational workflows,
                                accountability and an audit trail you control more than a public
                                signing network. Hosted by us, or on your own servers.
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
                                            Explore the platform
                                        </Button>
                                    </>
                                )}
                            </Group>
                            {registrationOpen && (
                                <Text size="sm" c={muted} mt="md">
                                    Free to try. Your organization gets its own secure address in
                                    under a minute.
                                </Text>
                            )}
                            <Group mt={36} gap="xs">
                                <ThemeIcon size={22} radius="xl" color="green" variant="light">
                                    <IconLock size={13} />
                                </ThemeIcon>
                                <Text size="xs" c={muted}>
                                    Every signed copy includes a full audit trail and the original's
                                    SHA-256
                                </Text>
                            </Group>
                        </Grid.Col>

                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <ProductPreview />
                        </Grid.Col>
                    </Grid>
                </Container>

                <Box
                    py="lg"
                    style={{
                        borderTop: "1px solid var(--landing-border)",
                        borderBottom: "1px solid var(--landing-border)",
                        background: "var(--landing-soft)",
                    }}
                >
                    <Container size="xl">
                        <Group justify="space-between" gap="lg">
                            <Text size="xs" fw={700} tt="uppercase" lts={1.4} c={muted}>
                                One connected process
                            </Text>
                            {[
                                ["01", "Upload"],
                                ["02", "Route"],
                                ["03", "Sign"],
                                ["04", "Record"],
                            ].map(([number, label]) => (
                                <Group key={number} gap="xs">
                                    <Text size="xs" c="#8a958d" fw={700}>
                                        {number}
                                    </Text>
                                    <Text size="sm" fw={650} c={ink}>
                                        {label}
                                    </Text>
                                </Group>
                            ))}
                        </Group>
                    </Container>
                </Box>

                <Container size="xl" pt={{ base: 76, md: 112 }} id="fit">
                    <Grid align="start">
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                                WHO IT'S FOR
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={1.08}
                                mt="md"
                                style={{ letterSpacing: "-.065em" }}
                            >
                                Approvals inside your organization.
                            </Title>
                            <Text c={muted} lh={1.7} mt="lg" maw={470}>
                                Enterprise e-sign tools are priced for contracts sent to strangers.
                                Most approvals never leave the building: a policy, a purchase, a
                                payment, signed off by the people who work there. Paperless is built
                                for exactly that, and runs where you need it.
                            </Text>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <SimpleGrid cols={{ base: 1, sm: 2 }} spacing="xl">
                                <Box>
                                    <Text fw={700} c={ink} mb="sm">
                                        A good fit when you need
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
                                        Not built for, yet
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
                            <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                                THE PLATFORM
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={1.08}
                                mt="md"
                                style={{ letterSpacing: "-.065em" }}
                            >
                                Less chasing.
                                <br />A clear view of where everything stands.
                            </Title>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text c={muted} lh={1.7} maw={430} ml="auto">
                                Every document has a home, every approval a defined path, and every
                                decision a record you can return to.
                            </Text>
                        </Grid.Col>
                    </Grid>

                    <SimpleGrid cols={{ base: 1, sm: 2, md: 4 }} spacing={{ base: "xl", md: 30 }}>
                        {features.map(({ icon: Icon, number, title, description }) => (
                            <Box
                                key={number}
                                pt="lg"
                                style={{
                                    borderTop: "1px solid var(--landing-border)",
                                }}
                            >
                                <Group justify="space-between" align="center" mb="xl">
                                    <Text size="xs" fw={750} c="#8a958d" lts={1}>
                                        {number}
                                    </Text>
                                    <Icon size={21} stroke={1.5} color="#668b5b" />
                                </Group>
                                <Title
                                    order={3}
                                    c={ink}
                                    fz={21}
                                    style={{ letterSpacing: "-.045em" }}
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
                                <Text size="xs" fw={750} tt="uppercase" lts={1.5} c={green}>
                                    HOW IT WORKS
                                </Text>
                                <Title
                                    order={2}
                                    fz="clamp(2.3rem, 4.4vw, 4rem)"
                                    lh={1.05}
                                    mt="md"
                                    c="#fff"
                                    style={{ letterSpacing: "-.065em" }}
                                >
                                    From upload to signed copy.
                                </Title>
                                <Text c="rgba(255,255,255,.65)" lh={1.8} mt="lg" maw={430}>
                                    Each workflow moves in a sequence everyone can follow.
                                    Signatories are told when it is their turn, and whoever started
                                    the workflow can see exactly where it stands.
                                </Text>
                                <DemoButton
                                    href={demoUrl}
                                    label="Explore the demo"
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

                <Container size="xl" pt={{ base: 76, md: 112 }} id="tour">
                    <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                        SEE IT IN ACTION
                    </Text>
                    <Title
                        order={2}
                        c={ink}
                        fz="clamp(2.2rem, 4vw, 3.7rem)"
                        lh={1.08}
                        mt="md"
                        maw={720}
                        style={{ letterSpacing: "-.065em" }}
                    >
                        One agreement, from start to finish.
                    </Title>

                    <Text c={muted} lh={1.7} mt="md">
                        Select any screenshot to see it full size.
                    </Text>

                    <SimpleGrid cols={{ base: 1, md: 3 }} spacing="xl" mt={40}>
                        {tour.map(({ image, title, description }, index) => (
                            <Stack key={title} gap="md">
                                <Screenshot src={image} alt={title} />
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
                            <Title order={3} c={ink} style={{ letterSpacing: "-.04em" }}>
                                The signed copy
                            </Title>
                            <Text c={muted} lh={1.7} mt="sm">
                                Each signature is stamped into the box it was assigned, and an audit
                                trail is added at the end: who signed, when, and the SHA-256 of the
                                original and of every signature. The original file is never
                                modified.
                            </Text>
                        </Grid.Col>
                        <Grid.Col span={{ base: 6, md: 4 }}>
                            <Screenshot
                                src="/images/8-signed-page.jpg"
                                alt="A signed page with both signatures stamped in"
                            />
                        </Grid.Col>
                        <Grid.Col span={{ base: 6, md: 4 }}>
                            <Screenshot
                                src="/images/9-audit-trail.jpg"
                                alt="The audit trail page added to the signed copy"
                            />
                        </Grid.Col>
                    </Grid>
                </Container>

                <Container size="xl" py={{ base: 76, md: 112 }} id="trust">
                    <Grid mb={50} align="end">
                        <Grid.Col span={{ base: 12, md: 7 }}>
                            <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                                BUILT FOR TRUST
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={1.08}
                                mt="md"
                                style={{ letterSpacing: "-.065em" }}
                            >
                                A record that holds up.
                            </Title>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text c={muted} lh={1.7} maw={430} ml="auto">
                                An approval is only as good as the evidence behind it. Paperless
                                keeps that evidence with the document.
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
                                <Text fw={650} c={ink} style={{ letterSpacing: "-.02em" }}>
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
                            <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                                DEPLOYMENT
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.7rem)"
                                lh={1.08}
                                mt="md"
                                style={{ letterSpacing: "-.065em" }}
                            >
                                Run it where your documents belong.
                            </Title>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text c={muted} lh={1.7} maw={430} ml="auto">
                                The same Paperless in each. Start on one and move to another as your
                                needs change.
                            </Text>
                        </Grid.Col>
                    </Grid>

                    <SimpleGrid cols={{ base: 1, md: 3 }} spacing="lg">
                        {deployments.map(({ icon: Icon, title, summary, points }) => (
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
                                <Text fw={650} c={ink} fz="lg" style={{ letterSpacing: "-.02em" }}>
                                    {title}
                                </Text>
                                <Text c={muted} size="sm" lh={1.7} mt={6}>
                                    {summary}
                                </Text>
                                <Stack gap="xs" mt="md">
                                    {points.map((point) => (
                                        <Group
                                            key={point}
                                            gap="sm"
                                            wrap="nowrap"
                                            align="flex-start"
                                        >
                                            <ThemeIcon
                                                size={20}
                                                radius="xl"
                                                color="green"
                                                variant="light"
                                            >
                                                <IconCheck size={12} />
                                            </ThemeIcon>
                                            <Text size="sm" c={muted} lh={1.6}>
                                                {point}
                                            </Text>
                                        </Group>
                                    ))}
                                </Stack>
                            </Paper>
                        ))}
                    </SimpleGrid>
                </Container>

                <Box
                    id="organizations"
                    py={{ base: 76, md: 108 }}
                    style={{ background: "var(--landing-section)" }}
                >
                    <Container size="xl">
                        <Grid align="center" mx={{ base: "xl", md: 80 }}>
                            <Grid.Col span={{ base: 12, md: 5 }}>
                                <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                                    FOR ORGANIZATIONS
                                </Text>
                                <Title
                                    order={2}
                                    c={ink}
                                    fz="clamp(2.2rem, 4vw, 3.5rem)"
                                    lh={1.08}
                                    mt="md"
                                    style={{ letterSpacing: "-.065em" }}
                                >
                                    {registrationOpen
                                        ? "Start on your own, or with our help."
                                        : "Set up around your organization."}
                                </Title>
                            </Grid.Col>
                            <Grid.Col span={{ base: 12, md: 7 }}>
                                <Text c={muted} fz={{ base: "md", md: "lg" }} lh={1.8} maw={650}>
                                    {registrationOpen
                                        ? "Create your organization in a few minutes and invite your team. For a larger rollout, we can help map your people, roles and document processes before you go live."
                                        : "Paperless is introduced one organization at a time. We work with you to understand your people, roles and document processes, then agree the right setup together, on our shared instance, a dedicated one, or your own servers."}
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
                                            Contact us
                                        </Button>
                                        <Text size="sm" c={muted}>
                                            {contactEmail}
                                        </Text>
                                    </Group>
                                ) : (
                                    !registrationOpen && (
                                        <Text c={ink} fw={650} mt="lg">
                                            Interested in Paperless? Try the demo to see how it
                                            would work for your team.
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
                            <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                                QUESTIONS
                            </Text>
                            <Title
                                order={2}
                                c={ink}
                                fz="clamp(2.2rem, 4vw, 3.5rem)"
                                lh={1.08}
                                mt="md"
                                style={{ letterSpacing: "-.065em" }}
                            >
                                What you can do with it.
                            </Title>
                            <Text c={muted} lh={1.7} mt="md">
                                The questions organizations ask most before they start.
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
                                    label: { fontWeight: 650, letterSpacing: "-.01em" },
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
                            <Text size="xs" fw={750} tt="uppercase" lts={1.5} c={fixedInk}>
                                TAKE A CLOSER LOOK
                            </Text>
                            <Title
                                order={2}
                                c={fixedInk}
                                fz="clamp(2.2rem, 4.4vw, 4rem)"
                                lh={1.05}
                                mt="md"
                                maw={650}
                                style={{ letterSpacing: "-.065em" }}
                            >
                                See what a clearer document process looks like.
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
                                        For help setting up your organization,{" "}
                                        <Anchor
                                            href={`mailto:${contactEmail}`}
                                            c={fixedInk}
                                            fw={700}
                                        >
                                            contact us
                                        </Anchor>
                                        .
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
        </>
    );
}
