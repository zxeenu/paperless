import { Link, usePage } from "@inertiajs/react";
import { Alert, Anchor, Badge, Group, Stack, Text } from "@mantine/core";
import { IconAlertTriangle, IconArrowLeft, IconShieldCheck } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import { Card, PasswordAction, RecoveryCodes, SetupSteps } from "@/components/TwoFactorSetup";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["TwoFactorPageProps"];

export default function TwoFactor({
    enabled,
    required,
    setup,
    recovery_codes_left,
    few_recovery_codes,
}: PageProps) {
    const { t } = useTranslation("settings");

    const { flash } = usePage();
    const freshCodes = Array.isArray(flash.recovery_codes)
        ? (flash.recovery_codes as string[])
        : null;

    return (
        <Stack gap="lg" maw={640}>
            <Anchor component={Link} href={url.GET("/settings")} size="sm">
                <Group gap={4}>
                    <IconArrowLeft size={14} /> {t("twoFactor.backToSettings")}
                </Group>
            </Anchor>
            <PageHeader
                title={t("twoFactor.title")}
                description={t("twoFactor.signingInAsksFor")}
            />

            {freshCodes && <RecoveryCodes codes={freshCodes} />}

            {enabled ? (
                <>
                    <Card title={t("twoFactor.twoFactorSignIn")}>
                        <Group>
                            <Badge color="green" leftSection={<IconShieldCheck size={12} />}>
                                {t("twoFactor.on")}
                            </Badge>
                            <Text size="sm" c="dimmed">
                                {t("twoFactor.recoveryCodesLeft", { count: recovery_codes_left })}
                            </Text>
                        </Group>
                    </Card>
                    {few_recovery_codes && !freshCodes && (
                        <Alert color="orange" icon={<IconAlertTriangle size={16} />}>
                            {t("twoFactor.youReRunningOut")}
                        </Alert>
                    )}
                    <Card title={t("twoFactor.newRecoveryCodes")}>
                        <Text size="sm">{t("twoFactor.makesANewSet")}</Text>
                        <PasswordAction
                            method="post"
                            action={url.POST("/settings/two-factor/recovery-codes")}
                            label={t("twoFactor.makeNewCodes")}
                        />
                    </Card>
                    <Card title={t("twoFactor.turnOff")}>
                        {required ? (
                            <Text size="sm" c="dimmed">
                                {t("twoFactor.youNeedTwoFactor")}
                            </Text>
                        ) : (
                            <PasswordAction
                                method="delete"
                                action={url.DELETE("/settings/two-factor")}
                                label={t("twoFactor.turnOff")}
                                color="red"
                            />
                        )}
                    </Card>
                </>
            ) : setup ? (
                <>
                    <SetupSteps setup={setup} />
                    <Card title={t("twoFactor.startAgain")}>
                        <PasswordAction
                            method="delete"
                            action={url.DELETE("/settings/two-factor")}
                            label={t("twoFactor.cancelSetup")}
                            color="gray"
                        />
                    </Card>
                </>
            ) : (
                <Card title={t("twoFactor.setUpTwoFactor")}>
                    <Text size="sm">{t("twoFactor.confirmYourPasswordTo")}</Text>
                    <PasswordAction
                        method="post"
                        action={url.POST("/settings/two-factor")}
                        label={t("twoFactor.begin")}
                    />
                </Card>
            )}
        </Stack>
    );
}
