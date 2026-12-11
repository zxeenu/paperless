/** The device's own timezone, such as `Indian/Maldives`. */
export const deviceTimeZone = Intl.DateTimeFormat().resolvedOptions().timeZone;

/**
 * The timezone times are shown in: the signed-in person's (their own choice, else their
 * organization's), set by the app's layout from the shared props. The device's until then.
 */
let displayTimeZone: string | undefined;

export function setDisplayTimeZone(zone: string | null | undefined) {
    displayTimeZone = zone ?? undefined;
}

export function getDisplayTimeZone(): string {
    return displayTimeZone ?? deviceTimeZone;
}

/** Whether times need their zone named: they're shown in a zone the device isn't in. */
function namesZone(): boolean {
    return getDisplayTimeZone() !== deviceTimeZone;
}

/** A date and time, in the display timezone, naming the zone when it isn't the device's. */
export function formatDate(value: string | null | undefined): string {
    if (!value) return "—";

    const timeZone = getDisplayTimeZone();
    // `dateStyle` can't be combined with `timeZoneName`, so the parts are spelled out then.
    const options: Intl.DateTimeFormatOptions = namesZone()
        ? {
              year: "numeric",
              month: "short",
              day: "numeric",
              hour: "numeric",
              minute: "2-digit",
              timeZoneName: "short",
              timeZone,
          }
        : { dateStyle: "medium", timeStyle: "short", timeZone };

    return new Intl.DateTimeFormat(undefined, options).format(new Date(value));
}

/** The calendar day of a time, in the display timezone. */
export function formatDay(value: string | null | undefined): string {
    if (!value) return "—";

    return new Intl.DateTimeFormat(undefined, {
        dateStyle: "medium",
        timeZone: getDisplayTimeZone(),
    }).format(new Date(value));
}

export function formatBytes(bytes: number | null | undefined): string {
    if (bytes === null || bytes === undefined) return "—";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;

    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
