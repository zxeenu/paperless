import { Link } from "@inertiajs/react";
import { Anchor, Group, Stack } from "@mantine/core";
import { IconArrowLeft } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import AccessManager from "@/components/AccessManager";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserAccessPageProps"];

export default function UserAccess(props: PageProps) {
    const { t } = useTranslation("users");

    return (
        <Stack gap="lg">
            <Anchor component={Link} href={url.GET("/users")} size="sm">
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
                    assignRole: url.POST("/users/{user}/role-assignments", {
                        params: { path: { user: props.user.id } },
                    }),
                    grantPermission: url.POST("/users/{user}/permission-assignments", {
                        params: { path: { user: props.user.id } },
                    }),
                    roleAssignment: (id) =>
                        url.PATCH("/role-assignments/{role_assignment}", {
                            params: { path: { role_assignment: id } },
                        }),
                    permissionAssignment: (id) =>
                        url.PATCH("/permission-assignments/{permission_assignment}", {
                            params: { path: { permission_assignment: id } },
                        }),
                }}
            />
        </Stack>
    );
}
