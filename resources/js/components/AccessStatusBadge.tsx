import { Badge } from "@mantine/core";
import {
    IconBan,
    IconCircleCheck,
    IconClockHour4,
    IconClockOff,
    IconLockOff,
} from "@tabler/icons-react";
import type { components } from "@/types/api";

type GrantStatus = components["schemas"]["GrantStatus"];

const dateOnly = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });

/** Where a role assignment or direct grant stands, including when an active one lapses. */
export default function AccessStatusBadge({
    status,
    expiresAt,
}: {
    status: GrantStatus;
    expiresAt?: string | null;
}) {
    if (status === "deactivated") {
        return (
            <Badge color="gray" variant="light" leftSection={<IconBan size={12} />}>
                Deactivated
            </Badge>
        );
    }

    if (status === "expired") {
        return (
            <Badge color="gray" variant="light" leftSection={<IconClockOff size={12} />}>
                Expired
            </Badge>
        );
    }

    if (status === "not_allowed") {
        return (
            <Badge color="orange" variant="light" leftSection={<IconLockOff size={12} />}>
                Not allowed here
            </Badge>
        );
    }

    if (expiresAt) {
        return (
            <Badge color="yellow" variant="light" leftSection={<IconClockHour4 size={12} />}>
                Until {dateOnly.format(new Date(expiresAt))}
            </Badge>
        );
    }

    return (
        <Badge color="green" variant="light" leftSection={<IconCircleCheck size={12} />}>
            Active
        </Badge>
    );
}
