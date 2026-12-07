import { Link } from "@inertiajs/react";
import { Anchor, Group, Stack } from "@mantine/core";
import { IconArrowLeft } from "@tabler/icons-react";
import AccessManager from "@/components/AccessManager";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserAccessPageProps"];

export default function UserAccess(props: PageProps) {
    return (
        <Stack gap="lg">
            <Anchor component={Link} href="/users" size="sm">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    Users
                </Group>
            </Anchor>

            <PageHeader title={props.title} description={props.user.email} />

            <AccessManager
                userName={props.user.name}
                access={props.access}
                canDelete={props.can_delete}
                routes={{
                    assignRole: `/users/${props.user.id}/role-assignments`,
                    grantPermission: `/users/${props.user.id}/permission-assignments`,
                    roleAssignment: (id) => `/role-assignments/${id}`,
                    permissionAssignment: (id) => `/permission-assignments/${id}`,
                }}
            />
        </Stack>
    );
}
