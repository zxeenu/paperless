import { ActionIcon, type MantineColor, Menu, Text } from "@mantine/core";
import { notifications } from "@mantine/notifications";
import { IconCheck, IconDots } from "@tabler/icons-react";
import { Fragment, type ReactNode } from "react";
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
    run: (item: T) => void | Promise<void>;
}

export interface ActionSection<T> {
    label?: string | ((item: T) => string);
    hidden?: (item: T) => boolean;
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
        await action.run(item);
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

/** A "more actions" button that opens the item's actions. */
export default function ActionMenu<T>({
    item,
    sections,
    label,
}: {
    item: T;
    sections: ActionSection<T>[];
    label?: string;
}) {
    const { t } = useTranslation();

    return (
        <Menu shadow="md" position="bottom-end" width={270} withinPortal>
            <Menu.Target>
                <ActionIcon
                    variant="subtle"
                    color="gray"
                    size="lg"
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
