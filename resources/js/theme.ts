import {
    Avatar,
    alpha,
    Badge,
    type CSSVariablesResolver,
    createTheme,
    EmptyState,
    type MantineColorsTuple,
    Modal,
    virtualColor,
} from "@mantine/core";

/** The home page's forest greens, from sage to the ink the brand is set in: forest in light. */
const forestInk: MantineColorsTuple = [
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
 * Forest in dark: the same greens lifted toward sage, so a button (shade 8) is the sage the home page
 * uses at night, with dark text, and links and tints (the lighter shades) read on the dark surfaces.
 */
const forestSage: MantineColorsTuple = [
    "#f1f6ef",
    "#e3ebe0",
    "#cfdec9",
    "#b9cfb0",
    "#a9c49d",
    "#98b58c",
    "#8aab7d",
    "#82a574",
    "#7a9f6c",
    "#6a8f5c",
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

// i18n-ignore: a font stack
export const FONT_STACK =
    '"Instrument Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';

export const theme = createTheme({
    // A virtual colour, so `forest` is ink in light and sage in dark while every other colour (red,
    // orange, teal) keeps Mantine's own shade 8 in both: one shade for all had made dark mode's red
    // buttons pastel and its notices solid blocks.
    colors: {
        forestInk,
        forestSage,
        forest: virtualColor({ name: "forest", light: "forestInk", dark: "forestSage" }),
        dark,
    },
    primaryColor: "forest",
    primaryShade: 8,
    autoContrast: true,
    fontFamily: FONT_STACK,
    fontSizes: { xs: "0.8125rem" },
    headings: {
        fontFamily: FONT_STACK,
        fontWeight: "600",
    },
    defaultRadius: "md",
    components: {
        // Centred, where the eye already is: at the top, a two-line confirm sat far from the button
        // that opened it, under the header. A tall form scrolls inside the dialog instead.
        // A big dialog (a form, a picker, the signature pad) fills a phone's screen, with `app.css`;
        // a short confirm stays a card over the page.
        Modal: Modal.extend({
            defaultProps: { centered: true },
            classNames: (_theme, props) => ({
                root: props.size === "lg" || props.size === "xl" ? "phone-full-screen" : "",
            }),
        }),
        // Brand-tinted initials: Mantine's grey circle vanished against the cream header.
        Avatar: Avatar.extend({ defaultProps: { color: "forest" } }),
        // One look for every "nothing here": small, its icon dimmed with no circle behind it.
        EmptyState: EmptyState.extend({ defaultProps: { size: "sm" } }),
        // Sentence case: capitals shout from every row, and Thaana has none to match them.
        Badge: Badge.extend({
            defaultProps: { tt: "none" },
            styles: { root: { letterSpacing: 0, fontWeight: 600 } },
        }),
    },
});

/**
 * In dark mode Mantine 8 draws a colour's tint (notices, light buttons and badges, the selected nav
 * item) as a solid block darkened from its deepest shade, which made an orange notice a slab of
 * rust. This makes each a see-through wash of the colour over the dark surface, its text lightly
 * tinted, as Mantine 7 had it. Light mode keeps Mantine's own.
 */
export const cssVariablesResolver: CSSVariablesResolver = (resolved) => ({
    variables: {},
    light: {},
    dark: Object.fromEntries(
        Object.entries(resolved.colors).flatMap(([name, shades]) => {
            // The surfaces, and forest's two halves, which `forest` itself covers.
            if (["dark", "forestInk", "forestSage"].includes(name)) return [];
            const tuple = name === "forest" ? forestSage : shades;
            return [
                [`--mantine-color-${name}-light`, alpha(tuple[6], 0.15)],
                [`--mantine-color-${name}-light-hover`, alpha(tuple[6], 0.22)],
                [`--mantine-color-${name}-light-color`, tuple[2]],
            ];
        }),
    ),
});
