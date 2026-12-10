import { Link, useForm } from "@inertiajs/react";
import { Alert, Box, Button, Container, Paper, Stack, Text, TextInput, Title } from "@mantine/core";
import { IconArrowLeft, IconMail } from "@tabler/icons-react";
import type { FormEvent } from "react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import type { components } from "@/types/api";

type FindOrganizationForm = components["schemas"]["FindOrganization"];

export default function FindOrganization() {
    const { status } = useSharedPageProps();
    const form = useForm<FindOrganizationForm>({ email: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post("/find-organization", { onSuccess: () => form.reset() });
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
                        <Title order={2}>Find where to sign in</Title>
                        <Text c="dimmed" size="sm" ta="center">
                            Each organization has its own sign-in page. Enter your email, and we'll
                            send you a link to the page of each organization you belong to.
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
                                    Email me my sign-in pages
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    <Text c="dimmed" size="xs" ta="center">
                        The email only lists where to sign in; it doesn't sign you in.
                    </Text>
                </Stack>
            </Container>
        </>
    );
}
