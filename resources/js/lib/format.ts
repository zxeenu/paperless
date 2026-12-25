import dayjs from "dayjs";
import "dayjs/locale/dv";
import timezonePlugin from "dayjs/plugin/timezone";
import utc from "dayjs/plugin/utc";
import { language, THAANA_LETTERS } from "@/i18n";

dayjs.extend(utc);
dayjs.extend(timezonePlugin);

/** Dhivehi's day, time, and day and time, as dayjs's Dhivehi locale writes them (`LL`, `LT`, `LLL`). */
// i18n-ignore: dayjs format patterns, not words people read
const DHIVEHI = { day: "D MMMM YYYY", time: "HH:mm", dateTime: "D MMMM YYYY HH:mm" };

/**
 * `value` in Dhivehi, on the display timezone's clock, with dayjs's Dhivehi month names, as browsers
 * have no Dhivehi dates of their own. `null` on an English page.
 */
function dhivehi(value: string, pattern: keyof typeof DHIVEHI, zone = false): string | null {
    if (language !== "dv") return null;
    const timeZone = getDisplayTimeZone();
    const formatted = dayjs(value).tz(timeZone).locale("dv").format(DHIVEHI[pattern]);
    if (!zone) return formatted;
    const name = new Intl.DateTimeFormat("en", { timeZone, timeZoneName: "short" })
        .formatToParts(new Date(value))
        .find((part) => part.type === "timeZoneName")?.value;
    return name ? `${formatted} ${name}` : formatted;
}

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
    const inDhivehi = dhivehi(value, "dateTime", namesZone());
    if (inDhivehi) return inDhivehi;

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
    const inDhivehi = dhivehi(value, "day");
    if (inDhivehi) return inDhivehi;

    return new Intl.DateTimeFormat(undefined, {
        dateStyle: "medium",
        timeZone: getDisplayTimeZone(),
    }).format(new Date(value));
}

/** The time of day, in the display timezone, such as `4:30 PM`. */
export function formatTime(value: string): string {
    const inDhivehi = dhivehi(value, "time");
    if (inDhivehi) return inDhivehi;
    return new Intl.DateTimeFormat(undefined, {
        timeStyle: "short",
        timeZone: getDisplayTimeZone(),
    }).format(new Date(value));
}

/** A size in the largest unit it reaches, to one decimal at most: `512 B`, `1.5 MB`, `10 GB`. */
export function formatBytes(bytes: number | null | undefined): string {
    if (bytes === null || bytes === undefined) return "—";

    const units = ["B", "KB", "MB", "GB", "TB"];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit += 1;
    }

    return `${unit === 0 ? value : Number(value.toFixed(1))} ${units[unit]}`;
}

/** A time as `YYYY-MM-DD HH:mm:ss` on the display timezone's clock, as calendars take it. */
export function toDisplayDateTime(value: string | Date): string {
    const parts = Object.fromEntries(
        new Intl.DateTimeFormat("en-CA", {
            year: "numeric",
            month: "2-digit",
            day: "2-digit",
            hour: "2-digit",
            minute: "2-digit",
            second: "2-digit",
            hourCycle: "h23",
            timeZone: getDisplayTimeZone(),
        })
            .formatToParts(new Date(value))
            .map((part) => [part.type, part.value]),
    );

    return `${parts.year}-${parts.month}-${parts.day} ${parts.hour}:${parts.minute}:${parts.second}`;
}

/**
 * How a line of text runs: right to left if it has any Thaana, else left to right. On a Dhivehi
 * page, a line that's only English, such as a name and an email, then reads and sits as English.
 */
export function directionOf(text: string): "ltr" | "rtl" {
    return THAANA_LETTERS.test(text) ? "rtl" : "ltr";
}
