import { router } from "@inertiajs/react";
import { EmptyState, Group, Pagination, Paper, Stack, Text } from "@mantine/core";
import { IconHistory } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import AuditLogTable from "@/components/AuditLogTable";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserLogPageProps"];

/** Every recorded change to someone's account, newest first, as the log page at `path` shows it. */
export default function UserLog({
    props,
    path,
    description,
}: {
    props: PageProps;
    path: string;
    description: string;
}) {
    const { t } = useTranslation("users");

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("userLog.title", { name: props.user.name })}
                description={description}
            />

            {props.entries.length === 0 ? (
                <Paper withBorder radius="sm">
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconHistory size={32} stroke={1.5} />}
                        description={t("userLog.nothingHasBeenRecorded", { name: props.user.name })}
                    />
                </Paper>
            ) : (
                <AuditLogTable
                    entries={props.entries}
                    extraColumn={{
                        label: t("userLog.where"),
                        render: (entry) => (
                            <Text size="sm" c={entry.organization ? undefined : "dimmed"}>
                                {entry.organization ?? t("userLog.theirAccount")}
                            </Text>
                        ),
                    }}
                />
            )}

            <Group justify="flex-end">
                <Pagination
                    size="sm"
                    value={props.current_page}
                    total={props.last_page}
                    disabled={props.last_page <= 1}
                    onChange={(page) =>
                        router.get(path, page > 1 ? { page } : {}, { preserveScroll: true })
                    }
                />
            </Group>
        </Stack>
    );
}
