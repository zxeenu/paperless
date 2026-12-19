import { Link, router, useForm } from "@inertiajs/react";
import { Alert, Anchor, Button, Group, PinInput, Stack, Text } from "@mantine/core";
import { IconArrowRight, IconInfoCircle } from "@tabler/icons-react";
import { useEffect, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { ink, muted, solidButton } from "@/components/Brand";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import RegistrationLayout from "@/layouts/RegistrationLayout";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RegistrationVerifyProps"];
type VerifyForm = components["schemas"]["VerifyRegistration"];

const CODE_LENGTH = 6;

export default function Verify({ email }: PageProps) {
    const { t } = useTranslation("public");

    const { environment } = useSharedPageProps();
    const { data, setData, post, processing, errors, reset } = useForm<VerifyForm>({ code: "" });
    const [resending, setResending] = useState(false);

    function submit(event?: React.FormEvent<HTMLFormElement>) {
        event?.preventDefault();
        post(url.POST("/register/verify"), { onError: () => reset("code") });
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
        <RegistrationLayout
            step={1}
            title={t("verify.checkYourEmail")}
            description={
                <>
                    <Trans
                        t={t}
                        i18nKey="verify.weSentACode"
                        values={{ email }}
                        components={{ b: <Text span fw={650} c={ink} inherit /> }}
                    />
                </>
            }
        >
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
                        <Anchor component={Link} href={url.GET("/register")} size="sm" c={muted}>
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
        </RegistrationLayout>
    );
}
