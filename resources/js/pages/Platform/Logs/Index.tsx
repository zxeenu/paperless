import { router } from "@inertiajs/react";
import { JsonViewer } from "@mantine/code-highlight";
import {
    Accordion,
    ActionIcon,
    Alert,
    Badge,
    Button,
    Code,
    CopyButton,
    Group,
    Paper,
    SegmentedControl,
    Select,
    Stack,
    Text,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import {
    IconCheck,
    IconCloudUpload,
    IconCopy,
    IconFileText,
    IconSearch,
} from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["LogsPageProps"];
type LogEntry = components["schemas"]["LogEntry"];
type Filters = { file?: string | null; level?: string | null; search?: string };

const LEVEL_COLORS: Record<string, string> = {
    // i18n-ignore: colour names
    error: "red",
    // i18n-ignore: colour names
    warn: "orange",
    // i18n-ignore: colour names
    warning: "orange",
    // i18n-ignore: colour names
    info: "blue",
};

function EntryTitle({ entry }: { entry: LogEntry }) {
    return (
        <Group gap="sm" wrap="nowrap" align="flex-start">
            <Badge
                size="sm"
                variant="light"
                color={LEVEL_COLORS[entry.level ?? ""] ?? "gray"}
                style={{ flexShrink: 0 }}
            >
                {entry.level ?? "?"}
            </Badge>
            <Stack gap={2} style={{ minWidth: 0 }}>
                <Text size="sm" fw={500} lineClamp={2}>
                    {entry.message || entry.error_causes[0] || entry.raw}
                </Text>
                <Text size="xs" c="dimmed" lineClamp={1}>
                    {[
                        entry.time && formatDate(entry.time),
                        entry.request_path && `${entry.request_method ?? ""} ${entry.request_path}`,
                        entry.context,
                        entry.target,
                    ]
                        .filter(Boolean)
                        .join(" · ")}
                </Text>
            </Stack>
        </Group>
    );
}

function CopyValue({ value, label }: { value: string; label: string }) {
    const { t } = useTranslation("platform");

    return (
        <CopyButton value={value} timeout={1500}>
            {({ copied, copy }) => (
                <Tooltip
                    label={copied ? t("logs.copied") : t("logs.copy")}
                    withArrow
                    openDelay={300}
                >
                    <ActionIcon
                        size="xs"
                        variant="subtle"
                        color={copied ? "teal" : "gray"}
                        onClick={copy}
                        aria-label={t("logs.copyValue", { label })}
                        style={{ flexShrink: 0 }}
                    >
                        {copied ? <IconCheck size={12} /> : <IconCopy size={12} />}
                    </ActionIcon>
                </Tooltip>
            )}
        </CopyButton>
    );
}

/** The line as JSON, or `undefined` for a line in another format. */
function parseJson(line: string): unknown {
    try {
        return JSON.parse(line);
    } catch {
        return undefined;
    }
}

function EntryDetails({ entry }: { entry: LogEntry }) {
    const { t } = useTranslation("platform");
    const json = parseJson(entry.raw);
    const rows: [string, string | null | undefined][] = [
        [t("logs.requestId"), entry.request_id],
        [t("logs.errorType"), entry.error_type],
        [t("logs.where"), entry.error_location],
    ];

    return (
        <Stack gap="xs">
            {rows
                .filter(([, value]) => value)
                .map(([label, value]) => (
                    <Group key={label} gap="xs" wrap="nowrap" align="flex-start">
                        <Text size="xs" c="dimmed" w={90} style={{ flexShrink: 0 }}>
                            {label}
                        </Text>
                        <Code style={{ wordBreak: "break-all" }}>{value}</Code>
                        <CopyValue value={value ?? ""} label={label} />
                    </Group>
                ))}
            {entry.error_causes.length > 0 && (
                <Stack gap={4}>
                    <Text size="xs" c="dimmed">
                        {t("logs.causes")}
                    </Text>
                    {entry.error_causes.map((cause, index) => (
                        // biome-ignore lint/suspicious/noArrayIndexKey: causes can repeat, in order
                        <Text key={index} size="xs" ff="monospace" pl={index * 12}>
                            {cause}
                        </Text>
                    ))}
                </Stack>
            )}
            {json === undefined ? (
                <Code block style={{ whiteSpace: "pre-wrap", wordBreak: "break-all" }}>
                    {entry.raw}
                </Code>
            ) : (
                <JsonViewer
                    value={json}
                    defaultExpandDepth={3}
                    withBorder
                    withCopy
                    withCopyButton
                    withControls
                    withChevrons
                    collapseStringsAfterLength={200}
                    copyLabel={t("logs.copy")}
                    copiedLabel={t("logs.copied")}
                    expandAllLabel={t("logs.expandAll")}
                    collapseAllLabel={t("logs.collapseAll")}
                />
            )}
        </Stack>
    );
}

/** The app's warnings and errors, as `logs:drain` copied them to storage. */
export default function PlatformLogs(props: PageProps) {
    const { t } = useTranslation("platform");
    const { filters } = props;
    const [search, setSearch] = useState(filters.search);
    const [copying, setCopying] = useState(false);

    function applyFilters(next: Filters) {
        const file = next.file === undefined ? props.file : next.file;
        const level = next.level === undefined ? filters.level : next.level;
        const term = (next.search ?? search).trim();

        router.get(
            url.GET("/platform/logs"),
            {
                ...(file ? { file } : {}),
                ...(level ? { level } : {}),
                ...(term ? { search: term } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => applyFilters({ search: term }), 300);

    // Grouped by day, newest first, each day's files by service.
    const days = new Map<string, { value: string; label: string }[]>();
    for (const file of props.files) {
        const day = file.date ?? t("logs.undated");
        days.set(day, [
            ...(days.get(day) ?? []),
            {
                value: file.key,
                label: [file.date, file.service].filter(Boolean).join(" · ") || file.key,
            },
        ]);
    }
    const fileOptions = [...days].map(([group, items]) => ({ group, items }));

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("logs.title")}
                description={t("logs.description")}
                actions={
                    <Button
                        size="sm"
                        variant="default"
                        leftSection={<IconCloudUpload size={16} />}
                        loading={copying}
                        onClick={() =>
                            router.post(
                                url.POST("/platform/log-drains"),
                                {},
                                {
                                    preserveScroll: true,
                                    onStart: () => setCopying(true),
                                    onFinish: () => setCopying(false),
                                },
                            )
                        }
                    >
                        {t("logs.copyNow")}
                    </Button>
                }
            />

            {props.files.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconFileText size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            {t("logs.noFilesYet")}
                        </Text>
                        <Text size="sm" c="dimmed" ta="center" maw={520}>
                            {t("logs.noFilesExplained")}
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <>
                    <Group gap="sm" justify="space-between">
                        <Group gap="sm">
                            <Select
                                data={fileOptions}
                                value={props.file ?? null}
                                onChange={(file) => file && applyFilters({ file })}
                                allowDeselect={false}
                                searchable
                                w={260}
                                aria-label={t("logs.file")}
                                leftSection={<IconFileText size={16} />}
                            />
                            <SegmentedControl
                                value={filters.level ?? "all"}
                                onChange={(level) =>
                                    applyFilters({ level: level === "all" ? null : level })
                                }
                                data={[
                                    { value: "all", label: t("logs.allLevels") },
                                    { value: "error", label: t("logs.errors") },
                                    { value: "warn", label: t("logs.warnings") },
                                ]}
                            />
                        </Group>
                        <TextInput
                            placeholder={t("logs.search")}
                            leftSection={<IconSearch size={16} />}
                            value={search}
                            onChange={(event) => {
                                setSearch(event.currentTarget.value);
                                searchLater(event.currentTarget.value);
                            }}
                            w={{ base: "100%", sm: 280 }}
                            aria-label={t("logs.search")}
                        />
                    </Group>

                    {props.problem && <Alert color="red">{props.problem}</Alert>}

                    <Text size="xs" c="dimmed">
                        {props.matched > props.entries.length
                            ? t("logs.showingNewest", {
                                  shown: props.entries.length,
                                  matched: props.matched,
                              })
                            : t("logs.entries", { count: props.matched })}
                    </Text>

                    {props.entries.length > 0 && (
                        <Paper withBorder radius="sm">
                            <Accordion variant="default" chevronPosition="left">
                                {props.entries.map((entry, index) => (
                                    // biome-ignore lint/suspicious/noArrayIndexKey: lines have no id; the order is fixed
                                    <Accordion.Item key={index} value={String(index)}>
                                        <Accordion.Control>
                                            <EntryTitle entry={entry} />
                                        </Accordion.Control>
                                        <Accordion.Panel>
                                            <EntryDetails entry={entry} />
                                        </Accordion.Panel>
                                    </Accordion.Item>
                                ))}
                            </Accordion>
                        </Paper>
                    )}
                </>
            )}
        </Stack>
    );
}
