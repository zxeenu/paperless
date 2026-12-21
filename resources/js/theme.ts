import { Badge, createTheme, EmptyState, type MantineColorsTuple } from "@mantine/core";

/**
 * The home page's forest greens, from sage to the ink the brand is set in. Buttons and links use the
 * deep end in light and the middle in dark, where `autoContrast` gives them dark text.
 */
const forest: MantineColorsTuple = [
    "#eef3ec",
    "#dde7d9",
    "#bccfb4",
    "#98b58c",
    "#7a9f6c",
    "#5b8a4e",
    "#4a7340",
    "#3a5c33",
    "#2a4427",
    "#18231f",
];

/**
 * Dark surfaces from the home page's night palette instead of Mantine's neutral greys: text at the
 * top, then borders, raised surfaces, the page (7) and the deepest wells.
 */
const dark: MantineColorsTuple = [
    "#e3e9e1",
    "#b9c3bb",
    "#929e96",
    "#68746e",
    "#3a473f",
    "#2e3a33",
    "#1d2721",
    "#151c18",
    "#0e1411",
    "#090d0b",
];

export const theme = createTheme({
    colors: { forest, dark },
    primaryColor: "forest",
    primaryShade: { light: 8, dark: 4 },
    autoContrast: true,
    // i18n-ignore: a font stack
    fontFamily: '"Instrument Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif',
    fontSizes: { xs: "0.8125rem" },
    headings: {
        // i18n-ignore: a font stack
        fontFamily: '"Instrument Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif',
        fontWeight: "600",
    },
    defaultRadius: "md",
    components: {
        // Sentence case: capitals shout from every row, and Thaana has none to match them.
        // One look for every "nothing here": small, its icon dimmed with no circle behind it.
        EmptyState: EmptyState.extend({ defaultProps: { size: "sm" } }),
        Badge: Badge.extend({
            defaultProps: { tt: "none" },
            styles: { root: { letterSpacing: 0, fontWeight: 600 } },
        }),
    },
});
