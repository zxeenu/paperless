import { useForm } from "@inertiajs/react";
import {
    Alert,
    Box,
    Button,
    Checkbox,
    Container,
    Paper,
    PasswordInput,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconLock, IconMail } from "@tabler/icons-react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import type { components } from "@/types/api";

type LoginForm = components["schemas"]["Login"];

export default function Login() {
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
            <Box pos="absolute" top="var(--mantine-spacing-md)" right="var(--mantine-spacing-md)">
                <ColorSchemeToggle />
            </Box>

            <Container size={420} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        <Title order={2}>Welcome back</Title>
                        <Text c="dimmed" size="sm">
                            Sign in to manage your documents.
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

                                <Checkbox
                                    label="Remember me"
                                    checked={data.remember}
                                    onChange={(event) =>
                                        setData("remember", event.currentTarget.checked)
                                    }
                                />

                                <Button type="submit" fullWidth loading={processing}>
                                    Sign in
                                </Button>
                            </Stack>
                        </form>
                    </Paper>
                </Stack>
            </Container>
        </>
    );
}
