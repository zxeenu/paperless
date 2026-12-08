import { Head, Link } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Box,
    Button,
    type ButtonProps,
    Container,
    Grid,
    Group,
    Paper,
    SimpleGrid,
    Stack,
    Text,
    ThemeIcon,
    Title,
    useComputedColorScheme,
} from "@mantine/core";
import {
    IconArrowDownRight,
    IconArrowRight,
    IconArrowUpRight,
    IconBell,
    IconBuildingSkyscraper,
    IconCheck,
    IconFileCertificate,
    IconFileText,
    IconFingerprint,
    IconGitBranch,
    IconHistory,
    IconLock,
    IconMail,
    IconShieldCheck,
    IconSignature,
    IconUserShare,
    IconUsers,
} from "@tabler/icons-react";
import type { CSSProperties } from "react";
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
        description: "The PDF is checked and fingerprinted as it arrives.",
        icon: IconFileText,
    },
    {
        number: "02",
        title: "Set the approval path",
        description: "Choose the people and the order of review.",
        icon: IconUsers,
    },
    {
        number: "03",
        title: "Review and sign",
        description: "Signatories are notified when the workflow reaches their level.",
        icon: IconSignature,
    },
    {
        number: "04",
        title: "Keep the signed copy",
        description: "Signatures stamped in, audit trail appended, SHA-256 recorded.",
        icon: IconHistory,
    },
];

const tour: { image: string; title: string; description: string }[] = [
    {
        image: "/images/2-signature-placement.jpg",
        title: "Place the signature boxes",
        description: "Pick each signatory and put their boxes exactly where they sign.",
    },
    {
        image: "/images/6-review.jpg",
        title: "Review and sign",
        description: "When their level is reached, each signatory reads the document and signs.",
    },
    {
        image: "/images/7-approvals-signed.jpg",
        title: "Download the signed copy",
        description: "Every decision and the history stay with the workflow, beside both files.",
    },
];

/** A screenshot in a soft frame, so it reads as a picture of the app rather than the page. */
function Screenshot({ src, alt }: { src: string; alt: string }) {
    return (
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
    );
}

const features = [
    {
        icon: IconFileText,
        number: "01",
        title: "Documents, checked on arrival",
        description:
            "PDFs upload straight to secure storage. Each one is checked to be a real, unlocked PDF within your size limit, and fingerprinted with SHA-256.",
    },
    {
        icon: IconGitBranch,
        number: "02",
        title: "Approvals with a clear path",
        description:
            "Build sequential review levels and assign signatories. Each level opens only when the one before it is complete, so it's always clear who's next.",
    },
    {
        icon: IconFileCertificate,
        number: "03",
        title: "A signed copy you can trust",
        description:
            "Once everyone approves, signatures are stamped where they were placed, and an audit trail is added to the end of the PDF. The original stays untouched.",
    },
    {
        icon: IconBell,
        number: "04",
        title: "Told when it's your turn",
        description:
            "Notifications in the app and by email. Organisations decide which ones are mandatory, and people choose the rest.",
    },
];

