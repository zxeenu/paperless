import { ActionIcon, Box, Group, Marquee, Text, VisuallyHidden } from "@mantine/core";
import { useElementSize, useReducedMotion } from "@mantine/hooks";
import { IconInfoCircle, IconPlayerPause, IconPlayerPlay } from "@tabler/icons-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";

/** The strip's height, which the signed-in header grows by while there's a banner. */
export const PLATFORM_BANNER_HEIGHT = 32;

const BANNER_COLOR = "#e9dcb4";
const BANNER_INK = "#18231f";

export function usePlatformBanner() {
    return useSharedPageProps().banner ?? null;
}

/** How fast an overflowing banner scrolls, in pixels a second: slow enough to read as it passes. */
const SCROLL_SPEED = 40;
const SCROLL_GAP = 64;

/** Whether text starts in a right-to-left script (Hebrew to Thaana), as `dir="auto"` decides. */
const startsRightToLeft = (text: string) => /^[^\p{L}]*[\u0590-\u08ff]/u.test(text);

/**
 * The platform's banner (the `banner` platform setting), across the top of every page while it's
 * set. Platform admins write it, in whatever language, so it runs in its own direction. When it's
 * longer than the screen is wide, as on a phone, it scrolls past, towards where it's read from,
 * with a button to stop it; it stays still, cut short, for people who ask for less motion.
 */
export default function PlatformBanner() {
    const { t } = useTranslation("common");
    const banner = usePlatformBanner();
    const reduceMotion = useReducedMotion();
    const [paused, setPaused] = useState(false);
    const space = useElementSize();
    const text = useElementSize();

    if (!banner) return null;

    const overflows = text.width > 0 && space.width > 0 && text.width > space.width;
    const scrolls = overflows && !reduceMotion;

    return (
        <Group
            h={PLATFORM_BANNER_HEIGHT}
            px="md"
            gap="xs"
            justify="center"
            wrap="nowrap"
            // A notice, not an action: apart from the green the app's buttons and links are in.
            bg={BANNER_COLOR}
            c={BANNER_INK}
            role="note"
        >
            <IconInfoCircle size={16} style={{ flexShrink: 0 }} />
            <Box
                ref={space.ref}
                pos="relative"
                miw={0}
                style={{ flex: scrolls ? 1 : "0 1 auto", overflow: "hidden" }}
            >
                {/* Its whole width on one line, measured to tell whether it fits. */}
                <Text
                    ref={text.ref}
                    size="sm"
                    fw={500}
                    pos="absolute"
                    aria-hidden
                    style={{ visibility: "hidden", whiteSpace: "nowrap", pointerEvents: "none" }}
                >
                    {banner}
                </Text>
                {scrolls ? (
                    <>
                        <VisuallyHidden>{banner}</VisuallyHidden>
                        <Marquee
                            aria-hidden
                            // The copies run in a line from the left, whatever the page's direction.
                            dir="ltr"
                            reverse={startsRightToLeft(banner)}
                            repeat={2}
                            gap={SCROLL_GAP}
                            duration={((text.width + SCROLL_GAP) / SCROLL_SPEED) * 1000}
                            fadeEdgeColor={BANNER_COLOR}
                            fadeEdgeSize="1.5rem"
                            pauseOnHover
                            styles={{
                                content: { animationPlayState: paused ? "paused" : undefined },
                            }}
                        >
                            <Text size="sm" fw={500} dir="auto" style={{ whiteSpace: "nowrap" }}>
                                {banner}
                            </Text>
                        </Marquee>
                    </>
                ) : (
                    <Text size="sm" fw={500} lineClamp={1} dir="auto" title={banner}>
                        {banner}
                    </Text>
                )}
            </Box>
            {scrolls && (
                <ActionIcon
                    // The banner is the same in light and dark, so its button keeps the banner's ink.
                    variant="transparent"
                    c={BANNER_INK}
                    size="sm"
                    onClick={() => setPaused((current) => !current)}
                    aria-label={paused ? t("banner.play") : t("banner.pause")}
                    style={{ flexShrink: 0 }}
                >
                    {paused ? <IconPlayerPlay size={14} /> : <IconPlayerPause size={14} />}
                </ActionIcon>
            )}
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
