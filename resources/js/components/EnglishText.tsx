import type { ReactNode } from "react";

/**
 * Text that stays in English, such as permission and notification names from the server.
 * It runs left to right, so its punctuation lands where it belongs on a right-to-left page,
 * while the line still sits wherever the page aligns it.
 */
export function EnglishText({ children }: { children: ReactNode }) {
    return <span dir="ltr">{children}</span>;
}