const trustPoints: { icon: typeof IconFileText; title: string; description: string }[] = [
    {
        icon: IconFingerprint,
        title: "Fingerprinted files",
        description:
            "Every document and signature is hashed. If one changes after it was approved, no signed copy is made from it.",
    },
    {
        icon: IconHistory,
        title: "An audit trail in the PDF",
        description:
            "Who approved, when, and from which account travels with the signed copy itself, not only in the app.",
    },
    {
        icon: IconBuildingSkyscraper,
        title: "Organisations kept apart",
        description:
            "Each organisation has its own domain, members, documents and workflows, isolated from every other.",
    },
    {
        icon: IconShieldCheck,
        title: "Roles and permissions",
        description:
            "Organisations shape their own roles, while the Admin role can never be locked out.",
    },
    {
        icon: IconUserShare,
        title: "Support you can see",
        description:
            "When support acts as a member, every request is logged, and the audit trail says so.",
    },
    {
        icon: IconLock,
        title: "Nothing changes underneath",
        description:
            "Workflows follow strict rules: a running workflow can't be edited, and a finished one can't be reopened.",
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
            <Head title="Documents. Workflows. Accountability.">
                <meta
                    name="description"
                    content="A modern platform for managing documents and the processes around them."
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
                            <Anchor href="#organisations" c={muted} size="sm" fw={600}>
                                For organisations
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
                                DOCUMENT WORKFLOW, MADE CLEAR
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
                                A modern platform for managing documents and the processes around
                                them. Keep work organised, move workflows forward, and make
                                accountability part of the process.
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
                                    Free to try. Your organization gets its own address in under a
                                    minute.
                                </Text>
                            )}
                            <Group mt={36} gap="xs">
                                <ThemeIcon size={22} radius="xl" color="green" variant="light">
                                    <IconLock size={13} />
                                </ThemeIcon>
                                <Text size="xs" c={muted}>
                                    Every signed copy carries its own SHA-256 and audit trail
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
                                ["01", "Collect"],
                                ["02", "Review"],
                                ["03", "Approve"],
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
                                <br />
                                More knowing where things stand.
                            </Title>
                        </Grid.Col>
                        <Grid.Col span={{ base: 12, md: 5 }}>
                            <Text c={muted} lh={1.7} maw={430} ml="auto">
                                Every document has a place. Every approval has a path. Every
                                decision has a history you can return to.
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
                                    A BETTER WAY THROUGH
                                </Text>
                                <Title
                                    order={2}
                                    fz="clamp(2.3rem, 4.4vw, 4rem)"
                                    lh={1.05}
                                    mt="md"
                                    c="#fff"
                                    style={{ letterSpacing: "-.065em" }}
                                >
                                    From first upload to final decision.
                                </Title>
                                <Text c="rgba(255,255,255,.65)" lh={1.8} mt="lg" maw={430}>
                                    Move work forward in a sequence everyone can understand.
                                    Participants know when it is their turn, and the people
                                    coordinating the process can see what comes next.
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
                        One agreement, start to finish.
                    </Title>

                    <SimpleGrid cols={{ base: 1, md: 3 }} spacing="xl" mt={50}>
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
                                Each signature is stamped into its box, and an audit trail is added
                                at the end: who signed, when, and the SHA-256 of the original and of
                                every signature. The original is kept unchanged.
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
                                Approvals matter when someone asks about them later. Paperless keeps
                                the answer with the document.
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

                <Box
                    id="organisations"
                    py={{ base: 76, md: 108 }}
                    style={{ background: "var(--landing-section)" }}
                >
                    <Container size="xl">
                        <Grid align="center" mx={{ base: "xl", md: 80 }}>
                            <Grid.Col span={{ base: 12, md: 5 }}>
                                <Text size="xs" fw={750} tt="uppercase" lts={1.5} c="#668b5b">
                                    FOR ORGANISATIONS
                                </Text>
                                <Title
                                    order={2}
                                    c={ink}
                                    fz="clamp(2.2rem, 4vw, 3.5rem)"
                                    lh={1.08}
                                    mt="md"
                                    style={{ letterSpacing: "-.065em" }}
                                >
                                    Not another self-service sign-up.
                                </Title>
                            </Grid.Col>
                            <Grid.Col span={{ base: 12, md: 7 }}>
                                <Text c={muted} fz={{ base: "md", md: "lg" }} lh={1.8} maw={650}>
                                    Paperless is designed to be introduced at an organisational
                                    level. We work with each organisation to understand its people,
                                    document processes, and requirements, then discuss the right
                                    setup together.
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
                                    <Text c={ink} fw={650} mt="lg">
                                        Interested in using Paperless? Try the demo, and ask us
                                        about an organisational setup.
                                    </Text>
                                )}
                            </Grid.Col>
                        </Grid>
                    </Container>
                </Box>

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
                                See what a clearer document process can look like.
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
                                        For organisational setup,{" "}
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
