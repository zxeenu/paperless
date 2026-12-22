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
    Text,
    Title,
    Tooltip,
} from "@mantine/core";
import { useDebouncedValue, useOs } from "@mantine/hooks";
import { Spotlight, spotlight } from "@mantine/spotlight";
import { type Icon, IconFileText, IconFolder, IconRoute, IconSearch } from "@tabler/icons-react";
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

/** A page of the app the search can go to: the sidebar's links, with the group each is under. */
export type SearchPage = {
    label: string;
    group: string;
    href: string;
    icon: Icon;
    /** Leaves this domain, so it skips Inertia. */
    external?: boolean;
    newTab?: boolean;
};

/** The pages whose name or group has every word typed, all of them before anything is typed. */
export function matchingPages(pages: SearchPage[], query: string) {
    const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
    const seen = new Set<string>();

    return pages.filter((page) => {
        if (seen.has(page.href)) return false;
        seen.add(page.href);
        const text = `${page.label} ${page.group}`.toLocaleLowerCase();
        return words.every((word) => text.includes(word));
    });
}

function goTo(page: SearchPage) {
    if (page.newTab) window.open(page.href, "_blank", "noreferrer");
    else if (page.external) window.location.assign(page.href);
    else router.visit(page.href);
}

/** Opens the search from the top of the sidebar, an icon when it's folded to a rail. */
export function PageSearchTrigger({
    compact = false,
    onOpen,
}: {
    compact?: boolean;
    onOpen?: () => void;
}) {
    const { t } = useTranslation("layout");
    const openSearch = () => {
        onOpen?.();
        spotlight.open();
    };

    if (compact) {
        return (
            <Tooltip label={t("search.goToPage")} position="right" withArrow>
                <ActionIcon
                    onClick={openSearch}
                    size={44}
                    radius="md"
                    variant="subtle"
                    color="gray"
                    aria-label={t("search.goToPage")}
                >
                    <IconSearch size={20} stroke={1.5} />
                </ActionIcon>
            </Tooltip>
        );
    }

    return (
        <Button
            variant="default"
            fullWidth
            justify="flex-start"
            leftSection={<IconSearch size={16} />}
            onClick={openSearch}
            c="dimmed"
            fw={400}
        >
            {t("search.goToPage")}
        </Button>
    );
}

/**
 * Ctrl/⌘+K, `/` or a [`SearchTrigger`]: the app's pages by name, and documents, workflows and
 * folders by ID, email or name.
 */
export default function SearchSpotlight({ pages = [] }: { pages?: SearchPage[] }) {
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
    // What's listed changes once a search has answered, pages and results together, and stays as
    // it was while typing and searching, so the list doesn't flash a hint or shrink in between.
    const answered =
        debounced.length < 2 || search.isError || (search.isSuccess && !search.isPlaceholderData);
    const [shown, setShown] = useState("");
    if (answered && shown !== debounced) setShown(debounced);
    const working = query.trim() !== shown || search.isFetching;
    const results = shown.length >= 2 ? (search.data ?? []) : [];
    const pagesFound = matchingPages(pages, shown);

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
        if (shown.length < 2) return t("search.hint");
        if (search.isError) return search.error.message;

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
                    rightSection={working ? <Loader size="xs" /> : null}
                />
                <Spotlight.ActionsList>
                    {pagesFound.length > 0 && (
                        <Spotlight.ActionsGroup label={t("search.kinds.page")}>
                            {pagesFound.map((page) => {
                                const PageIcon = page.icon;

                                return (
                                    <Spotlight.Action key={page.href} onClick={() => goTo(page)}>
                                        {/* With children, an action leaves out its `leftSection`. */}
                                        <Group
                                            gap="sm"
                                            wrap="nowrap"
                                            style={{ flex: 1, minWidth: 0 }}
                                        >
                                            <PageIcon size={20} stroke={1.5} />
                                            <Text size="sm" fw={500} truncate style={{ flex: 1 }}>
                                                {page.label}
                                            </Text>
                                            <Text size="xs" c="dimmed" truncate>
                                                {page.group}
                                            </Text>
                                        </Group>
                                    </Spotlight.Action>
                                );
                            })}
                        </Spotlight.ActionsGroup>
                    )}
                    {results.length === 0
                        ? pagesFound.length === 0 && <Spotlight.Empty>{empty()}</Spotlight.Empty>
                        : KINDS.map((kind) => {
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
                                          >
                                              <Group
                                                  gap="sm"
                                                  wrap="nowrap"
                                                  align="flex-start"
                                                  style={{ minWidth: 0, flex: 1 }}
                                              >
                                                  <Icon
                                                      size={20}
                                                      stroke={1.5}
                                                      style={{ flexShrink: 0, marginTop: 1 }}
                                                  />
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
                                              </Group>
                                          </Spotlight.Action>
                                      ))}
                                  </Spotlight.ActionsGroup>
                              );
                          })}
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
