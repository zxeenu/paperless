import { router } from "@inertiajs/react";
import {
    ActionIcon,
    Box,
    Button,
    ColorSwatch,
    EmptyState,
    Group,
    Loader,
    Skeleton,
    Stack,
    Text,
    UnstyledButton,
} from "@mantine/core";
import { MobileMonthView, MonthView, type ScheduleEventData } from "@mantine/schedule";
import { IconCalendarEvent, IconChevronLeft, IconChevronRight } from "@tabler/icons-react";
import { useInfiniteQuery } from "@tanstack/react-query";
import dayjs from "dayjs";
import "dayjs/locale/dv";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { DeadlineBadge } from "@/components/WorkflowBadges";
import { api } from "@/lib/api";
import { formatDate, formatTime, toDisplayDateTime } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type SignatureDeadline = components["schemas"]["SignatureDeadline"];

const JSON_HEADERS = { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" };

/**
 * A month's deadlines, 100 to a page, each page asked for as soon as the one before arrives, so
 * the calendar fills in as they come. Another month starts again from its first page.
 */
function useMonthDeadlines(month: string, failed: string) {
    const query = useInfiniteQuery({
        queryKey: ["dashboard-deadlines", month],
        initialPageParam: 1,
        queryFn: async ({ pageParam, signal }) => {
            const { data, error } = await api.GET("/dashboard/deadlines", {
                params: { query: { month, page: pageParam } },
                headers: JSON_HEADERS,
                signal,
            });
            if (error || !data) throw new Error(failed);

            return data;
        },
        getNextPageParam: (page) =>
            page.current_page < page.last_page ? page.current_page + 1 : undefined,
    });
    const { hasNextPage, isFetchingNextPage, fetchNextPage } = query;

    useEffect(() => {
        if (hasNextPage && !isFetchingNextPage) fetchNextPage();
    }, [hasNextPage, isFetchingNextPage, fetchNextPage]);

    const deadlines = useMemo(
        () => query.data?.pages.flatMap((page) => page.deadlines) ?? [],
        [query.data],
    );

    return { deadlines, loading: query.isPending || hasNextPage, error: query.error };
}

const DAY_MS = 24 * 60 * 60 * 1000;

/** Red once it's run out, orange within a day, else green for the user's own and grey for others'. */
function colorOf(deadline: SignatureDeadline, now: number): string {
    const left = new Date(deadline.deadline_at).getTime() - now;
    if (left < 0) return "red";
    if (left < DAY_MS) return "orange";

    return deadline.yours ? "forest" : "gray";
}

/** A dot in a deadline's colour; grey, others' deadlines, is mid grey as their chips are light. */
function swatchOf(color: string) {
    return color === "gray"
        ? "var(--mantine-color-gray-5)"
        : `var(--mantine-color-${color}-filled)`;
}

/** The page a deadline leads to: the review for the user's own, the approvals for others'. */
function open(deadline: SignatureDeadline) {
    const path = deadline.yours
        ? url.GET("/workflows/{document_workflow}/review", {
              params: { path: { document_workflow: deadline.workflow_id } },
          })
        : url.GET("/workflows/{document_workflow}/approvals", {
              params: { path: { document_workflow: deadline.workflow_id } },
          });
    router.visit(path);
}

/**
 * The next few deadlines, this month's and next month's, soonest first, including any of this
 * month's that have already run out. The calendar shows the rest.
 */
export function DeadlineAgenda({ limit = 6 }: { limit?: number }) {
    const { t } = useTranslation("overview");
    const failed = t("overview.deadlinesFailed");
    const today = toDisplayDateTime(new Date()).slice(0, 10);
    const thisMonth = dayjs(today).startOf("month").format("YYYY-MM-DD");
    const nextMonth = dayjs(thisMonth).add(1, "month").format("YYYY-MM-DD");
    const current = useMonthDeadlines(thisMonth, failed);
    const next = useMonthDeadlines(nextMonth, failed);

    const upcoming = useMemo(
        () =>
            [...current.deadlines, ...next.deadlines]
                .sort((a, b) => a.deadline_at.localeCompare(b.deadline_at))
                .slice(0, limit),
        [current.deadlines, next.deadlines, limit],
    );

    if (current.error || next.error) {
        return (
            <Text size="sm" c="red">
                {failed}
            </Text>
        );
    }
    if (upcoming.length === 0) {
        return current.loading || next.loading ? (
            <Stack gap="sm" aria-busy>
                {[0, 1, 2].map((row) => (
                    <Group key={row} gap="sm" wrap="nowrap">
                        <Skeleton circle height={10} />
                        <Stack gap={6} style={{ flex: 1 }}>
                            <Skeleton height={12} width={row === 1 ? "50%" : "70%"} radius="sm" />
                            <Skeleton height={10} width="30%" radius="sm" />
                        </Stack>
                    </Group>
                ))}
            </Stack>
        ) : (
            <EmptyState
                py="md"
                icon={<IconCalendarEvent size={24} stroke={1.5} />}
                description={t("overview.noDeadlinesSoon")}
            />
        );
    }

    const now = Date.now();

    return (
        <Stack gap={0}>
            {upcoming.map((deadline) => (
                <UnstyledButton
                    key={deadline.id}
                    onClick={() => open(deadline)}
                    py="xs"
                    style={{ borderBottom: "1px solid var(--mantine-color-default-border)" }}
                >
                    <Group gap="sm" wrap="nowrap">
                        <ColorSwatch
                            color={swatchOf(colorOf(deadline, now))}
                            size={10}
                            style={{ flexShrink: 0 }}
                        />
                        <Box style={{ minWidth: 0, flex: 1 }}>
                            <Text size="sm" fw={deadline.yours ? 600 : 400} lineClamp={1}>
                                {deadline.yours
                                    ? deadline.workflow_name
                                    : t("overview.deadlineOf", {
                                          signatory: deadline.signatory_name,
                                          workflow: deadline.workflow_name,
                                      })}
                            </Text>
                            <Text size="xs" c="dimmed">
                                {formatDate(deadline.deadline_at)}
                            </Text>
                        </Box>
                        <DeadlineBadge deadlineAt={deadline.deadline_at} />
                    </Group>
                </UnstyledButton>
            ))}
        </Stack>
    );
}

/** The signatures still to be given, each on the day its time to sign runs out. */
export default function DeadlineCalendar() {
    const { t, i18n } = useTranslation("overview");
    const locale = i18n.language === "dv" ? "dv" : "en";
    const today = toDisplayDateTime(new Date()).slice(0, 10);
    const [month, setMonth] = useState(dayjs(today).startOf("month").format("YYYY-MM-DD"));
    const { deadlines, loading, error } = useMonthDeadlines(month, t("overview.deadlinesFailed"));
    const [selectedDay, setSelectedDay] = useState<string | null>(today);
    // i18n-ignore: a date pattern; dayjs's locale names the month
    const title = dayjs(month).locale(locale).format("MMMM YYYY");
    const rtl = i18n.dir() === "rtl";
    const [Previous, Next] = rtl
        ? [IconChevronRight, IconChevronLeft]
        : [IconChevronLeft, IconChevronRight];

    const events = useMemo<ScheduleEventData[]>(() => {
        const now = Date.now();

        return deadlines.map((deadline) => {
            const day = toDisplayDateTime(deadline.deadline_at).slice(0, 10);

            return {
                id: deadline.id,
                title: deadline.yours
                    ? deadline.workflow_name
                    : t("overview.deadlineOf", {
                          signatory: deadline.signatory_name,
                          workflow: deadline.workflow_name,
                      }),
                start: `${day} 00:00:00`,
                end: `${day} 23:59:59`,
                color: colorOf(deadline, now),
                variant: deadline.yours ? "filled" : "light",
                payload: deadline,
            };
        });
    }, [deadlines, t]);

    const monthsFromNow = dayjs(month).diff(dayjs(today).startOf("month"), "month");

    function move(months: number) {
        const first = dayjs(month).add(months, "month").startOf("month").format("YYYY-MM-DD");
        setMonth(first);
        setSelectedDay(first.slice(0, 7) === today.slice(0, 7) ? today : first);
    }

    return (
        <Stack gap="sm">
            <Group justify="space-between" wrap="nowrap">
                <Group gap="xs" wrap="nowrap">
                    <Text fw={600}>{title}</Text>
                    {loading && <Loader size="xs" aria-label={t("overview.loadingDeadlines")} />}
                </Group>
                <Group gap={4} wrap="nowrap">
                    <ActionIcon
                        variant="default"
                        aria-label={t("overview.previousMonth")}
                        onClick={() => move(-1)}
                    >
                        <Previous size={16} />
                    </ActionIcon>
                    <Button
                        variant="default"
                        size="compact-sm"
                        onClick={() => move(0 - monthsFromNow)}
                    >
                        {t("overview.thisMonth")}
                    </Button>
                    <ActionIcon
                        variant="default"
                        aria-label={t("overview.nextMonth")}
                        onClick={() => move(1)}
                    >
                        <Next size={16} />
                    </ActionIcon>
                </Group>
            </Group>

            {error && (
                <Text size="sm" c="red">
                    {error.message}
                </Text>
            )}

            <Box visibleFrom="sm">
                <MonthView
                    date={month}
                    onDateChange={(date) =>
                        setMonth(dayjs(date).startOf("month").format("YYYY-MM-DD"))
                    }
                    withHeader={false}
                    locale={locale}
                    events={events}
                    onEventClick={(event) => open(event.payload as SignatureDeadline)}
                    renderEventBody={(event) => (
                        <span
                            title={`${event.title} · ${formatDate((event.payload as SignatureDeadline).deadline_at)}`}
                        >
                            {event.title}
                        </span>
                    )}
                    labels={{
                        moreLabel: (count) => t("overview.moreDeadlines", { count }),
                        noEvents: t("overview.noDeadlines"),
                    }}
                />
            </Box>

            {/* On phones: a compact month, with the chosen day's deadlines listed under it. */}
            <Box hiddenFrom="sm">
                <MobileMonthView
                    date={month}
                    onDateChange={(date) =>
                        setMonth(dayjs(date).startOf("month").format("YYYY-MM-DD"))
                    }
                    selectedDate={selectedDay}
                    onSelectedDateChange={setSelectedDay}
                    renderHeader={() => null}
                    locale={locale}
                    events={events}
                    eventsHeaderFormat="dddd, D MMMM"
                    onEventClick={(event) => open(event.payload as SignatureDeadline)}
                    renderEvent={(event, { children: _, ...props }) => (
                        <button type="button" {...props}>
                            <Text span size="sm" fw={500} lineClamp={1} inherit>
                                {event.title}
                            </Text>
                            <Text span size="xs" display="block" inherit>
                                {t("overview.dueAt", {
                                    time: formatTime(
                                        (event.payload as SignatureDeadline).deadline_at,
                                    ),
                                })}
                            </Text>
                        </button>
                    )}
                    labels={{ noEvents: t("overview.noDeadlinesThatDay") }}
                />
            </Box>

            <Group gap="md">
                {[
                    ["var(--mantine-color-forest-filled)", t("overview.legendYours")],
                    // Others' deadlines are light chips, so a mid grey rather than the solid one.
                    ["var(--mantine-color-gray-5)", t("overview.legendOthers")],
                    ["var(--mantine-color-orange-filled)", t("overview.legendSoon")],
                    ["var(--mantine-color-red-filled)", t("overview.legendOverdue")],
                ].map(([color, label]) => (
                    <Group key={color} gap={6} wrap="nowrap">
                        <ColorSwatch color={color} size={12} />
                        <Text size="xs" c="dimmed">
                            {label}
                        </Text>
                    </Group>
                ))}
            </Group>
        </Stack>
    );
}
