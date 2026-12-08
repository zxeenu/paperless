import { CopyButton, Text, Tooltip, UnstyledButton } from "@mantine/core";

/** A document's id, small and monospaced under its name; clicking copies it. */
export default function DocumentId({ id }: { id: string }) {
    return (
        <CopyButton value={id} timeout={1500}>
            {({ copied, copy }) => (
                <Tooltip label={copied ? "Copied" : "Copy document ID"} withArrow openDelay={300}>
                    <UnstyledButton
                        onClick={(event) => {
                            event.stopPropagation();
                            copy();
                        }}
                        aria-label={`Copy document ID ${id}`}
                        style={{ display: "block", maxWidth: "100%" }}
                    >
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
                    </UnstyledButton>
                </Tooltip>
            )}
        </CopyButton>
    );
}
