import { Link, useForm } from "@inertiajs/react";
import {
    Alert,
    Box,
    Button,
    Container,
    Paper,
    PasswordInput,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconAlertCircle, IconLock, IconMail, IconUser } from "@tabler/icons-react";
import type { FormEvent } from "react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["AcceptInvitationPageProps"];
type Invitation = NonNullable<PageProps["invitation"]>;

function AcceptForm({ token, invitation }: { token: string; invitation: Invitation }) {
    const form = useForm({ name: "", password: "", password_confirmation: "" });
    const errors = form.errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(`/invitations/${token}`);
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                {errors.invitation && (
                    <Alert color="red" icon={<IconAlertCircle size={16} />}>
                        {errors.invitation}
                    </Alert>
                )}
                <TextInput
                    label="Email address"
                    leftSection={<IconMail size={16} />}
                    autoComplete="username"
                    readOnly
                    value={invitation.email}
                />
                {invitation.has_account ? (
                    <Text size="sm">
                        You already have a Paperless account with this email. Join, then sign in
                        with it as usual.
                    </Text>
                ) : (
                    <>
                        <TextInput
                            label="Your name"
                            description="As others in the organization will see it."
                            leftSection={<IconUser size={16} />}
                            autoComplete="name"
                            required
                            data-autofocus
                            value={form.data.name}
                            onChange={(event) => form.setData("name", event.currentTarget.value)}
                            error={form.errors.name}
                        />
                        <PasswordInput
                            label="Password"
                            leftSection={<IconLock size={16} />}
                            autoComplete="new-password"
                            required
                            value={form.data.password}
                            onChange={(event) =>
                                form.setData("password", event.currentTarget.value)
                            }
                            error={form.errors.password}
                        />
                        <PasswordInput
                            label="Confirm password"
                            leftSection={<IconLock size={16} />}
                            autoComplete="new-password"
                            required
                            value={form.data.password_confirmation}
                            onChange={(event) =>
                                form.setData("password_confirmation", event.currentTarget.value)
                            }
                        />
                    </>
                )}
                <Button type="submit" fullWidth loading={form.processing}>
                    {invitation.has_account ? "Join" : "Create my account"}
                </Button>
            </Stack>
        </form>
    );
}

export default function AcceptInvitation({ token, invitation }: PageProps) {
    return (
        <>
            <Box pos="absolute" top="var(--mantine-spacing-md)" right="var(--mantine-spacing-md)">
                <ColorSchemeToggle />
            </Box>

            <Container size={420} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        <Title order={2} ta="center">
                            {invitation ? `Join ${invitation.organization}` : "Invitation"}
                        </Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {invitation
                                ? "You've been invited to Paperless."
                                : "This invitation can't be used. Ask whoever invited you to send a new one."}
                        </Text>
                    </Stack>

                    {invitation ? (
                        <Paper withBorder shadow="sm" radius="md" p="xl">
                            <AcceptForm token={token} invitation={invitation} />
                        </Paper>
                    ) : (
                        <Button component={Link} href="/login" variant="default">
                            Go to sign in
                        </Button>
                    )}
                </Stack>
            </Container>
        </>
    );
}
