import { router } from "@inertiajs/react";
import {
    ActionIcon,
    Badge,
    Button,
    Drawer,
    Group,
    Highlight,
    Kbd,
    Loader,
    Stack,
    Title,
} from "@mantine/core";
import { useDebouncedValue, useOs } from "@mantine/hooks";
import { Spotlight, spotlight } from "@mantine/spotlight";
import { IconFileText, IconFolder, IconRoute, IconSearch } from "@tabler/icons-react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import DocumentProperties from "@/components/DocumentProperties";
import { WorkflowStatusBadge } from "@/components/WorkflowBadges";
import { api } from "@/lib/api";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type SearchResult = components["schemas"]["SearchResult"];
type SearchKind = components["schemas"]["SearchKind"];
type SearchMatch = components["schemas"]["SearchMatch"];

const JSON_HEADERS = { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" };
const KINDS: SearchKind[] = ["document", "workflow", "folder"];
const ICONS = { document: IconFileText, workflow: IconRoute, folder: IconFolder };
const COLORS: Record<SearchMatch["relation"], string> = {
    id: "gray",
    name: "gray",
    document: "blue",
    folder: "yellow",
    signatory: "violet",
    started_by: "teal",
    uploaded_by: "teal",
    owner: "teal",
};

/** How a result is related to what was searched for, such as "Signatory: Jane Ali". */
function MatchBadge({ found }: { found: SearchMatch }) {
    const { t } = useTranslation("layout");

    return (
        <Badge size="xs" variant="light" color={COLORS[found.relation]} tt="none" maw={220}>
            {t(`search.relation.${found.relation}`, { detail: found.detail ?? "" })}
        </Badge>
    );
}

/**
 * Opens the search: a wide field-like button in the middle of the header on larger screens, an
 * icon among the header's controls on phones.
 */
export function SearchTrigger({ compact = false }: { compact?: boolean }) {
    const { t } = useTranslation("layout");
    // i18n-ignore: a key combination
    const shortcut = useOs() === "macos" ? "⌘ K" : "Ctrl K";

    if (compact) {
        return (
            <ActionIcon
                variant="default"
                size="lg"
                aria-label={t("search.button")}
                onClick={() => spotlight.open()}
            >
                <IconSearch size={18} />
            </ActionIcon>
        );
    }

    return (
        <Button
            variant="default"
            fullWidth
            justify="space-between"
            leftSection={<IconSearch size={16} />}
            rightSection={<Kbd size="xs">{shortcut}</Kbd>}
            onClick={() => spotlight.open()}
            c="dimmed"
            fw={400}
            styles={{ label: { flex: 1 } }}
        >
            {t("search.placeholder")}
        </Button>
    );
}

/** Ctrl/⌘+K, `/` or a [`SearchTrigger`]: documents, workflows and folders, by ID, email or name. */
export default function SearchSpotlight() {
    const { t } = useTranslation("layout");
    const [query, setQuery] = useState("");
    const [debounced] = useDebouncedValue(query.trim(), 250);
    // What was searched for, word by word, marked where it appears in each result.
    const words = debounced.split(/\s+/).filter(Boolean);
    const [inspecting, setInspecting] = useState<string | null>(null);

    const search = useQuery({
        queryKey: ["search", debounced],
        enabled: debounced.length >= 2,
        placeholderData: keepPreviousData,
        queryFn: async ({ signal }) => {
            const { data, error } = await api.GET("/search", {
                params: { query: { q: debounced } },
                headers: JSON_HEADERS,
                signal,
            });
            if (error || !data) throw new Error(t("search.failed"));

            return data.results;
        },
    });
    const results = debounced.length >= 2 ? (search.data ?? []) : [];

    function open(result: SearchResult) {
        if (result.kind === "document") {
            setInspecting(result.id);
        } else if (result.kind === "workflow") {
            router.visit(
                url.GET("/workflows/{document_workflow}/approvals", {
                    params: { path: { document_workflow: result.id } },
                }),
            );
        } else {
            router.visit(url.GET("/folders/{folder}", { params: { path: { folder: result.id } } }));
        }
    }

    function empty() {
        if (debounced.length < 2) return t("search.hint");
        if (search.isError) return search.error.message;
        if (search.isFetching) return t("search.searching");

        return t("search.nothingFound");
    }

    return (
        <>
            <Spotlight.Root
                query={query}
                onQueryChange={setQuery}
                shortcut={["mod + K", "/"]}
                scrollable
                maxHeight={480}
                // Wider than Mantine's 600px, so the Dhivehi hint (longer, and drawn larger) fits.
                size={720}
            >
                <Spotlight.Search
                    placeholder={t("search.placeholder")}
                    leftSection={<IconSearch size={18} />}
                    rightSection={search.isFetching ? <Loader size="xs" /> : null}
                />
                <Spotlight.ActionsList>
                    {results.length === 0 ? (
                        <Spotlight.Empty>{empty()}</Spotlight.Empty>
                    ) : (
                        KINDS.map((kind) => {
                            const ofKind = results.filter((result) => result.kind === kind);
                            if (ofKind.length === 0) return null;
                            const Icon = ICONS[kind];

                            return (
                                <Spotlight.ActionsGroup
                                    key={kind}
                                    label={t(`search.kinds.${kind}`)}
                                >
                                    {ofKind.map((result) => (
                                        <Spotlight.Action
                                            key={result.id}
                                            onClick={() => open(result)}
                                            leftSection={<Icon size={20} stroke={1.5} />}
                                        >
                                            <Stack gap={4} style={{ minWidth: 0, flex: 1 }}>
                                                <Group
                                                    gap="xs"
                                                    wrap="nowrap"
                                                    justify="space-between"
                                                >
                                                    <Highlight
                                                        highlight={words}
                                                        size="sm"
                                                        fw={500}
                                                        truncate
                                                    >
                                                        {result.title}
                                                    </Highlight>
                                                    {result.status && (
                                                        <WorkflowStatusBadge
                                                            status={result.status}
                                                        />
                                                    )}
                                                </Group>
                                                {result.subtitle && (
                                                    <Highlight
                                                        highlight={words}
                                                        size="xs"
                                                        c="dimmed"
                                                        truncate
                                                    >
                                                        {result.subtitle}
                                                    </Highlight>
                                                )}
                                                <Group gap={4}>
                                                    {result.matches.map((found) => (
                                                        <MatchBadge
                                                            key={`${found.relation}-${found.detail}`}
                                                            found={found}
                                                        />
                                                    ))}
                                                </Group>
                                            </Stack>
                                        </Spotlight.Action>
                                    ))}
                                </Spotlight.ActionsGroup>
                            );
                        })
                    )}
                </Spotlight.ActionsList>
            </Spotlight.Root>

            <Drawer
                opened={inspecting !== null}
                onClose={() => setInspecting(null)}
                position="right"
                size="md"
                title={<Title order={4}>{t("search.documentDetails")}</Title>}
            >
                {inspecting && <DocumentProperties key={inspecting} documentId={inspecting} />}
            </Drawer>
        </>
    );
}
