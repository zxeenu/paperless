import { Head, Link } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Box,
    Button,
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
    IconArrowUpRight,
    IconCheck,
    IconFileText,
    IconGitBranch,
    IconHistory,
    IconLock,
    IconSignature,
    IconUsers,
} from "@tabler/icons-react";
import type { CSSProperties } from "react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";

const ink = "var(--landing-ink)";
const muted = "var(--landing-muted)";
const paper = "var(--landing-paper)";
const green = "#b9e4a6";
const fixedInk = "#18231f"; // for surfaces that stay light in both themes
const contactEmail = "example@example.com";

const solidButton = {
    "--button-bg": "var(--landing-ink)",
    "--button-hover": "var(--landing-ink-hover)",
    "--button-color": "var(--landing-paper)",
} as CSSProperties;

const ghostButton = {
    "--button-color": "var(--landing-ink)",
    "--button-hover": "var(--landing-soft)",
} as CSSProperties;

const onGreenButton = {
    "--button-bg": fixedInk,
    "--button-hover": "#000",
    "--button-color": "#fff",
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
        description: "Bring the source PDF into its workspace.",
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
        description: "Participants act when the workflow reaches them.",
        icon: IconSignature,
    },
    {
        number: "04",
        title: "Keep the record",
        description: "Follow decisions and activity in one history.",
        icon: IconHistory,
    },
];

const features = [
    {
        icon: IconFileText,
        number: "01",
        title: "Documents, in one place",
        description:
            "Keep PDFs organised and accessible. Upload directly to secure object storage and follow each document through its lifecycle.",
    },
    {
        icon: IconGitBranch,
        number: "02",
        title: "Approvals with a clear path",
        description:
            "Build sequential review levels, assign participants, and see exactly where a document is waiting.",
    },
    {
        icon: IconSignature,
        number: "03",
        title: "Signatures, deliberately placed",
        description:
            "Define where signatories should act on a document, with a shared view of the work that needs their attention.",
    },
    {
        icon: IconHistory,
        number: "04",
        title: "A history you can follow",
        description:
            "Keep approval activity and decisions connected to the workflow, with an audit trail of who did what.",
    },
];

function Wordmark({ light = false }: { light?: boolean }) {
    return (
        <Group gap={10} wrap="nowrap">
            <Box
                w={34}
                h={34}
                style={{
                    display: "grid",
                    placeItems: "center",
                    borderRadius: 10,
                    background: light ? green : ink,
                    color: light ? fixedInk : paper,
                    fontSize: 17,
                    fontWeight: 800,
                    letterSpacing: "-0.08em",
                }}
            >
                p.
            </Box>
            <Text fw={750} fz={20} c={light ? "#fff" : ink} style={{ letterSpacing: "-0.045em" }}>
                paperless
            </Text>
        </Group>
    );
}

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
                    <ThemeIcon color="green" variant="light" radius="xl">
                        <IconCheck size={15} />
                    </ThemeIcon>
                    <Box>
                        <Text size="xs" fw={700} c={ink}>
                            Decision recorded
                        </Text>
                        <Text size="xs" c={muted}>
                            Approval history stays connected
                        </Text>
                    </Box>
                </Group>
            </Paper>
        </Box>
    );
}

export default function Landing() {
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
                        "--landing-ink": isDark ? "#edf2eb" : "#18231f",
                        "--landing-ink-hover": isDark ? "#ffffff" : "#2c3a34",
                        "--landing-muted": isDark ? "#aab5ad" : "#68746e",
                        "--landing-paper": isDark ? "#151c18" : "#f6f7f2",
                        "--landing-border": isDark ? "#344139" : "#e5e9e1",
                        "--landing-soft": isDark ? "#202a23" : "#f0f2eb",
                        "--landing-section": isDark ? "#1d2721" : "#eef1e9",
                        "--landing-deep": isDark ? "#0e1411" : "#18231f",
                        "--landing-card": isDark ? "#1a231e" : "#fbfcf9",
                        "--landing-card-inner": isDark ? "#222d26" : "#ffffff",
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
                                Demo access
                            </Button>
                            <Button
                                component={Link}
                                href="/login"
                                radius="xl"
                                style={solidButton}
                                rightSection={<IconArrowUpRight size={16} />}
                            >
                                Try the demo
                            </Button>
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
                                <Button
                                    component={Link}
                                    href="/login"
                                    size="lg"
                                    radius="xl"
                                    style={solidButton}
                                    rightSection={<IconArrowUpRight size={18} />}
                                >
                                    Try the demo
                                </Button>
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
                            </Group>
                            <Group mt={36} gap="xs">
                                <ThemeIcon size={22} radius="xl" color="green" variant="light">
                                    <IconLock size={13} />
                                </ThemeIcon>
                                <Text size="xs" c={muted}>
                                    Built around clear ownership and accountable workflows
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
                                <Button
                                    component={Link}
                                    href="/login"
                                    mt="xl"
                                    color="lime"
                                    c={fixedInk}
                                    radius="xl"
                                    rightSection={<IconArrowUpRight size={17} />}
                                >
                                    Explore the demo
                                </Button>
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
                                <Text c={ink} fw={650} mt="lg">
                                    Interested in using Paperless?{" "}
                                    <Anchor href={`mailto:${contactEmail}`} c="green" fw={700}>
                                        Contact us
                                    </Anchor>{" "}
                                    to discuss an organisational setup.
                                </Text>
                                <Text size="sm" c={muted} mt={6}>
                                    {contactEmail}
                                </Text>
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
                                <Button
                                    component={Link}
                                    href="/login"
                                    size="lg"
                                    radius="xl"
                                    style={onGreenButton}
                                    rightSection={<IconArrowUpRight size={18} />}
                                >
                                    Try the demo
                                </Button>
                                <Text size="sm" c="rgba(24,35,31,.75)">
                                    For organisational setup,{" "}
                                    <Anchor href={`mailto:${contactEmail}`} c={fixedInk} fw={700}>
                                        contact us
                                    </Anchor>
                                    .
                                </Text>
                            </Group>
                        </Box>
                    </Paper>
                </Container>

                <Box py="xl" style={{ borderTop: "1px solid var(--landing-border)" }}>
                    <Container size="xl">
                        <Group justify="space-between" gap="md">
                            <Wordmark />
                            <Anchor size="xs" href={`mailto:${contactEmail}`} c={muted}>
                                {contactEmail}
                            </Anchor>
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
