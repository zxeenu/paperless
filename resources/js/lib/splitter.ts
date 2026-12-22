/**
 * Styles for a Splitter between two side-by-side panes on a page that scrolls: a clear gap with a
 * grip that stays in the middle of the window, and panes that let their content overflow, so a
 * sticky panel keeps sticking as the page scrolls.
 */
export const paneSplitterStyles = {
    handle: { backgroundColor: "transparent", alignItems: "flex-start" },
    thumb: { position: "sticky", top: "calc(50vh - 1.875rem)" },
    pane: { overflow: "visible", minWidth: 0 },
} as const;
