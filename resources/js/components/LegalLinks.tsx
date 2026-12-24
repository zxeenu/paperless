import { Anchor, Group } from "@mantine/core";
import { useTranslation } from "react-i18next";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";

/**
 * Links to the terms of service and privacy policy, for the foot of pages: only those with a
 * version in force, so none leads to a page with nothing on it.
 */
export default function LegalLinks({ c, justify }: { c?: string; justify?: "center" }) {
    const { t } = useTranslation("public");
    const inForce = useSharedPageProps().legal_documents ?? [];
    const link = (kind: string) => url.GET("/legal/{kind}", { params: { path: { kind } } });
    if (inForce.length === 0) return null;

    return (
        <Group gap="md" justify={justify}>
            {inForce.includes("terms") && (
                <Anchor size="xs" href={link("terms")} c={c ?? "dimmed"}>
                    {t("legal.termsOfService")}
                </Anchor>
            )}
            {inForce.includes("privacy") && (
                <Anchor size="xs" href={link("privacy")} c={c ?? "dimmed"}>
                    {t("legal.privacyPolicy")}
                </Anchor>
            )}
        </Group>
    );
}
