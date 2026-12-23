import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Breadcrumbs,
    EmptyState,
    Group,
    Pagination,
    Paper,
    Stack,
    Text,
} from "@mantine/core";
import { IconHistory } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import AuditLogTable from "@/components/AuditLogTable";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["FolderHistoryPageProps"];

export default function FolderHistory(props: PageProps) {
    const { t } = useTranslation("folders");

    const { folder } = props;

    return (
        <Stack gap="lg">
            <Breadcrumbs>
                <Anchor component={Link} href={url.GET("/folders")} size="sm">
                    {t("history.folders")}
                </Anchor>
                {folder.deleted ? (
                    <Text size="sm">{folder.name}</Text>
                ) : (
                    <Anchor
                        component={Link}
                        href={url.GET("/folders/{folder}", {
                            params: { path: { folder: folder.id } },
                        })}
                        size="sm"
                    >
                        {folder.name}
                    </Anchor>
                )}
                <Text size="sm" fw={500}>
                    {t("history.history")}
                </Text>
            </Breadcrumbs>

            <PageHeader
                title={t("history.title", { folder: folder.name })}
                description={
                    folder.deleted ? t("history.everyChangeToThe") : t("history.everyChangeToThe2")
                }
            />

            {props.entries.length === 0 ? (
                <Paper withBorder radius="sm">
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconHistory size={32} stroke={1.5} />}
                        description={t("history.nothingHasBeenRecorded")}
                    />
                </Paper>
            ) : (
                <AuditLogTable entries={props.entries} miw={560} />
            )}

            <Group justify="flex-end">
                <Pagination
                    size="sm"
                    value={props.current_page}
                    total={props.last_page}
                    disabled={props.last_page <= 1}
                    onChange={(page) =>
                        router.get(
                            url.GET("/folders/{folder}/history", {
                                params: { path: { folder: folder.id } },
                            }),
                            page > 1 ? { page } : {},
                            { preserveScroll: true },
                        )
                    }
                />
            </Group>
        </Stack>
    );
}
