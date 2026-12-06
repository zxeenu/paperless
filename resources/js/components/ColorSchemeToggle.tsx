import { ActionIcon, Tooltip, useComputedColorScheme, useMantineColorScheme } from "@mantine/core";
import { IconMoon, IconSun } from "@tabler/icons-react";

export default function ColorSchemeToggle() {
    const { setColorScheme } = useMantineColorScheme();
    const computedColorScheme = useComputedColorScheme("light", { getInitialValueInEffect: false });
    const isDark = computedColorScheme === "dark";
    const label = isDark ? "Switch to light mode" : "Switch to dark mode";

    return (
        <Tooltip label={label} withArrow>
            <ActionIcon
                variant="default"
                size="lg"
                aria-label={label}
                onClick={() => setColorScheme(isDark ? "light" : "dark")}
            >
                {isDark ? <IconSun size={18} stroke={1.5} /> : <IconMoon size={18} stroke={1.5} />}
            </ActionIcon>
        </Tooltip>
    );
}
