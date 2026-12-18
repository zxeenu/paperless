import { CopyButton, Group, Text, Tooltip, UnstyledButton } from "@mantine/core";
import { IconCheck, IconCopy } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";

/**
 * An id, small and monospaced under its name; clicking copies it. `label` names what it identifies,
 * and `icon` shows a copy icon beside it, where people are expected to share it.
 */
export default function DocumentId({
    id,
    label,
    icon = false,
}: {
    id: string;
    label?: string;
    icon?: boolean;
}) {
    const { t } = useTranslation();
    const named = label ?? t("copy.documentId");

    return (
        <CopyButton value={id} timeout={1500}>
            {({ copied, copy }) => (
                <Tooltip
                    label={copied ? t("copy.copied") : t("copy.copyLabel", { label: named })}
                    withArrow
                    openDelay={300}
                >
                    <UnstyledButton
                        onClick={(event) => {
                            event.stopPropagation();
                            copy();
                        }}
                        aria-label={t("copy.copyValue", { label: named, value: id })}
                        style={{ display: "block", maxWidth: "100%" }}
                    >
                        <Group gap={4} wrap="nowrap">
                            <Text
                                component="span"
                                size="xs"
                                c={copied ? "teal" : "dimmed"}
                                ff="monospace"
                                truncate
                                display="block"
                            >
                                {id}
                            </Text>
                            {icon &&
                                (copied ? (
                                    <IconCheck size={14} color="var(--mantine-color-teal-6)" />
                                ) : (
                                    <IconCopy size={14} color="var(--mantine-color-dimmed)" />
                                ))}
                        </Group>
                    </UnstyledButton>
                </Tooltip>
            )}
        </CopyButton>
    );
}
