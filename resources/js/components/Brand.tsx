import { Box, Group, Text } from "@mantine/core";
import type { CSSProperties } from "react";

/** The public pages' palette: set by `brandPalette`, read through these variables. */
export const ink = "var(--landing-ink)";
export const muted = "var(--landing-muted)";
export const paper = "var(--landing-paper)";
export const green = "#b9e4a6";
export const fixedInk = "#18231f"; // for surfaces that stay light in both themes

/** The variables behind the palette, for the light or dark theme. */
export function brandPalette(isDark: boolean): CSSProperties {
    return {
        "--landing-ink": isDark ? "#edf2eb" : "#18231f",
        "--landing-ink-hover": isDark ? "#ffffff" : "#2c3a34",
        "--landing-muted": isDark ? "#aab5ad" : "#68746e",
        "--landing-paper": isDark ? "#151c18" : "#f6f7f2",
        "--landing-border": isDark ? "#344139" : "#e5e9e1",
        "--landing-soft": isDark ? "#202a23" : "#f0f2eb",
        "--landing-section": isDark ? "#1d2721" : "#eef1e9",
        "--landing-deep": isDark ? "#0e1411" : "#18231f",
        "--landing-card": isDark ? "#1a231e" : "#fbfcf9",
        "--landing-card-inner": isDark ? "#222d26" : "#ffffff",
    } as CSSProperties;
}

export const solidButton = {
    "--button-bg": "var(--landing-ink)",
    "--button-hover": "var(--landing-ink-hover)",
    "--button-color": "var(--landing-paper)",
} as CSSProperties;

export const ghostButton = {
    "--button-color": "var(--landing-ink)",
    "--button-hover": "var(--landing-soft)",
} as CSSProperties;

export function Wordmark({ light = false }: { light?: boolean }) {
    return (
        <Group gap={10} wrap="nowrap">
            <Box
                w={34}
                h={34}
                style={{
                    display: "grid",
                    placeItems: "center",
                    borderRadius: 10,
                    background: light ? green : ink,
                    color: light ? fixedInk : paper,
                    fontSize: 17,
                    fontWeight: 800,
                    letterSpacing: "-0.08em",
                }}
            >
                {/* i18n-ignore: the wordmark */}
                p.
            </Box>
            <Text fw={750} fz={20} c={light ? "#fff" : ink} style={{ letterSpacing: "-0.045em" }}>
                {/* i18n-ignore: the wordmark */}
                paperless
            </Text>
        </Group>
    );
}
