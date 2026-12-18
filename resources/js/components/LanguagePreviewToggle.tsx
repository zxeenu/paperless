import { ActionIcon, Tooltip } from "@mantine/core";
import { IconLanguage } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { canPreviewDhivehi, language, previewLanguage } from "@/i18n";

/** Switches the interface between English and Dhivehi, in local development only. */
export default function LanguagePreviewToggle() {
    const { t } = useTranslation("layout");

    if (!canPreviewDhivehi) return null;

    const label = language === "dv" ? t("language.toEnglish") : t("language.toDhivehi");

    return (
        <Tooltip label={label} withArrow>
            <ActionIcon
                variant="default"
                size="lg"
                aria-label={label}
                onClick={() => previewLanguage(language === "dv" ? "en" : "dv")}
            >
                <IconLanguage size={18} stroke={1.5} />
            </ActionIcon>
        </Tooltip>
    );
}
