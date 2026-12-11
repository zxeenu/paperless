import { CopyButton, Group, Text, Tooltip, UnstyledButton } from "@mantine/core";
import { IconCheck, IconCopy } from "@tabler/icons-react";

/**
 * An id, small and monospaced under its name; clicking copies it. `label` names what it identifies,
 * and `icon` shows a copy icon beside it, where people are expected to share it.
 */
export default function DocumentId({
    id,
    label = "document ID",
    icon = false,
}: {
    id: string;
    label?: string;
    icon?: boolean;
}) {
    return (
        <CopyButton value={id} timeout={1500}>
            {({ copied, copy }) => (
                <Tooltip label={copied ? "Copied" : `Copy ${label}`} withArrow openDelay={300}>
                    <UnstyledButton
                        onClick={(event) => {
                            event.stopPropagation();
                            copy();
                        }}
                        aria-label={`Copy ${label} ${id}`}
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
