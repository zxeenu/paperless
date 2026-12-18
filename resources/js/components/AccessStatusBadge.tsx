import { Badge } from "@mantine/core";
import {
    IconBan,
    IconCircleCheck,
    IconClockHour4,
    IconClockOff,
    IconLockOff,
} from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { formatDay } from "@/lib/format";
import type { components } from "@/types/api";

type GrantStatus = components["schemas"]["GrantStatus"];

/** Where a role assignment or direct grant stands, including when an active one lapses. */
export default function AccessStatusBadge({
    status,
    expiresAt,
}: {
    status: GrantStatus;
    expiresAt?: string | null;
}) {
    const { t } = useTranslation("users");

    if (status === "deactivated") {
        return (
            <Badge color="gray" variant="light" leftSection={<IconBan size={12} />}>
                {t("accessStatusBadge.deactivated")}
            </Badge>
        );
    }

    if (status === "expired") {
        return (
            <Badge color="gray" variant="light" leftSection={<IconClockOff size={12} />}>
                {t("accessStatusBadge.expired")}
            </Badge>
        );
    }

    if (status === "not_allowed") {
        return (
            <Badge color="orange" variant="light" leftSection={<IconLockOff size={12} />}>
                {t("accessStatusBadge.notAllowedHere")}
            </Badge>
        );
    }

    if (expiresAt) {
        return (
            <Badge color="yellow" variant="light" leftSection={<IconClockHour4 size={12} />}>
                {t("accessStatusBadge.until", { expiresAt: formatDay(expiresAt) })}
            </Badge>
        );
    }

    return (
        <Badge color="green" variant="light" leftSection={<IconCircleCheck size={12} />}>
            {t("accessStatusBadge.active")}
        </Badge>
    );
}
