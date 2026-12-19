import { Link } from "@inertiajs/react";
import { Anchor, Group, Stack } from "@mantine/core";
import { IconArrowLeft } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import AccessManager from "@/components/AccessManager";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserAccessPageProps"];

export default function UserAccess(props: PageProps) {
    const { t } = useTranslation("users");

    return (
        <Stack gap="lg">
            <Anchor component={Link} href="/users" size="sm">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    {t("access.backToUsers")}
                </Group>
            </Anchor>

            <PageHeader
                title={t("access.title", { name: props.user.name })}
                description={props.user.email}
            />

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
