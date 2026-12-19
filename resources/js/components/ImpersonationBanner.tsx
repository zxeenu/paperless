import { router } from "@inertiajs/react";
import { Button, Group, Text } from "@mantine/core";
import { IconUserShare } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";

/** The strip's height, which the header grows by while impersonating. */
export const IMPERSONATION_BANNER_HEIGHT = 40;

export function useImpersonating() {
    return Boolean(useSharedPageProps().impersonator_name);
}

/** Keeps an impersonating user aware of who they're acting as, and lets them switch back. */
export default function ImpersonationBanner() {
    const { t } = useTranslation("layout");
    const { impersonator_name: impersonator, user_name: userName } = useSharedPageProps();

    if (!impersonator) return null;

    return (
        <Group
            h={IMPERSONATION_BANNER_HEIGHT}
            px="md"
            gap="xs"
            justify="space-between"
            wrap="nowrap"
            bg="orange.6"
            c="white"
            role="status"
        >
            <Group gap="xs" wrap="nowrap" style={{ minWidth: 0 }}>
                <IconUserShare size={18} style={{ flexShrink: 0 }} />
                <Text size="sm" fw={500} lineClamp={1}>
                    {t("impersonation.acting", {
                        name: userName ?? t("impersonation.anotherUser"),
                    })}
                    <Text span size="sm" visibleFrom="sm" inherit fw={400}>
                        {t("impersonation.doneAsThem")}
                    </Text>
                </Text>
            </Group>
            <Button
                size="compact-xs"
                variant="white"
                color="orange"
                style={{ flexShrink: 0 }}
                onClick={() => router.delete(url.DELETE("/impersonation"))}
            >
                {t("impersonation.switchBack")}
                <Text span size="xs" visibleFrom="sm" inherit>
                    {t("impersonation.toWhom", { name: impersonator })}
                </Text>
            </Button>
        </Group>
    );
}
