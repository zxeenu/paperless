import { Box, Drawer, Stack, useComputedColorScheme } from "@mantine/core";
import { useMediaQuery } from "@mantine/hooks";
import type { CSSProperties, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { brandPalette, ink, paper } from "@/components/Brand";
import VerifyPanel, {
    VerifyChecker,
    VerifyHeading,
    VerifyPoints,
    VerifySignedInLink,
} from "@/components/VerifyPanel";

const duration = 420;
const overlayZ = 200;

/**
 * The PDF checker over the landing page, opening like a window: one half slides in from each
 * side and they meet in the middle, what it's for on one and the checker on the other. Too narrow
 * for halves, it's one drawer from the bottom instead.
 */
export default function VerifyShutters({
    opened,
    onClose,
}: {
    opened: boolean;
    onClose: () => void;
}) {
    const { t } = useTranslation("public");
    const scheme = useComputedColorScheme("light", { getInitialValueInEffect: false });
    const wide = useMediaQuery("(min-width: 62em)", true);

    const surface = (background: string, seam: "left" | "right" | null) =>
        ({
            ...brandPalette(scheme === "dark"),
            background,
            color: ink,
            ...(seam && {
                [`border${seam === "left" ? "Left" : "Right"}`]: "1px solid var(--landing-border)",
            }),
        }) as CSSProperties;

    const inside = (children: ReactNode) => (
        <Box data-mantine-color-scheme={scheme} h="100%">
            {children}
        </Box>
    );

    if (!wide) {
        return (
            <Drawer
                opened={opened}
                onClose={onClose}
                position="bottom"
                size="92%"
                aria-label={t("verifyPdf.title")}
                styles={{
                    content: { ...surface(paper, null), borderRadius: "24px 24px 0 0" },
                    header: { background: paper },
                    close: { color: ink },
                }}
            >
                {inside(<VerifyPanel />)}
            </Drawer>
        );
    }

    const transition = { duration, timingFunction: "cubic-bezier(.2, .8, .2, 1)" };

    return (
        <>
            {/*
             * The half that says what it's for: no overlay or focus of its own, the other has both.
             * It sits above that overlay, which would otherwise blur it.
             */}
            <Drawer
                opened={opened}
                onClose={onClose}
                position="left"
                zIndex={overlayZ + 1}
                size="50%"
                withOverlay={false}
                withCloseButton={false}
                trapFocus={false}
                closeOnEscape={false}
                transitionProps={transition}
                styles={{
                    content: {
                        // See-through, the page behind blurred by this half alone, so its own text stays sharp.
                        ...surface(
                            "color-mix(in srgb, var(--landing-section) 68%, transparent)",
                            "right",
                        ),
                        backdropFilter: "blur(18px) saturate(1.2)",
                        WebkitBackdropFilter: "blur(18px) saturate(1.2)",
                    },
                    body: { height: "100%" },
                }}
            >
                {/* The halves cover the page, so this half stands in for clicking outside. */}
                <Box
                    h="100%"
                    w="100%"
                    onClick={() => {
                        if (!window.getSelection()?.toString()) onClose();
                    }}
                >
                    {inside(
                        <Stack
                            gap={48}
                            justify="center"
                            h="100%"
                            w="100%"
                            maw={560}
                            px="xl"
                            py={48}
                            mx="auto"
                        >
                            <VerifyHeading centered={false} />
                            <VerifyPoints stacked />
                        </Stack>,
                    )}
                </Box>
            </Drawer>

            <Drawer
                opened={opened}
                onClose={onClose}
                position="right"
                zIndex={overlayZ}
                size="50%"
                aria-label={t("verifyPdf.title")}
                transitionProps={transition}
                overlayProps={{ backgroundOpacity: 0.45, blur: 3 }}
                styles={{
                    content: surface(paper, "left"),
                    header: { background: "transparent", position: "absolute", insetInlineEnd: 0 },
                    body: { height: "100%" },
                    close: { color: ink },
                }}
            >
                {inside(
                    <Stack
                        gap="xl"
                        justify="center"
                        h="100%"
                        w="100%"
                        maw={600}
                        px="xl"
                        py={48}
                        mx="auto"
                    >
                        <VerifyChecker />
                        <VerifySignedInLink />
                    </Stack>,
                )}
            </Drawer>
        </>
    );
}
