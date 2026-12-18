import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import common from "./en/common.json";
import documents from "./en/documents.json";
import layout from "./en/layout.json";

/**
 * Every interface string, by language and namespace. English is the source and the fallback: a
 * key missing from another language shows in English. One namespace per area of the app; text
 * shared across areas, such as Cancel, goes in `common`.
 */
export const resources = {
    en: { common, layout, documents },
} as const;

export const defaultNS = "common";

void i18n.use(initReactI18next).init({
    lng: "en",
    fallbackLng: "en",
    resources,
    ns: Object.keys(resources.en),
    defaultNS,
    // The resources are bundled, so they're ready before the first render.
    initAsync: false,
    // React escapes what it renders.
    interpolation: { escapeValue: false },
});

export default i18n;
