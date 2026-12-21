import { Box, Group, Text } from "@mantine/core";
import { IconInfoCircle } from "@tabler/icons-react";
import type { ReactNode } from "react";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";

/** The strip's height, which the signed-in header grows by while there's a banner. */
export const PLATFORM_BANNER_HEIGHT = 32;

export function usePlatformBanner() {
    return useSharedPageProps().banner ?? null;
}

/**
 * The platform's banner (the `banner` platform setting), across the top of every page while it's
 * set. Platform admins write it, in whatever language, so it runs in its own direction.
 */
export default function PlatformBanner() {
    const banner = usePlatformBanner();

    if (!banner) return null;

    return (
        <Group
            h={PLATFORM_BANNER_HEIGHT}
            px="md"
            gap="xs"
            justify="center"
            wrap="nowrap"
            // A notice, not an action: apart from the green the app's buttons and links are in.
            bg="#e9dcb4"
            c="#18231f"
            role="note"
        >
            <IconInfoCircle size={16} style={{ flexShrink: 0 }} />
            <Text size="sm" fw={500} lineClamp={1} dir="auto" title={banner}>
                {banner}
            </Text>
        </Group>
    );
}

/**
 * The layout for pages that bring their own, such as sign-in: the banner above them. The page sits
 * in its own positioned box, so its corner buttons (`pos="absolute"`) are placed below the banner
 * rather than over it.
 */
export function PublicLayout({ children }: { children: ReactNode }) {
    return (
        <>
            <PlatformBanner />
            <Box pos="relative">{children}</Box>
        </>
    );
}
