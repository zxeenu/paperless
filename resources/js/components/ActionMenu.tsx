import { router } from "@inertiajs/react";
import { ActionIcon, Button, Group, type MantineColor, Menu, Text, Tooltip } from "@mantine/core";
import { notifications } from "@mantine/notifications";
import { IconCheck, IconDots } from "@tabler/icons-react";
import { Fragment, type MouseEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import i18n from "@/i18n";

/**
 * One entry in an action menu. Whether it shows, and whether it can run, are expressions
 * of the item the menu is for, so the rules sit next to the action they govern.
 */
export interface Action<T> {
    key: string;
    label: string;
    icon: ReactNode;
    color?: MantineColor;
    /** Leaves the action out, such as when it doesn't apply to this item. */
    hidden?: (item: T) => boolean;
    /** Shows the action greyed out. Return the reason, which is shown beneath the label. */
    disabled?: (item: T) => string | false;
    /** Marks the action as the current choice, such as the active mode. */
    checked?: (item: T) => boolean;
    /** Shown beside the menu before any other action, when it shows at all. */
    primary?: boolean;
    /**
     * Also what clicking the item's row or card does (see `rowProps`). Only for an action that
     * opens a page or a panel, never one that changes anything, since a stray click runs it.
     */
    row?: boolean;
    /** The page the action opens. It's visited when run, and opens in a new tab from a row when asked. */
    href?: (item: T) => string;
    /** What the action does, for one that doesn't just open `href`. */
    run?: (item: T) => void | Promise<void>;
}

export interface ActionSection<T> {
    label?: string | ((item: T) => string);
    hidden?: (item: T) => boolean;
    /** Keeps its actions in the menu, under their heading, such as actions for platform admins. */
    menuOnly?: boolean;
    actions: Action<T>[];
}

function visibleSections<T>(sections: ActionSection<T>[], item: T) {
    return sections
        .filter((section) => !section.hidden?.(item))
        .map((section) => ({
            ...section,
            actions: section.actions.filter((action) => !action.hidden?.(item)),
        }))
        .filter((section) => section.actions.length > 0);
}

async function runAction<T>(action: Action<T>, item: T) {
    try {
        if (action.href) router.visit(action.href(item));
        else await action.run?.(item);
    } catch (error) {
        notifications.show({
            color: "red",
            title: i18n.t("actions.failed", { action: action.label }),
            message: error instanceof Error ? error.message : i18n.t("actions.tryAgain"),
        });
    }
}

/** The contents of a `Menu.Dropdown`, for menus that bring their own target. */
export function ActionMenuItems<T>({
    sections,
    item,
    emptyLabel,
}: {
    sections: ActionSection<T>[];
    item: T;
    emptyLabel?: string;
}) {
    const { t } = useTranslation();
    const visible = visibleSections(sections, item);

    if (visible.length === 0) {
        return <Menu.Label>{emptyLabel ?? t("actions.none")}</Menu.Label>;
    }

    return visible.map((section, index) => {
        const label = typeof section.label === "function" ? section.label(item) : section.label;

        return (
            <Fragment key={section.actions[0].key}>
                {index > 0 && <Menu.Divider />}
                {label && <Menu.Label>{label}</Menu.Label>}

                {section.actions.map((action) => {
                    const reason = action.disabled?.(item) || null;

                    return (
                        <Menu.Item
                            key={action.key}
                            leftSection={action.icon}
                            rightSection={
                                action.checked?.(item) ? <IconCheck size={15} /> : undefined
                            }
                            color={reason ? undefined : action.color}
                            disabled={reason !== null}
                            onClick={() => void runAction(action, item)}
                        >
                            {action.label}
                            {reason && (
                                <Text size="xs" c="dimmed">
                                    {reason}
                                </Text>
                            )}
                        </Menu.Item>
                    );
                })}
            </Fragment>
        );
    });
}

/**
 * Splits off `count` actions to show beside the menu: the primary ones first, then the rest in
 * order, except that one that can't run now gives way to one that can (a lone greyed-out button
 * says little; the menu still lists it, with its reason), though never to a red one. Sections
 * marked `menuOnly` keep theirs in the menu.
 */
function splitInline<T>(sections: ActionSection<T>[], item: T, count: number) {
    const visible = visibleSections(sections, item);
    const candidates = visible
        .filter((section) => !section.menuOnly)
        .flatMap((section) => section.actions);
    const runnable = (action: Action<T>) => !action.disabled?.(item);
    const inline = [
        ...candidates.filter((action) => action.primary && runnable(action)),
        ...candidates.filter(
            (action) => !action.primary && runnable(action) && action.color !== "red",
        ),
        ...candidates.filter((action) => action.primary && !runnable(action)),
        ...candidates.filter(
            (action) => !action.primary && (!runnable(action) || action.color === "red"),
        ),
    ].slice(0, count);

    const rest = visible
        .map((section) => ({
            ...section,
            actions: section.actions.filter((action) => !inline.includes(action)),
        }))
        .filter((section) => section.actions.length > 0);

    return { inline, rest };
}

/** An action as an icon button, named by its tooltip, with the reason it can't run beneath. */
function InlineAction<T>({ action, item }: { action: Action<T>; item: T }) {
    const reason = action.disabled?.(item) || null;
    const checked = action.checked?.(item) ?? false;

    return (
        <Tooltip
            label={
                <>
                    {action.label}
                    {reason && (
                        <Text size="xs" c="dimmed">
                            {reason}
                        </Text>
                    )}
                </>
            }
            withArrow
        >
            <ActionIcon
                variant={checked ? "light" : "subtle"}
                color={reason ? "gray" : (action.color ?? "gray")}
                size="lg"
                aria-label={action.label}
                aria-pressed={action.checked ? checked : undefined}
                // Disabled this way rather than with `disabled`, so the tooltip still says why.
                data-disabled={reason !== null || undefined}
                onClick={(event) => {
                    if (reason) {
                        event.preventDefault();
                        return;
                    }
                    void runAction(action, item);
                }}
            >
                {action.icon}
            </ActionIcon>
        </Tooltip>
    );
}

/** An action as a small button with its icon and label, for cards, where there's room for words. */
function LabelledAction<T>({ action, item }: { action: Action<T>; item: T }) {
    const reason = action.disabled?.(item) || null;
    const checked = action.checked?.(item) ?? false;

    return (
        <Tooltip label={reason} disabled={reason === null} withArrow multiline maw={260}>
            <Button
                size="xs"
                variant={checked ? "light" : "default"}
                color={reason ? "gray" : action.color}
                leftSection={action.icon}
                aria-pressed={action.checked ? checked : undefined}
                // Disabled this way rather than with `disabled`, so the tooltip still says why.
                data-disabled={reason !== null || undefined}
                onClick={(event) => {
                    if (reason) {
                        event.preventDefault();
                        return;
                    }
                    void runAction(action, item);
                }}
            >
                {action.label}
            </Button>
        </Tooltip>
    );
}

/**
 * The item's main action as a button (its `primary` one, else its first; `inline` shows more), named
 * beside its icon, and a "more actions" button that opens the rest: one button per row keeps lists
 * calm. The buttons wrap onto more lines where they need to;
 * `labelled={false}` shows icons alone, named by their tooltips, for where there's no room.
 */
export default function ActionMenu<T>({
    item,
    sections,
    label,
    inline = 1,
    labelled = true,
}: {
    item: T;
    sections: ActionSection<T>[];
    label?: string;
    inline?: number;
    labelled?: boolean;
}) {
    const { inline: shown, rest } = splitInline(sections, item, inline);

    const more = (rest.length > 0 || shown.length === 0) && (
        <MoreActions item={item} sections={rest} label={label} compact={labelled} />
    );

    if (!labelled) {
        return (
            <Group gap={2} wrap="nowrap" justify="flex-end">
                {shown.map((action) => (
                    <InlineAction key={action.key} action={action} item={item} />
                ))}
                {more}
            </Group>
        );
    }

    // The buttons wrap among themselves; the "more" button stays beside them at its own size.
    return (
        <Group gap="xs" wrap="nowrap" justify="flex-end" align="flex-start">
            {shown.length > 0 && (
                <Group gap="xs" justify="flex-end" style={{ minWidth: 0 }}>
                    {shown.map((action) => (
                        <LabelledAction key={action.key} action={action} item={item} />
                    ))}
                </Group>
            )}
            {more && <div style={{ flexShrink: 0 }}>{more}</div>}
        </Group>
    );
}

function MoreActions<T>({
    item,
    sections,
    label,
    compact,
}: {
    item: T;
    sections: ActionSection<T>[];
    label?: string;
    /** As tall as the labelled buttons beside it. */
    compact: boolean;
}) {
    const { t } = useTranslation();

    return (
        <Menu shadow="md" position="bottom-end" width={270} withinPortal>
            <Menu.Target>
                <ActionIcon
                    variant={compact ? "default" : "subtle"}
                    color="gray"
                    size={compact ? "input-xs" : "lg"}
                    aria-label={label ?? t("actions.label")}
                >
                    <IconDots size={18} stroke={1.5} />
                </ActionIcon>
            </Menu.Target>

            <Menu.Dropdown>
                <ActionMenuItems sections={sections} item={item} />
            </Menu.Dropdown>
        </Menu>
    );
}

function rowAction<T>(sections: ActionSection<T>[], item: T) {
    return visibleSections(sections, item)
        .flatMap((section) => section.actions)
        .find((candidate) => candidate.row);
}

/** The page the item's row opens, when it opens one and can now: for a link on the item's name. */
export function rowHref<T>(sections: ActionSection<T>[], item: T) {
    const action = rowAction(sections, item);
    if (!action?.href || action.disabled?.(item)) return null;
    return action.href(item);
}

/** Clicks on these, inside a row, are theirs and don't open the row. */
const CONTROLS =
    "a, button, input, textarea, select, label, [role='button'], [role='menuitem'], [role='checkbox'], [role='switch'], [role='tab']";

/**
 * Props for an item's table row or card, so that clicking it anywhere but on a control runs its
 * first visible `row` action: its page opens (in a new tab with Ctrl, ⌘ or the middle button), or
 * its panel. When that action is disabled, a small notice says why instead. The row's own link or
 * buttons stay the way to it by keyboard; this is a larger target for the pointer.
 */
export function rowProps<T>(sections: ActionSection<T>[], item: T) {
    const action = rowAction(sections, item);
    if (!action) return {};

    function open(event: MouseEvent<HTMLElement>, newTab: boolean) {
        if (!action) return;
        const target = event.target as Element;
        // Clicks in a menu or dialog the row opened reach it through React's portals.
        if (!event.currentTarget.contains(target) || target.closest(CONTROLS)) return;
        if (window.getSelection()?.isCollapsed === false) return;

        const reason = action.disabled?.(item);
        if (reason) {
            notifications.show({ title: action.label, message: reason, color: "gray" });
            return;
        }

        if (newTab) {
            if (action.href) window.open(action.href(item), "_blank", "noopener");
            return;
        }
        void runAction(action, item);
    }

    return {
        onClick: (event: MouseEvent<HTMLElement>) => open(event, event.ctrlKey || event.metaKey),
        onAuxClick: (event: MouseEvent<HTMLElement>) => {
            if (event.button === 1) open(event, true);
        },
        style: { cursor: "pointer" },
    };
}
