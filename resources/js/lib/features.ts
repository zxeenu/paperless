import i18n from "@/i18n";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type LastChange = components["schemas"]["LastChange"];

/** When a feature was last switched and by whom ("Switched … by …"), or that it never was. */
export function describeChange(change: LastChange | null | undefined) {
    if (!change) return i18n.t("platform:index.neverSwitched");

    return i18n.t("platform:index.switched", {
        at: formatDate(change.at),
        by: change.by_name ?? i18n.t("platform:index.theConsole"),
    });
}
