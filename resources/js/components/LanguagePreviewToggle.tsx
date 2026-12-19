import { ActionIcon, Tooltip } from "@mantine/core";
import { IconLanguage } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { canChooseLanguage, language, previewLanguage } from "@/i18n";

/**
 * Switches the interface between English and Dhivehi, in local development only and never on the
 * platform's pages.
 */
export default function LanguagePreviewToggle() {
    const { t } = useTranslation("layout");

    if (!canChooseLanguage) return null;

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
