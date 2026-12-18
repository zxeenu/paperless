import { ActionIcon, Tooltip, useComputedColorScheme, useMantineColorScheme } from "@mantine/core";
import { IconMoon, IconSun } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";

export default function ColorSchemeToggle() {
    const { t } = useTranslation();
    const { setColorScheme } = useMantineColorScheme();
    const computedColorScheme = useComputedColorScheme("light", { getInitialValueInEffect: false });
    const isDark = computedColorScheme === "dark";
    const label = isDark ? t("colorScheme.toLight") : t("colorScheme.toDark");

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
