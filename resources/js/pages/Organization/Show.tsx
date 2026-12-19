import { Box, Divider, Group, Paper, SimpleGrid, Stack, Text, Title } from "@mantine/core";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import AliasesForm from "@/components/AliasesForm";
import ConfigRow from "@/components/ConfigRow";
import LogoForm from "@/components/LogoForm";
import OrganizationAlerts from "@/components/OrganizationAlerts";
import PageHeader from "@/components/PageHeader";
import { PermissionBadge } from "@/components/PermissionLabel";
import RecallApprovalForm from "@/components/RecallApprovalForm";
import TimezoneForm from "@/components/TimezoneForm";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["OrganizationPageProps"];

function Card({
    title,
    description,
    children,
}: {
    title: string;
    description?: string;
    children: ReactNode;
}) {
    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="md">
                <Box>
                    <Title order={4}>{title}</Title>
                    {description && (
                        <Text size="xs" c="dimmed">
                            {description}
                        </Text>
                    )}
                </Box>
                {children}
            </Stack>
        </Paper>
    );
}

function Detail({ label, value }: { label: string; value: ReactNode }) {
    return (
        <Box>
            <Text size="xs" c="dimmed">
                {label}
            </Text>
            <Text size="sm">{value}</Text>
        </Box>
    );
}

function Figure({ label, value }: { label: string; value: number }) {
    return (
        <Paper withBorder radius="sm" p="md">
            <Text size="xs" c="dimmed" tt="uppercase" fw={700}>
                {label}
            </Text>
            <Text size="xl" fw={600}>
                {value}
            </Text>
        </Paper>
    );
}

export default function OrganizationShow({
    organization,
    alerts,
    stats,
    allowed_permissions,
    configs,
    recall_approval,
    timezones,
    aliases,
}: PageProps) {
    const { t } = useTranslation("organization");

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("show.title")}
                description={t("show.howIsSetUp", { name: organization.name })}
            />

            <OrganizationAlerts alerts={alerts} />

            <SimpleGrid cols={{ base: 2, sm: 3, lg: 5 }}>
                <Figure label={t("show.members")} value={stats.members} />
                <Figure label={t("show.documents")} value={stats.documents} />
                <Figure label={t("show.workflowsInProgress")} value={stats.workflows_in_progress} />
                <Figure label={t("show.workflowsApproved")} value={stats.workflows_approved} />
                <Figure label={t("show.activeRoles")} value={stats.active_roles} />
            </SimpleGrid>

            <SimpleGrid cols={{ base: 1, md: 2 }}>
                <Card title={t("show.details")} description={t("show.nameSlugAndDomain")}>
                    <SimpleGrid cols={2}>
                        <Detail label={t("show.name")} value={organization.name} />
                        <Detail label={t("show.slug")} value={organization.slug} />
                        <Detail label={t("show.domain")} value={organization.domain} />
                        <Detail
                            label={t("show.created")}
                            value={formatDate(organization.created_at)}
                        />
                    </SimpleGrid>
                    <Divider />
                    <TimezoneForm timezone={organization.timezone} timezones={timezones} />
                    {aliases.length > 0 && (
                        <>
                            <Divider />
                            <Stack gap={4}>
                                <Text size="sm" fw={500}>
                                    {t("show.namesInOtherLanguages")}
                                </Text>
                                <Text size="xs" c="dimmed">
                                    {t("show.theOrganizationsName")}
                                </Text>
                            </Stack>
                            <AliasesForm fields={aliases} path="/organization/aliases" />
                        </>
                    )}
                </Card>

                <Card title={t("show.logo")} description={t("show.shownInTheHeader")}>
                    <LogoForm
                        logoUrl={organization.logo_url}
                        organizationName={organization.name}
                    />
                </Card>
            </SimpleGrid>

            <Card title={t("show.settings")} description={t("show.choicesThatChangeHow")}>
                <Stack gap="md">
                    {configs.map((config, index) => (
                        <Stack key={config.key} gap="md">
                            {index > 0 && <Divider />}
                            <ConfigRow
                                config={{
                                    ...config,
                                    is_set: config.decided_by === "organization",
                                }}
                                locked={
                                    config.organization_may_change
                                        ? undefined
                                        : t("show.thePlatformHasSet")
                                }
                                resetLabel="Reset"
                            />
                        </Stack>
                    ))}
                </Stack>
            </Card>

            <Card title={t("show.recalls")} description={t("show.whetherRecallingARunning")}>
                <RecallApprovalForm policy={recall_approval} />
            </Card>

            <Card title={t("show.allowedPermissions")} description={t("show.whatRolesAndDirect")}>
                <Group gap={6}>
                    {allowed_permissions.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            {t("show.none")}
                        </Text>
                    ) : (
                        allowed_permissions.map((permission) => (
                            <PermissionBadge key={permission.name} permission={permission} />
                        ))
                    )}
                </Group>
            </Card>
        </Stack>
    );
}
