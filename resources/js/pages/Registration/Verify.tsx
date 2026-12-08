import { Link, router, useForm } from "@inertiajs/react";
import { Alert, Anchor, Button, Group, PinInput, Stack, Text } from "@mantine/core";
import { IconArrowRight, IconInfoCircle } from "@tabler/icons-react";
import { useEffect, useState } from "react";
import { ink, muted, solidButton } from "@/components/Brand";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import RegistrationLayout from "@/layouts/RegistrationLayout";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RegistrationVerifyProps"];
type VerifyForm = components["schemas"]["VerifyRegistration"];

const CODE_LENGTH = 6;

export default function Verify({ email }: PageProps) {
    const { environment } = useSharedPageProps();
    const { data, setData, post, processing, errors, reset } = useForm<VerifyForm>({ code: "" });
    const [resending, setResending] = useState(false);

    function submit(event?: React.FormEvent<HTMLFormElement>) {
        event?.preventDefault();
        post("/register/verify", { onError: () => reset("code") });
    }

    // Pasting or typing the last digit submits, so most people never press the button.
    // biome-ignore lint/correctness/useExhaustiveDependencies: submit only when the code completes
    useEffect(() => {
        if (data.code.length === CODE_LENGTH && !processing) submit();
    }, [data.code]);

    function resend() {
        router.post(
            "/register/code",
            {},
            {
                preserveScroll: true,
                onStart: () => setResending(true),
                onFinish: () => setResending(false),
            },
        );
    }

    return (
        <RegistrationLayout
            step={1}
            title="Check your email"
            description={
                <>
                    We sent a six-digit code to{" "}
                    <Text span fw={650} c={ink} inherit>
                        {email}
                    </Text>
                    . It expires in 10 minutes.
                </>
            }
        >
            <form onSubmit={submit}>
                <Stack gap="lg">
                    {environment === "local" && (
                        <Alert variant="light" color="blue" icon={<IconInfoCircle size={18} />}>
                            Running locally, email goes to the server log, so find the code there.
                        </Alert>
                    )}

                    <Stack gap={6} align="center">
                        <PinInput
                            length={CODE_LENGTH}
                            type="number"
                            size="lg"
                            oneTimeCode
                            autoFocus
                            value={data.code}
                            onChange={(value) => setData("code", value)}
                            error={Boolean(errors.code)}
                            disabled={processing}
                            aria-label="Verification code"
                        />
                        {errors.code && (
                            <Text size="sm" c="red" ta="center">
                                {errors.code}
                            </Text>
                        )}
                    </Stack>

                    <Button
                        type="submit"
                        fullWidth
                        radius="xl"
                        size="md"
                        loading={processing}
                        disabled={data.code.length !== CODE_LENGTH}
                        style={solidButton}
                        rightSection={<IconArrowRight size={16} />}
                    >
                        Confirm
                    </Button>

                    <Group justify="space-between" gap="xs">
                        <Anchor component={Link} href="/register" size="sm" c={muted}>
                            Use a different email
                        </Anchor>
                        <Button
                            variant="subtle"
                            size="compact-sm"
                            color="gray"
                            loading={resending}
                            onClick={resend}
                        >
                            Send a new code
                        </Button>
                    </Group>
                </Stack>
            </form>
        </RegistrationLayout>
    );
}
