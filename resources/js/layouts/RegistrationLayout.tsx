import { Head, Link, usePage } from "@inertiajs/react";
import {
    Anchor,
    Box,
    Button,
    Container,
    Group,
    Paper,
    Progress,
    Stack,
    Text,
    ThemeIcon,
    Title,
    useComputedColorScheme,
} from "@mantine/core";
import { IconArrowLeft, IconCheck, IconLock } from "@tabler/icons-react";
import { type CSSProperties, type ReactNode, useEffect } from "react";
import { brandPalette, green, ink, muted, paper, Wordmark } from "@/components/Brand";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { isServerMessage, showServerMessage } from "@/lib/messages";

const steps = [
    { title: "Your account", description: "Your name, email and a password." },
    { title: "Confirm your email", description: "A six-digit code, sent to your inbox." },
    { title: "Your organization", description: "Its name becomes its own address." },
];

type RegistrationLayoutProps = {
    /** The current step, from 0. */
    step: number;
    title: string;
    description: ReactNode;
    children: ReactNode;
};

/** The sign-up's pages: the steps beside the form, in the landing page's colours. */
export default function RegistrationLayout({
    step,
    title,
    description,
    children,
}: RegistrationLayoutProps) {
    const computedColorScheme = useComputedColorScheme("light", { getInitialValueInEffect: false });
    const { flash } = usePage();

    useEffect(() => {
        if (isServerMessage(flash.message)) showServerMessage(flash.message);
    }, [flash]);

    return (
        <>
            <Head title={`${title} · Create your organization`} />

            <Box
                data-mantine-color-scheme={computedColorScheme}
                mih="100vh"
                style={
                    {
                        ...brandPalette(computedColorScheme === "dark"),
                        display: "flex",
                        background: paper,
                        color: ink,
                    } as CSSProperties
                }
            >
                <Box
                    visibleFrom="md"
                    w="40%"
                    maw={560}
                    p={48}
                    style={{
                        background: "var(--landing-deep)",
                        color: "#fff",
                        display: "flex",
                        flexDirection: "column",
                        justifyContent: "space-between",
                    }}
                >
                    <Anchor component={Link} href="/" underline="never" w="fit-content">
                        <Wordmark light />
                    </Anchor>

                    <Stack gap="xl">
                        <Stack gap="md">
                            <Text size="xs" fw={750} tt="uppercase" lts={1.5} c={green}>
                                Create your organization
                            </Text>
                            <Title
                                order={2}
                                c="#fff"
                                fz="clamp(2rem, 3vw, 2.8rem)"
                                lh={1.08}
                                style={{ letterSpacing: "-.06em" }}
                            >
                                Your documents, at your own address.
                            </Title>
                            <Text c="rgba(255,255,255,.65)" lh={1.7}>
                                Three short steps, then you're signed in to your organization and
                                ready to upload your first document.
                            </Text>
                        </Stack>

                        <Stack gap={0}>
                            {steps.map((item, index) => {
                                const done = index < step;
                                const current = index === step;

                                return (
                                    <Group
                                        key={item.title}
                                        gap="md"
                                        py="md"
                                        wrap="nowrap"
                                        style={{ borderTop: "1px solid rgba(255,255,255,.12)" }}
                                    >
                                        <ThemeIcon
                                            size={32}
                                            radius="xl"
                                            variant={current || done ? "filled" : "outline"}
                                            color={current || done ? "lime" : "gray"}
                                            c={
                                                current || done
                                                    ? "#18231f"
                                                    : "rgba(255,255,255,.55)"
                                            }
                                            style={
                                                current || done
                                                    ? { background: green }
                                                    : { borderColor: "rgba(255,255,255,.25)" }
                                            }
                                        >
                                            {done ? (
                                                <IconCheck size={16} stroke={2.5} />
                                            ) : (
                                                <Text size="sm" fw={700} inherit>
                                                    {index + 1}
                                                </Text>
                                            )}
                                        </ThemeIcon>
                                        <div>
                                            <Text
                                                fw={650}
                                                c={current ? "#fff" : "rgba(255,255,255,.7)"}
                                            >
                                                {item.title}
                                            </Text>
                                            <Text size="sm" c="rgba(255,255,255,.5)">
                                                {item.description}
                                            </Text>
                                        </div>
                                    </Group>
                                );
                            })}
                        </Stack>
                    </Stack>

                    <Group gap="xs">
                        <IconLock size={14} color={green} />
                        <Text size="xs" c="rgba(255,255,255,.55)">
                            Every signed copy includes a full audit trail and the original's
                            SHA-256.
                        </Text>
                    </Group>
                </Box>

                <Box style={{ flex: 1, display: "flex", flexDirection: "column" }}>
                    <Group justify="space-between" p="md">
                        {/* The email step forwards on once confirmed, so later steps go back to the
                            account step, which keeps what was typed. */}
                        <Button
                            component={Link}
                            href={step === 0 ? "/" : "/register"}
                            variant="subtle"
                            color="gray"
                            size="sm"
                            c={ink}
                            leftSection={<IconArrowLeft size={16} />}
                        >
                            {step === 0 ? "Home" : "Back"}
                        </Button>
                        <Group gap="sm">
                            <Box hiddenFrom="md">
                                <Anchor component={Link} href="/" underline="never">
                                    <Wordmark />
                                </Anchor>
                            </Box>
                            <ColorSchemeToggle />
                        </Group>
                    </Group>

                    <Container size={460} w="100%" py={{ base: "xl", md: 64 }} style={{ flex: 1 }}>
                        <Stack gap="xl">
                            <Stack gap={6}>
                                <Text size="xs" fw={700} tt="uppercase" lts={1.2} c={muted}>
                                    Step {step + 1} of {steps.length}
                                </Text>
                                <Progress
                                    hiddenFrom="md"
                                    value={((step + 1) / steps.length) * 100}
                                    color="lime"
                                    size="sm"
                                    radius="xl"
                                />
                                <Title
                                    order={1}
                                    fz={30}
                                    c={ink}
                                    style={{ letterSpacing: "-.04em" }}
                                >
                                    {title}
                                </Title>
                                <Text c={muted}>{description}</Text>
                            </Stack>

                            <Paper
                                p="xl"
                                radius="lg"
                                style={{
                                    background: "var(--landing-card-inner)",
                                    border: "1px solid var(--landing-border)",
                                    boxShadow: "0 18px 50px rgba(24, 35, 31, .08)",
                                }}
                            >
                                {children}
                            </Paper>

                            <Text size="sm" c={muted} ta="center">
                                Already have an account?{" "}
                                <Anchor component={Link} href="/login" c={ink} fw={650} size="sm">
                                    Sign in
                                </Anchor>
                            </Text>
                        </Stack>
                    </Container>
                </Box>
            </Box>
        </>
    );
}
