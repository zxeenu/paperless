import { Box, Divider, Group, Paper, SimpleGrid, Stack, Text, Title } from "@mantine/core";
import type { ReactNode } from "react";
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
    title,
    organization,
    alerts,
    stats,
    allowed_permissions,
    configs,
    recall_approval,
    timezones,
}: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader title={title} description={`How ${organization.name} is set up.`} />

            <OrganizationAlerts alerts={alerts} />

            <SimpleGrid cols={{ base: 2, sm: 3, lg: 5 }}>
                <Figure label="Members" value={stats.members} />
                <Figure label="Documents" value={stats.documents} />
                <Figure label="Workflows in progress" value={stats.workflows_in_progress} />
                <Figure label="Workflows approved" value={stats.workflows_approved} />
                <Figure label="Active roles" value={stats.active_roles} />
            </SimpleGrid>

            <SimpleGrid cols={{ base: 1, md: 2 }}>
                <Card
                    title="Details"
                    description="Name, slug and domain are set by platform admins."
                >
                    <SimpleGrid cols={2}>
                        <Detail label="Name" value={organization.name} />
                        <Detail label="Slug" value={organization.slug} />
                        <Detail label="Domain" value={organization.domain} />
                        <Detail label="Created" value={formatDate(organization.created_at)} />
                    </SimpleGrid>
                    <Divider />
                    <TimezoneForm timezone={organization.timezone} timezones={timezones} />
                </Card>

                <Card title="Logo" description="Shown in the header and on the sign-in page.">
                    <LogoForm
                        logoUrl={organization.logo_url}
                        organizationName={organization.name}
                    />
                </Card>
            </SimpleGrid>

            <Card title="Settings" description="Choices that change how the app works here.">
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
                                        : "The platform has set this for your organization."
                                }
                                resetLabel="Reset"
                            />
                        </Stack>
                    ))}
                </Stack>
            </Card>

            <Card
                title="Recalls"
                description="Whether recalling a running workflow needs approval from someone allowed to decide recall requests."
            >
                <RecallApprovalForm policy={recall_approval} />
            </Card>

            <Card
                title="Allowed permissions"
                description="What roles and direct grants here may give. Platform admins choose these. A shield means holders must sign in with two-factor; hover for details."
            >
                <Group gap={6}>
                    {allowed_permissions.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            None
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
