import { Link, router } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Box,
    Divider,
    Group,
    List,
    Paper,
    ScrollArea,
    Stack,
    Switch,
    Table,
    Text,
    Title,
} from "@mantine/core";
import { IconLanguage } from "@tabler/icons-react";
import { useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { EnglishText } from "@/components/EnglishText";
import PageHeader from "@/components/PageHeader";
import i18n from "@/i18n";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformFeaturesPageProps"];
type LastChange = components["schemas"]["LastChange"];

function describeChange(change: LastChange | null | undefined) {
    if (!change) return i18n.t("platform:index.neverSwitched");

    return i18n.t("platform:index.switched", {
        at: formatDate(change.at),
        by: change.by_name ?? i18n.t("platform:index.theConsole"),
    });
}

/** A switch that saves as soon as it's flipped, and waits for the server before moving again. */
function FeatureSwitch({ path, active, label }: { path: string; active: boolean; label: string }) {
    const [saving, setSaving] = useState(false);

    return (
        <Switch
            checked={active}
            disabled={saving}
            aria-label={label}
            onChange={(event) =>
                router.put(
                    path,
                    { active: event.currentTarget.checked },
                    {
                        preserveScroll: true,
                        onStart: () => setSaving(true),
                        onFinish: () => setSaving(false),
                    },
                )
            }
        />
    );
}

/** How to set an organization up for audit trails in another language, which need this flag. */
function TypesetTrailGuide() {
    const { t } = useTranslation("platform");
    const link = (href: string) => <Anchor component={Link} href={href} size="sm" />;

    return (
        <Alert
            color="blue"
            variant="light"
            icon={<IconLanguage size={18} />}
            title={t("index.trailGuideTitle")}
        >
            <Stack gap="xs">
                <Text size="sm">{t("index.trailGuideIntro")}</Text>
                <List type="ordered" size="sm" spacing={4}>
                    <List.Item>{t("index.trailGuideFlag")}</List.Item>
                    <List.Item>
                        <Trans
                            t={t}
                            i18nKey="index.trailGuideLanguage"
                            components={{ link: link(url.GET("/platform/languages")) }}
                        />
                    </List.Item>
                    <List.Item>
                        <Trans
                            t={t}
                            i18nKey="index.trailGuideSettings"
                            components={{ link: link(url.GET("/platform/settings")) }}
                        />
                    </List.Item>
                    <List.Item>{t("index.trailGuideNames")}</List.Item>
                </List>
                <Text size="sm" c="dimmed">
                    {t("index.trailGuideNewWorkflows")}
                </Text>
            </Stack>
        </Alert>
    );
}

function FeatureHeading({ label, description }: { label: string; description?: string | null }) {
    return (
        <Box style={{ minWidth: 0 }}>
            <Text fw={600}>
                <EnglishText>{label}</EnglishText>
            </Text>
            {description && (
                <Text size="sm" c="dimmed">
                    <EnglishText>{description}</EnglishText>
                </Text>
            )}
        </Box>
    );
}

export default function PlatformFeaturesIndex({
    app_wide: appWide,
    per_organization: perOrganization,
    recent_changes: recentChanges,
}: PageProps) {
    const { t } = useTranslation("platform");

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("index.featuresTitle")}
                description={t("index.switchFeaturesOnOr")}
            />

            <Stack gap="xs">
                <Box>
                    <Title order={4}>{t("index.platformOnly")}</Title>
                    <Text size="sm" c="dimmed">
                        {t("index.forRunningThePlatform")}
                    </Text>
                </Box>
                <Paper withBorder radius="sm" p="md">
                    {appWide.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            {t("index.noPlatformOnlyFeatures")}
                        </Text>
                    ) : (
                        <Stack gap="md">
                            {appWide.map((feature, index) => (
                                <Stack key={feature.name} gap="md">
                                    {index > 0 && <Divider />}
                                    <Group justify="space-between" wrap="nowrap" align="flex-start">
                                        <Stack gap={4} style={{ minWidth: 0 }}>
                                            <FeatureHeading
                                                label={feature.label}
                                                description={feature.description}
                                            />
                                            <Text size="xs" c="dimmed">
                                                {describeChange(feature.last_change)}
                                            </Text>
                                        </Stack>
                                        <FeatureSwitch
                                            path={url.PUT("/platform/features/{feature}", {
                                                params: { path: { feature: feature.name } },
                                            })}
                                            active={feature.active}
                                            label={
                                                feature.active
                                                    ? t("index.turnOff", { feature: feature.label })
                                                    : t("index.turnOn", { feature: feature.label })
                                            }
                                        />
                                    </Group>
                                </Stack>
                            ))}
                        </Stack>
                    )}
                </Paper>
            </Stack>

            <Stack gap="xs">
                <Box>
                    <Title order={4}>{t("index.perOrganization")}</Title>
                    <Text size="sm" c="dimmed">
                        {t("index.eachOrganizationOptsIn")}
                    </Text>
                </Box>
                {perOrganization.length === 0 ? (
                    <Paper withBorder radius="sm" p="md">
                        <Text size="sm" c="dimmed">
                            {t("index.noFeaturesAreSwitched")}
                        </Text>
                    </Paper>
                ) : (
                    perOrganization.map((feature) => (
                        <Paper key={feature.name} withBorder radius="sm" p="md">
                            <Stack gap="sm">
                                <FeatureHeading
                                    label={feature.label}
                                    description={feature.description}
                                />
                                {feature.name === "typst_audit_trail" && <TypesetTrailGuide />}
                                <ScrollArea>
                                    <Table verticalSpacing="xs" miw={520}>
                                        <Table.Thead>
                                            <Table.Tr>
                                                <Table.Th>{t("index.organization")}</Table.Th>
                                                <Table.Th>{t("index.lastSwitched")}</Table.Th>
                                                <Table.Th w={80}>{t("index.on")}</Table.Th>
                                            </Table.Tr>
                                        </Table.Thead>
                                        <Table.Tbody>
                                            {feature.organizations.map((organization) => (
                                                <Table.Tr key={organization.tenant.id}>
                                                    <Table.Td>
                                                        <Text size="sm">
                                                            {organization.tenant.name}
                                                        </Text>
                                                        <Text size="xs" c="dimmed">
                                                            {organization.tenant.domain}
                                                        </Text>
                                                    </Table.Td>
                                                    <Table.Td>
                                                        <Text size="xs" c="dimmed">
                                                            {describeChange(
                                                                organization.last_change,
                                                            )}
                                                        </Text>
                                                    </Table.Td>
                                                    <Table.Td>
                                                        <FeatureSwitch
                                                            path={url.PUT(
                                                                "/platform/tenants/{tenant}/features/{feature}",
                                                                {
                                                                    params: {
                                                                        path: {
                                                                            tenant: organization
                                                                                .tenant.id,
                                                                            feature: feature.name,
                                                                        },
                                                                    },
                                                                },
                                                            )}
                                                            active={organization.active}
                                                            label={t("index.for", {
                                                                label: feature.label,
                                                                name: organization.tenant.name,
                                                            })}
                                                        />
                                                    </Table.Td>
                                                </Table.Tr>
                                            ))}
                                        </Table.Tbody>
                                    </Table>
                                </ScrollArea>
                            </Stack>
                        </Paper>
                    ))
                )}
            </Stack>

            <Stack gap="xs">
                <Title order={4}>{t("index.recentChanges")}</Title>
                <Paper withBorder radius="sm" p="md">
                    {recentChanges.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            {t("index.nothingHasBeenSwitched")}
                        </Text>
                    ) : (
                        <ScrollArea>
                            <Table verticalSpacing="xs" miw={600}>
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>{t("index.when")}</Table.Th>
                                        <Table.Th>{t("index.feature")}</Table.Th>
                                        <Table.Th>{t("index.organization")}</Table.Th>
                                        <Table.Th>{t("index.change")}</Table.Th>
                                        <Table.Th>{t("index.by")}</Table.Th>
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {recentChanges.map((change) => (
                                        <Table.Tr key={change.id}>
                                            <Table.Td>
                                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                    {formatDate(change.at)}
                                                </Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Text size="sm">{change.feature_label}</Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Text
                                                    size="sm"
                                                    c={
                                                        change.organization_name
                                                            ? undefined
                                                            : "dimmed"
                                                    }
                                                >
                                                    {change.organization_name ?? t("index.all")}
                                                </Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Badge
                                                    variant="light"
                                                    color={change.active ? "teal" : "gray"}
                                                >
                                                    {change.active ? t("index.on") : t("index.off")}
                                                </Badge>
                                            </Table.Td>
                                            <Table.Td>
                                                <Text
                                                    size="sm"
                                                    c={change.by_name ? undefined : "dimmed"}
                                                >
                                                    {change.by_name ?? t("index.console")}
                                                </Text>
                                            </Table.Td>
                                        </Table.Tr>
                                    ))}
                                </Table.Tbody>
                            </Table>
                        </ScrollArea>
                    )}
                </Paper>
            </Stack>
        </Stack>
    );
}
