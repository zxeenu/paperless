import { notifications } from "@mantine/notifications";
import { IconAlertCircle, IconAlertTriangle, IconInfoCircle } from "@tabler/icons-react";
import type { components } from "@/types/api";

/** A notification from the server, in a response's `message` field or over Reverb. */
export type ServerMessage = components["schemas"]["Message"];

const APPEARANCE = {
    info: { color: "blue", Icon: IconInfoCircle },
    warning: { color: "yellow", Icon: IconAlertTriangle },
    error: { color: "red", Icon: IconAlertCircle },
} satisfies Record<ServerMessage["type"], unknown>;

export function isServerMessage(value: unknown): value is ServerMessage {
    if (typeof value !== "object" || value === null) return false;

    const candidate = value as Record<string, unknown>;

    return (
        typeof candidate.message === "string" &&
        typeof candidate.type === "string" &&
        candidate.type in APPEARANCE
    );
}

export function showServerMessage({ type, title, message }: ServerMessage) {
    const { color, Icon } = APPEARANCE[type];

    notifications.show({
        color,
        title: title ?? undefined,
        message,
        icon: <Icon size={18} />,
        // Errors stay until dismissed, so they aren't missed.
        autoClose: type === "error" ? false : 5000,
    });
}
