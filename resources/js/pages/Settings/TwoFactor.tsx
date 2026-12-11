import { Link, usePage } from "@inertiajs/react";
import { Alert, Anchor, Badge, Group, Stack, Text } from "@mantine/core";
import { IconAlertTriangle, IconArrowLeft, IconShieldCheck } from "@tabler/icons-react";
import PageHeader from "@/components/PageHeader";
import { Card, PasswordAction, RecoveryCodes, SetupSteps } from "@/components/TwoFactorSetup";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["TwoFactorPageProps"];

export default function TwoFactor({
    title,
    enabled,
    required,
    setup,
    recovery_codes_left,
    few_recovery_codes,
}: PageProps) {
    const { flash } = usePage();
    const freshCodes = Array.isArray(flash.recovery_codes)
        ? (flash.recovery_codes as string[])
        : null;

    return (
        <Stack gap="lg" maw={640}>
            <Anchor component={Link} href="/settings" size="sm">
                <Group gap={4}>
                    <IconArrowLeft size={14} /> Settings
                </Group>
            </Anchor>
            <PageHeader
                title={title}
                description="Signing in asks for a code from an app on your phone as well as your password, so a stolen password isn't enough."
            />

            {freshCodes && <RecoveryCodes codes={freshCodes} />}

            {enabled ? (
                <>
                    <Card title="Two-factor sign-in">
                        <Group>
                            <Badge color="green" leftSection={<IconShieldCheck size={12} />}>
                                On
                            </Badge>
                            <Text size="sm" c="dimmed">
                                {recovery_codes_left} recovery{" "}
                                {recovery_codes_left === 1 ? "code" : "codes"} left
                            </Text>
                        </Group>
                    </Card>
                    {few_recovery_codes && !freshCodes && (
                        <Alert color="orange" icon={<IconAlertTriangle size={16} />}>
                            You're running out of recovery codes. Make new ones below, so losing
                            your phone doesn't lock you out.
                        </Alert>
                    )}
                    <Card title="New recovery codes">
                        <Text size="sm">
                            Makes a new set of recovery codes. The old ones stop working.
                        </Text>
                        <PasswordAction
                            method="post"
                            url="/settings/two-factor/recovery-codes"
                            label="Make new codes"
                        />
                    </Card>
                    <Card title="Turn off">
                        {required ? (
                            <Text size="sm" c="dimmed">
                                You need two-factor sign-in here, so it can't be turned off.
                            </Text>
                        ) : (
                            <PasswordAction
                                method="delete"
                                url="/settings/two-factor"
                                label="Turn off"
                                color="red"
                            />
                        )}
                    </Card>
                </>
            ) : setup ? (
                <>
                    <SetupSteps setup={setup} />
                    <Card title="Start again">
                        <PasswordAction
                            method="delete"
                            url="/settings/two-factor"
                            label="Cancel setup"
                            color="gray"
                        />
                    </Card>
                </>
            ) : (
                <Card title="Set up two-factor sign-in">
                    <Text size="sm">Confirm your password to begin.</Text>
                    <PasswordAction method="post" url="/settings/two-factor" label="Begin" />
                </Card>
            )}
        </Stack>
    );
}
