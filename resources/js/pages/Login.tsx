import { Link, useForm } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Box,
    Button,
    Checkbox,
    Container,
    Group,
    Image,
    Paper,
    PasswordInput,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconArrowLeft, IconLock, IconMail } from "@tabler/icons-react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import type { components } from "@/types/api";

type LoginForm = components["schemas"]["Login"];
type PageProps = components["schemas"]["LoginPageProps"];

export default function Login({
    organization_name,
    logo_url,
    welcome_message,
    contact_email,
    registration_open,
    home_url: homeUrl,
}: PageProps) {
    const sharedData = useSharedPageProps();
    const defaultData =
        sharedData.environment === "local"
            ? {
                  email: "admin@paperless.org",
                  password: "password",
                  remember: true,
              }
            : {
                  email: "",
                  password: "",
                  remember: false,
              };

    const { data, setData, post, processing, errors } = useForm<LoginForm>(defaultData);

    function submit(event: React.FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post("/login");
    }

    return (
        <>
            <Box pos="absolute" top="var(--mantine-spacing-md)" left="var(--mantine-spacing-md)">
                <Button
                    component="a"
                    href={homeUrl}
                    variant="subtle"
                    color="gray"
                    size="sm"
                    leftSection={<IconArrowLeft size={16} />}
                >
                    Home
                </Button>
            </Box>

            <Box pos="absolute" top="var(--mantine-spacing-md)" right="var(--mantine-spacing-md)">
                <ColorSchemeToggle />
            </Box>

            <Container size={420} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        {logo_url && (
                            <Image
                                src={logo_url}
                                alt={organization_name ?? "Logo"}
                                h={64}
                                w="auto"
                                fit="contain"
                            />
                        )}
                        <Title order={2}>Welcome back</Title>
                        <Text c="dimmed" size="sm">
                            {welcome_message ??
                                (organization_name
                                    ? `Sign in to ${organization_name}'s documents.`
                                    : "Sign in to manage your documents.")}
                        </Text>
                    </Stack>

                    {sharedData.status && (
                        <Alert color="green" variant="light">
                            {sharedData.status}
                        </Alert>
                    )}

                    <Paper withBorder shadow="sm" radius="md" p="xl">
                        <form onSubmit={submit}>
                            <Stack gap="md">
                                <TextInput
                                    label="Email address"
                                    placeholder="you@example.com"
                                    leftSection={<IconMail size={16} />}
                                    type="email"
                                    autoComplete="email"
                                    required
                                    value={data.email}
                                    onChange={(event) =>
                                        setData("email", event.currentTarget.value)
                                    }
                                    error={errors.email}
                                />

                                <PasswordInput
                                    label="Password"
                                    placeholder="Your password"
                                    leftSection={<IconLock size={16} />}
                                    autoComplete="current-password"
                                    required
                                    value={data.password}
                                    onChange={(event) =>
                                        setData("password", event.currentTarget.value)
                                    }
                                    error={errors.password}
                                />

                                <Group justify="space-between">
                                    <Checkbox
                                        label="Remember me"
                                        checked={data.remember}
                                        onChange={(event) =>
                                            setData("remember", event.currentTarget.checked)
                                        }
                                    />
                                    <Anchor component={Link} href="/forgot-password" size="sm">
                                        Forgot password?
                                    </Anchor>
                                </Group>

                                <Button type="submit" fullWidth loading={processing}>
                                    Sign in
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    {registration_open && (
                        <Text c="dimmed" size="sm" ta="center">
                            New here?{" "}
                            <Anchor component={Link} href="/register" size="sm" fw={600}>
                                Create your organization
                            </Anchor>
                        </Text>
                    )}

                    {contact_email && (
                        <Text c="dimmed" size="xs" ta="center">
                            Need help? Contact{" "}
                            <Anchor href={`mailto:${contact_email}`} size="xs">
                                {contact_email}
                            </Anchor>
                        </Text>
                    )}
                </Stack>
            </Container>
        </>
    );
}
