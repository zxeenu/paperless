import { Link, useForm } from "@inertiajs/react";
import {
    Anchor,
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
import { IconArrowLeft, IconDeviceMobile, IconKey } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["TwoFactorChallengePageProps"];

/** The code step of signing in, after the password was right. */
export default function TwoFactorChallenge({ organization_name, logo_url }: PageProps) {
    const [useRecovery, setUseRecovery] = useState(false);
    const form = useForm({ code: "", recovery_code: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((data) =>
            useRecovery ? { recovery_code: data.recovery_code } : { code: data.code },
        );
        form.post("/two-factor-challenge", { onError: () => form.reset() });
    }

    function switchMode() {
        setUseRecovery((current) => !current);
        form.reset();
        form.clearErrors();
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
                        <Title order={2}>Two-factor sign-in</Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {useRecovery
                                ? "Enter one of the recovery codes you saved when you set up two-factor sign-in. Each works once."
                                : "Enter the six-digit code your authenticator app shows for Paperless."}
                        </Text>
                    </Stack>

                    <Paper withBorder shadow="sm" radius="md" p="xl">
                        <form onSubmit={submit}>
                            <Stack gap="md">
                                {useRecovery ? (
                                    <TextInput
                                        key="recovery"
                                        label="Recovery code"
                                        placeholder="abcde-12345"
                                        leftSection={<IconKey size={16} />}
                                        autoComplete="off"
                                        autoFocus
                                        required
                                        value={form.data.recovery_code}
                                        onChange={(event) =>
                                            form.setData("recovery_code", event.currentTarget.value)
                                        }
                                        error={form.errors.recovery_code}
                                    />
                                ) : (
                                    <TextInput
                                        key="code"
                                        label="Code"
                                        placeholder="123456"
                                        leftSection={<IconDeviceMobile size={16} />}
                                        inputMode="numeric"
                                        autoComplete="one-time-code"
                                        maxLength={8}
                                        autoFocus
                                        required
                                        value={form.data.code}
                                        onChange={(event) =>
                                            form.setData("code", event.currentTarget.value)
                                        }
                                        error={form.errors.code}
                                    />
                                )}
                                <Button type="submit" fullWidth loading={form.processing}>
                                    Sign in
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    <Text c="dimmed" size="sm" ta="center">
                        {useRecovery ? "Have your phone? " : "Lost your phone? "}
                        <Anchor component="button" type="button" size="sm" onClick={switchMode}>
                            {useRecovery ? "Use a code from your app" : "Use a recovery code"}
                        </Anchor>
                    </Text>
                    <Text c="dimmed" size="xs" ta="center">
                        No phone and no recovery codes? Ask{" "}
                        {organization_name
                            ? `an administrator of ${organization_name}`
                            : "a platform administrator"}{" "}
                        to reset your two-factor sign-in.
                    </Text>
                </Stack>
            </Container>
        </>
    );
}
