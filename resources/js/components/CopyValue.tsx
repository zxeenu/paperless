import { ActionIcon, CopyButton, Tooltip } from "@mantine/core";
import { IconCheck, IconCopy } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";

/** A small icon beside a value, such as an email address, that copies it. `label` names what it is. */
export default function CopyValue({ value, label }: { value: string; label: string }) {
    const { t } = useTranslation();

    return (
        <CopyButton value={value} timeout={1500}>
            {({ copied, copy }) => (
                <Tooltip
                    label={copied ? t("copy.copied") : t("copy.copyLabel", { label })}
                    withArrow
                    openDelay={300}
                >
                    <ActionIcon
                        size="xs"
                        variant="subtle"
                        color={copied ? "teal" : "gray"}
                        onClick={(event) => {
                            event.stopPropagation();
                            copy();
                        }}
                        aria-label={t("copy.copyValue", { label, value })}
                    >
                        {copied ? <IconCheck size={12} /> : <IconCopy size={12} />}
                    </ActionIcon>
                </Tooltip>
            )}
        </CopyButton>
    );
}
