import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import dvBilling from "./dv/billing.json";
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
import billing from "./en/billing.json";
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
        billing,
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
        billing: dvBilling,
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
 * setting exist (TODO.md, "Languages"); built assets always show English.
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

/**
 * Tells the server the language the page is shown in (the `language` cookie, which the `localize`
 * middleware reads), so its messages, refusals and field errors come back in it too.
 */
function tellServer(next: Language) {
    // biome-ignore lint/suspicious/noDocumentCookie: one fixed name, and a value from `Language`; the Cookie Store API isn't in every browser the app supports.
    document.cookie = `language=${next}; path=/; max-age=31536000; SameSite=Lax`;
}

/** Saves the preview language and reloads, so direction and fonts are set before the first render. */
export function previewLanguage(next: Language) {
    try {
        window.localStorage.setItem(LANGUAGE_KEY, next);
    } catch {
        return;
    }
    tellServer(next);
    window.location.reload();
}

if (typeof document !== "undefined") {
    // English-only pages keep the choice for the others: the server answers them in English anyway.
    if (!isEnglishOnly(here)) tellServer(language);
    document.documentElement.lang = language;
    document.documentElement.dir = direction;
}

/**
 * Thaana reads small beside Latin at the same size, so its letters are drawn larger. Only Faseyha's
 * glyphs grow: Latin names and numbers in the same line, and the spacing, stay as they are.
 */
const THAANA_SCALE = "132%";

/** Headings are large enough already, so their Thaana grows less ("Faseyha Heading", in app.tsx). */
const THAANA_HEADING_SCALE = "120%";

/**
 * Badges' small capitals (11px at the default size) dwarf Thaana at the same size, so badges use
 * this face ("Faseyha Badge", in the theme in app.tsx), drawn larger; Latin text in a badge keeps
 * its usual face and size. Always the regular weight: Faseyha's bold blurs at badge size, while
 * Latin text keeps the badge's bold.
 */
const THAANA_BADGE_SCALE = "150%";

/**
 * Thaana, and the Arabic comma, semicolon, question mark and sallallahou ligature Dhivehi uses.
 * Faseyha has Latin letters too; limited to these, Latin text and digits fall through to the usual
 * face at their usual size.
 */
const THAANA_RANGE = "U+0780-07BF, U+060C, U+061B, U+061F, U+FDF2";

/**
 * Faseyha's own vertical metrics put its text about 4px above the middle of a fixed-height box such
 * as a button, since its vowel marks sit mostly above the letters. These keep the line's height
 * (2564 units of 2048, so the marks have the room they had) and move the baseline down until the
 * ink is centred, fitted by measuring rendered buttons in both weights; Windows, which otherwise
 * reads the font's taller metrics, gets the same.
 */
const THAANA_METRICS = "ascent-override: 91.9%; descent-override: 33.3%; line-gap-override: 0%;";

/**
 * Faseyha, from resources/fonts. Its licence isn't confirmed yet (README, "Third-party fonts"), so
 * it's only served by the development server.
 */
function loadThaanaFont() {
    // Addressed beside this module on the dev server, which serves the files as they are. Not
    // `import("…?url")`, a module request the Content-Security-Policy refuses, and not
    // `new URL("…", import.meta.url)` written out, which Vite would copy into production builds.
    const thisModule = import.meta.url;
    const regular = new URL("../../fonts/Faseyha_reg_hinted_v2.ttf", thisModule).href;
    const bold = new URL("../../fonts/Faseyha_bld_hinted_v2.ttf", thisModule).href;
    const face = (family: string, url: string, weight: string, scale: string) =>
        `@font-face { font-family: "${family}"; src: url("${url}") format("truetype"); font-weight: ${weight}; font-display: swap; unicode-range: ${THAANA_RANGE}; size-adjust: ${scale}; ${THAANA_METRICS} }`;
    const style = document.createElement("style");
    style.textContent = [
        face("Faseyha", regular, "100 500", THAANA_SCALE),
        face("Faseyha", bold, "600 900", THAANA_SCALE),
        face("Faseyha Heading", regular, "100 500", THAANA_HEADING_SCALE),
        face("Faseyha Heading", bold, "600 900", THAANA_HEADING_SCALE),
        face("Faseyha Badge", regular, "100 900", THAANA_BADGE_SCALE),
    ].join("\n");
    document.head.append(style);
}

// Checked against DEV directly, so a production build leaves the fonts out entirely. Below the
// constants above, which it reads.
if (import.meta.env.DEV && typeof document !== "undefined" && language === "dv") loadThaanaFont();

/** Thaana's letters and vowel signs. */
export const THAANA_LETTERS = /[\u0780-\u07BF]/;

/**
 * The mark a translation starts with in a right-to-left language: right to left when its own words
 * are Thaana, left to right when it's only the values put into it (a calendar's "Name: Workflow"), so
 * an English line still starts at its beginning and is cut at its end.
 */
function leadingMark(value: string) {
    const ownWords = value.replace(/\u2068[^\u2069]*\u2069/g, "");
    if (THAANA_LETTERS.test(ownWords)) return "\u200F";
    return /[A-Za-z]/.test(value) ? "\u200E" : "";
}

void i18n
    .use(initReactI18next)
    .use({
        type: "postProcessor",
        name: "rightToLeft",
        process: (value: string) => `${leadingMark(value)}${value}`,
    })
    .init({
        lng: language,
        fallbackLng: "en",
        resources,
        ns: Object.keys(resources.en),
        defaultNS,
        // The resources are bundled, so they're ready before the first render.
        initAsync: false,
        interpolation:
            direction === "rtl"
                ? {
                      // Not for safety, as React escapes what it renders: each value is set apart in
                      // its own direction, so a name or email inside a sentence keeps its order and
                      // doesn't decide which way the line runs (see app.css).
                      escapeValue: true,
                      escape: (value: string) => `\u2068${value}\u2069`,
                  }
                : { escapeValue: false },
        // A Dhivehi sentence that starts with a Latin word, such as "PDF", still runs right to left.
        postProcess: direction === "rtl" ? ["rightToLeft"] : [],
    });

export default i18n;
