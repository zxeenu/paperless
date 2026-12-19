import { Link } from "@inertiajs/react";
import { Alert, Anchor, Text } from "@mantine/core";
import { IconWorldPin } from "@tabler/icons-react";
import { useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { deviceTimeZone, getDisplayTimeZone } from "@/lib/format";
import { url } from "@/lib/url";

/** A zone's offset from UTC now, such as `GMT+5`. */
function offsetOf(timeZone: string): string {
    const part = new Intl.DateTimeFormat("en", { timeZone, timeZoneName: "shortOffset" })
        .formatToParts(new Date())
        .find((piece) => piece.type === "timeZoneName");
    return part?.value ?? timeZone;
}

function wasDismissed(key: string): boolean {
    if (typeof window === "undefined") return true;
    try {
        return window.localStorage.getItem(key) === "dismissed";
    } catch {
        return false;
    }
}

/**
 * Says when times are shown in a timezone other than this device's, so nobody misreads them.
 * Dismissed until either timezone changes.
 */
export default function TimeZoneNotice() {
    const { t } = useTranslation("layout");
    const { timezone, organization_timezone: organizationZone } = useSharedPageProps();
    const shown = timezone ?? getDisplayTimeZone();
    const key = `paperless.timezone-notice.${shown}.${deviceTimeZone}`;
    const [dismissed, setDismissed] = useState(() => wasDismissed(key));

    // Names can differ for the same clock (two names for one zone); only a different time matters.
    const shownOffset = offsetOf(shown);
    const deviceOffset = offsetOf(deviceTimeZone);
    if (!timezone || dismissed || shownOffset === deviceOffset) return null;

    const whose = shown === organizationZone ? t("timezone.organizations") : t("timezone.chosen");

    return (
        <Alert
            color="blue"
            variant="light"
            icon={<IconWorldPin size={18} />}
            withCloseButton
            closeButtonLabel={t("dismiss", { ns: "common" })}
            onClose={() => {
                try {
                    window.localStorage.setItem(key, "dismissed");
                } catch {
                    // Without storage it comes back on the next page; that's fine.
                }
                setDismissed(true);
            }}
            mb="md"
        >
            <Text size="sm">
                <Trans
                    t={t}
                    i18nKey="timezone.notice"
                    values={{
                        shown,
                        shownOffset,
                        whose,
                        device: deviceTimeZone,
                        deviceOffset,
                    }}
                    components={{
                        settings: <Anchor component={Link} href={url.GET("/settings")} size="sm" />,
                    }}
                />
            </Text>
        </Alert>
    );
}
