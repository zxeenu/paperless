import { Link } from "@inertiajs/react";
import { Alert, Anchor, List, Stack, Text } from "@mantine/core";
import { IconAlertTriangle } from "@tabler/icons-react";
import type { components } from "@/types/api";

type OrganizationAlert = components["schemas"]["OrganizationAlert"];

/** Problems the viewer may fix, each with a link to where to fix every thing it affects. */
export default function OrganizationAlerts({ alerts }: { alerts: OrganizationAlert[] }) {
    if (alerts.length === 0) return null;

    return (
        <Stack gap="sm">
            {alerts.map((alert) => (
                <Alert
                    key={alert.key}
                    color="orange"
                    title={alert.title}
                    icon={<IconAlertTriangle size={18} />}
                >
                    <Stack gap="xs">
                        <Text size="sm">{alert.description}</Text>
                        <List size="sm" spacing={4}>
                            {alert.links.map((link) => (
                                <List.Item key={link.href}>
                                    <Anchor component={Link} href={link.href} size="sm" fw={500}>
                                        {link.label}
                                    </Anchor>
                                    <Text span size="sm" c="dimmed">
                                        {" "}
                                        · {link.detail}
                                    </Text>
                                </List.Item>
                            ))}
                        </List>
                    </Stack>
                </Alert>
            ))}
        </Stack>
    );
}
