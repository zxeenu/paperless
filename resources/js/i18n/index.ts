import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import dvCommon from "./dv/common.json";
import dvDocuments from "./dv/documents.json";
import dvFolders from "./dv/folders.json";
import dvGroups from "./dv/groups.json";
import dvLayout from "./dv/layout.json";
import dvNotifications from "./dv/notifications.json";
import dvOrganization from "./dv/organization.json";
import dvOverview from "./dv/overview.json";
import dvPublic from "./dv/public.json";
import dvRoles from "./dv/roles.json";
import dvSettings from "./dv/settings.json";
import dvSignatures from "./dv/signatures.json";
import dvUsers from "./dv/users.json";
import dvWorkflows from "./dv/workflows.json";
import common from "./en/common.json";
import documents from "./en/documents.json";
import folders from "./en/folders.json";
import groups from "./en/groups.json";
import layout from "./en/layout.json";
import notifications from "./en/notifications.json";
import organization from "./en/organization.json";
import overview from "./en/overview.json";
import platform from "./en/platform.json";
import publicPages from "./en/public.json";
import roles from "./en/roles.json";
import settings from "./en/settings.json";
import signatures from "./en/signatures.json";
import users from "./en/users.json";
import workflows from "./en/workflows.json";

/**
 * Every interface string, by language and namespace. English is the source and the fallback: a
 * key missing from another language shows in English. One namespace per area of the app; text
 * shared across areas, such as Cancel, goes in `common`.
 */
export const resources = {
    en: {
        common,
        layout,
        documents,
        workflows,
        signatures,
        folders,
        groups,
        users,
        roles,
        organization,
        notifications,
        overview,
        platform,
        settings,
        public: publicPages,
    },
    dv: {
        common: dvCommon,
        layout: dvLayout,
        documents: dvDocuments,
        workflows: dvWorkflows,
        signatures: dvSignatures,
        folders: dvFolders,
        groups: dvGroups,
        users: dvUsers,
        roles: dvRoles,
        organization: dvOrganization,
        notifications: dvNotifications,
        overview: dvOverview,
        settings: dvSettings,
        public: dvPublic,
    },
} as const;

export type Language = keyof typeof resources;

export const defaultNS = "common";

const LANGUAGE_KEY = "paperless.language";

/**
 * Dhivehi is a preview in local development only, until its organization flag and personal
 * setting exist (TODO.md, "Dhivehi interface"); built assets always show English.
 */
export const canPreviewDhivehi = import.meta.env.DEV;

/**
 * The platform's pages are for its own administrators and always show English: every page under
 * `/platform`, and every page on the platform's own domain, which the server marks with
 * `<meta name="english-only">` (`resources/views/app.html`).
 */
const onEnglishOnlyDomain =
    typeof document !== "undefined" && document.querySelector('meta[name="english-only"]') !== null;

function isEnglishOnly(path: string) {
    return onEnglishOnlyDomain || path === "/platform" || path.startsWith("/platform/");
}

function savedLanguage(): Language {
    if (!canPreviewDhivehi || typeof window === "undefined") return "en";
    try {
        return window.localStorage.getItem(LANGUAGE_KEY) === "dv" ? "dv" : "en";
    } catch {
        return "en";
    }
}

/** The language a page at `path` shows in. */
export function languageFor(path: string): Language {
    return isEnglishOnly(path) ? "en" : savedLanguage();
}

const here = typeof window === "undefined" ? "/" : window.location.pathname;

/** Whether this page may switch language at all. */
export const canChooseLanguage = canPreviewDhivehi && !isEnglishOnly(here);

export const language = languageFor(here);
export const direction = language === "dv" ? "rtl" : "ltr";

/** Saves the preview language and reloads, so direction and fonts are set before the first render. */
export function previewLanguage(next: Language) {
    try {
        window.localStorage.setItem(LANGUAGE_KEY, next);
    } catch {
        return;
    }
    window.location.reload();
}

if (typeof document !== "undefined") {
    document.documentElement.lang = language;
    document.documentElement.dir = direction;
    // Checked against DEV directly, so a production build leaves the fonts out entirely.
    if (import.meta.env.DEV && language === "dv") void loadThaanaFont();
}

/**
 * Faseyha, from resources/fonts. Its licence isn't confirmed yet (README, "Third-party fonts"), so
 * it's only served by the development server.
 */
/**
 * Thaana reads small beside Latin at the same size, so its letters are drawn larger. Only Faseyha's
 * glyphs grow: Latin names and numbers in the same line, and the spacing, stay as they are.
 */
const THAANA_SCALE = "120%";

async function loadThaanaFont() {
    const [{ default: regular }, { default: bold }] = await Promise.all([
        import("../../fonts/Faseyha_reg_hinted_v2.ttf?url"),
        import("../../fonts/Faseyha_bld_hinted_v2.ttf?url"),
    ]);
    const face = (url: string, weight: string) =>
        `@font-face { font-family: "Faseyha"; src: url("${url}") format("truetype"); font-weight: ${weight}; font-display: swap; size-adjust: ${THAANA_SCALE}; }`;
    const style = document.createElement("style");
    style.textContent = face(regular, "100 500") + face(bold, "600 900");
    document.head.append(style);
}

void i18n.use(initReactI18next).init({
    lng: language,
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
