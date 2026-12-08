import { Link, useForm } from "@inertiajs/react";
import {
    Alert,
    Box,
    Button,
    Container,
    Image,
    Paper,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconArrowLeft, IconMail } from "@tabler/icons-react";
import type { FormEvent } from "react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import type { components } from "@/types/api";

type ForgotPasswordForm = components["schemas"]["ForgotPassword"];
type PageProps = components["schemas"]["ForgotPasswordPageProps"];

export default function ForgotPassword({ organization_name, logo_url }: PageProps) {
    const { status } = useSharedPageProps();
    const form = useForm<ForgotPasswordForm>({ email: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post("/forgot-password", { onSuccess: () => form.reset() });
    }

    return (
        <>
            <Box pos="absolute" top="var(--mantine-spacing-md)" left="var(--mantine-spacing-md)">
                <Button
                    component={Link}
                    href="/login"
                    variant="subtle"
                    color="gray"
                    size="sm"
                    leftSection={<IconArrowLeft size={16} />}
                >
                    Sign in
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
                        <Title order={2}>Forgot your password?</Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {organization_name
                                ? `Enter the email you use for ${organization_name}, and we'll send you a link to choose a new password.`
                                : "Enter your email, and we'll send you a link to choose a new password."}
                        </Text>
                    </Stack>

                    {status && (
                        <Alert color="green" variant="light">
                            {status}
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
                                    value={form.data.email}
                                    onChange={(event) =>
                                        form.setData("email", event.currentTarget.value)
                                    }
                                    error={form.errors.email}
                                />
                                <Button type="submit" fullWidth loading={form.processing}>
                                    Email me a reset link
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    <Text c="dimmed" size="xs" ta="center">
                        The link works for an hour, and only on this site.
                    </Text>
                </Stack>
            </Container>
        </>
    );
}
