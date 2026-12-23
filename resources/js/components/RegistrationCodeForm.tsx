import { Link, router, useForm } from "@inertiajs/react";
import { Alert, Anchor, Button, Group, PinInput, Stack, Text } from "@mantine/core";
import { IconArrowRight, IconInfoCircle } from "@tabler/icons-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { muted, solidButton } from "@/components/Brand";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type VerifyForm = components["schemas"]["VerifyRegistration"];

const CODE_LENGTH = 6;

/** The second step of signing up: the code emailed to prove the address. */
export default function RegistrationCodeForm() {
    const { t } = useTranslation("public");

    const { environment } = useSharedPageProps();
    const { data, setData, post, processing, errors, reset } = useForm<VerifyForm>({ code: "" });
    const [resending, setResending] = useState(false);

    function submit(event?: React.FormEvent<HTMLFormElement>) {
        event?.preventDefault();
        post(url.POST("/register/verification"), {
            preserveScroll: true,
            onError: () => reset("code"),
        });
    }

    // Pasting or typing the last digit submits, so most people never press the button.
    // biome-ignore lint/correctness/useExhaustiveDependencies: submit only when the code completes
    useEffect(() => {
        if (data.code.length === CODE_LENGTH && !processing) submit();
    }, [data.code]);

    function resend() {
        router.post(
            url.POST("/register/code"),
            {},
            {
                preserveScroll: true,
                onStart: () => setResending(true),
                onFinish: () => setResending(false),
            },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="lg">
                {environment === "local" && (
                    <Alert variant="light" color="blue" icon={<IconInfoCircle size={18} />}>
                        {t("verify.runningLocallyEmailGoes")}
                    </Alert>
                )}

                <Stack gap={6} align="center">
                    <PinInput
                        length={CODE_LENGTH}
                        type="number"
                        size="lg"
                        gap="xs"
                        w="100%"
                        maw={360}
                        // The boxes shrink to fit a phone.
                        styles={{ pinInput: { flex: 1, minWidth: 0, width: "auto" } }}
                        oneTimeCode
                        autoFocus
                        value={data.code}
                        onChange={(value) => setData("code", value)}
                        error={Boolean(errors.code)}
                        disabled={processing}
                        aria-label={t("verify.verificationCode")}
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
                    {t("verify.confirm")}
                </Button>

                <Group justify="space-between" gap="xs">
                    <Anchor
                        component={Link}
                        href={url.GET("/register")}
                        preserveScroll
                        preserveState
                        size="sm"
                        c={muted}
                    >
                        {t("verify.useADifferentEmail")}
                    </Anchor>
                    <Button
                        variant="subtle"
                        size="compact-sm"
                        color="gray"
                        loading={resending}
                        onClick={resend}
                    >
                        {t("verify.sendANewCode")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}
