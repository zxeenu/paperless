import { execFileSync } from "node:child_process";
import { createHmac } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { type Browser, expect, type Locator, type Page } from "@playwright/test";
import {
    APP_URL,
    type Language,
    OFFICE,
    ORG_URL,
    ORGANIZATION,
    PASSWORD,
    PEOPLE,
    type Person,
    REQUESTER,
    STROKES,
} from "./people";

export const ROOT = fileURLToPath(new URL("../..", import.meta.url));

/**
 * Where screenshots go: `screenshots/` (ignored by git) gets every one in both languages;
 * `docs/images` the English PNGs for the README; `public/images/{en,dv}` the landing page's, the
 * app's screens in `light/` and `dark/`. `SCREENSHOTS=off` runs the tests without saving any.
 */
const SAVING = process.env.SCREENSHOTS !== "off";
const ALL = `${ROOT}screenshots`;
const DOCS = `${ROOT}docs/images`;
const PUBLIC = `${ROOT}public/images`;
const SCHEMES = ["light", "dark"] as const;

/** A signed-in (or not) page in one language. */
export type Session = Page & { language: Language };

/** The interface's own words, so buttons are found in either language. */
type Words = Record<string, Record<string, unknown>>;
const words: Record<Language, Words> = { en: {}, dv: {} };
for (const language of ["en", "dv"] as const)
    for (const namespace of ["documents", "layout", "public", "workflows"])
        words[language][namespace] = JSON.parse(
            await readFile(`${ROOT}resources/js/i18n/${language}/${namespace}.json`, "utf8"),
        );

/** One interface string, by its key (`workflows.review.approveAndSign2`), in `language`. */
export function word(language: Language, key: string, values: Record<string, string> = {}) {
    const [namespace, ...path] = key.split(".");
    let text: unknown = words[language][namespace];
    for (const part of path) text = (text as Record<string, unknown>)?.[part];
    if (typeof text !== "string") throw new Error(`No ${key} in ${language}`);
    return text.replace(/{{(\w+)}}/g, (_, name) => values[name] ?? "");
}

/** The marks that keep Dhivehi text in order, which the app adds around labels and values. */
const BIDI_MARKS = "[\\u200e\\u200f\\u2066-\\u2069]*";

const escapeRegExp = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** A whole name, as `exact` would match it, wherever the app adds bidi marks to it. */
export const named = (label: string) => ({
    name: new RegExp(
        `^${BIDI_MARKS}${[...label].map((c) => escapeRegExp(c) + BIDI_MARKS).join("")}$`,
    ),
});

/** Text that contains `label`, wherever the app adds bidi marks to it. */
export const containing = (label: string) =>
    new RegExp([...label].map(escapeRegExp).join(BIDI_MARKS));

/** Runs one of the app's console commands. */
function run(...args: string[]) {
    execFileSync("cargo", ["run", "--quiet", "--", ...args], {
        cwd: ROOT,
        stdio: ["ignore", "ignore", "inherit"],
    });
}

/**
 * The organization admin's signed-in session, saved by the setup: signing in again would ask for
 * a two-factor code.
 */
const OFFICE_SESSION = `${ROOT}test-results/e2e/office-session.json`;

export async function saveOfficeSession(page: Page) {
    await page.context().storageState({ path: OFFICE_SESSION });
}

/** The organization admin, still signed in from the setup. */
export const officeSession = (browser: Browser) =>
    session(browser, "en", undefined, OFFICE_SESSION);

/** A fresh browser context in `language`, light, signed in as `user` when given. */
export async function session(
    browser: Browser,
    language: Language,
    user?: Person,
    storageState?: string,
) {
    // Node, which sends the tests' own requests, doesn't trust mkcert's local authority.
    const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        deviceScaleFactor: 2,
        ignoreHTTPSErrors: true,
        storageState,
    });
    await context.addInitScript((chosen) => {
        if (window.location.protocol !== "https:") return;
        window.localStorage.setItem("paperless.language", chosen);
        // Each session starts light; `shoot` takes dark itself.
        window.localStorage.setItem("mantine-color-scheme-value", "light");
        // Without the local banner about this being a demo environment, taken out of the page's
        // props before the app reads them.
        document.addEventListener("readystatechange", () => {
            const data = document.querySelector('script[data-page="app"]');
            if (document.readyState !== "interactive" || !data?.textContent) return;
            const page = JSON.parse(data.textContent);
            page.props.banner = null;
            data.textContent = JSON.stringify(page);
        });
    }, language);
    const page = Object.assign(await context.newPage(), { language }) as Session;
    if (user) await signIn(page, user);
    return page;
}

export async function signIn(page: Session, { email }: Person) {
    await page.goto(`${ORG_URL}/login`);
    await page.locator('input[type="email"], input[name="email"]').first().fill(email);
    await page.locator('input[type="password"]').fill(PASSWORD);
    await page.getByRole("button", named(word(page.language, "public.login.signIn"))).click();
    await page.waitForURL((url) => !url.pathname.startsWith("/login"));
    if (new URL(page.url()).pathname === "/legal/acceptance") await agreeToTerms(page);
}

/** Agrees to the terms in force (`resources/legal/`) on the page that asks, once per person. */
async function agreeToTerms(page: Session) {
    await page.getByRole("checkbox").check();
    await page
        .getByRole("button", named(word(page.language, "public.legal.agreeAndContinue")))
        .click();
    await page.waitForURL((url) => url.pathname !== "/legal/acceptance");
}

/** The props of the Inertia page shown now. */
// biome-ignore lint/suspicious/noExplicitAny: each page's props differ; tests read what they need.
export async function props(page: Page): Promise<any> {
    return page.evaluate(() => {
        // Inertia keeps the current page in the history entry; the script tag holds only the
        // first page loaded, before any visit within the app.
        const current = window.history.state?.page;
        if (current?.props) return current.props;
        const data = document.querySelector('script[data-page="app"]');
        return JSON.parse(data?.textContent ?? "{}").props;
    });
}

/** A request as the signed-in user, the way the app's own pages send it. */
export async function send(page: Page, method: string, path: string, data?: unknown) {
    const response = await page.request.fetch(`${ORG_URL}${path}`, {
        method,
        data,
        maxRedirects: 0,
        // Same-origin requests pass the CSRF check, as they do from the app's own pages.
        headers: { Accept: "application/json", Origin: ORG_URL, "Sec-Fetch-Site": "same-origin" },
    });
    if (response.status() >= 400)
        throw new Error(`${method} ${path}: ${response.status()} ${await response.text()}`);
    return response;
}

// biome-ignore lint/suspicious/noExplicitAny: as `props`.
export const json = async (...request: Parameters<typeof send>): Promise<any> =>
    (await send(...request)).json();

/** Waits for `check` to return something, for work the queue does in the background. */
export async function eventually<T>(
    what: string,
    check: () => Promise<T | false | null | undefined>,
) {
    let result: T | false | null | undefined;
    await expect
        .poll(async () => (result = await check()), {
            message: `Waiting for ${what}. Is the queue worker running (npm run dev)?`,
            timeout: 60_000,
        })
        .toBeTruthy();
    return result as T;
}

/** The code an authenticator app shows for `secret` now. */
function oneTimeCode(secret: string) {
    const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    const bits = [...secret.replace(/=+$/, "")]
        .map((letter) => alphabet.indexOf(letter).toString(2).padStart(5, "0"))
        .join("");
    const key = Buffer.from((bits.match(/.{8}/g) ?? []).map((byte) => Number.parseInt(byte, 2)));
    const counter = Buffer.alloc(8);
    counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000)));
    const digest = createHmac("sha1", key).update(counter).digest();
    const offset = (digest.at(-1) ?? 0) & 0xf;
    return String((digest.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

export const setting = (page: Page, key: string, value: unknown) =>
    send(page, "PUT", `/organization/configs/${key}`, { value });

/** The organization and its people, made if they're missing, named in both languages. */
export async function prepareOrganization(browser: Browser) {
    const create = [
        "organization:create",
        "--slug",
        ORGANIZATION.slug,
        "--domain",
        ORGANIZATION.domain,
        "--timezone",
        "Indian/Maldives",
    ];
    run(...create, ORGANIZATION.name);
    for (const { name, email } of [OFFICE, ...PEOPLE])
        run(
            "user:create",
            "--name",
            name,
            "--tenant",
            ORGANIZATION.slug,
            "--password",
            PASSWORD,
            email,
        );
    run(...create, "--admin", OFFICE.email, ORGANIZATION.name);

    // Admins need two-factor sign-in. Each run sets it up again, since the last secret is gone.
    run("user:reset-two-factor", OFFICE.email);
    const admin = await session(browser, "en", OFFICE);
    await send(admin, "POST", "/settings/two-factor", { current_password: PASSWORD });
    await admin.goto(`${ORG_URL}/settings/two-factor`);
    const code = oneTimeCode((await props(admin)).setup.secret);
    await send(admin, "POST", "/settings/two-factor/confirmation", { code });

    await setting(admin, "languages.extra", ["dv"]);
    await setting(admin, "audit_trail.language", "dv");
    await setting(admin, "notifications.language", "dv");
    await send(admin, "PUT", "/organization/aliases", {
        aliases: [{ code: "dv", name: ORGANIZATION.dv }],
    });

    for (const person of PEOPLE) {
        const signer = await session(browser, "en", person);
        await send(signer, "PUT", "/settings/aliases", {
            aliases: [{ code: "dv", name: person.dv }],
        });
        if (person !== REQUESTER) await uploadSignature(browser, signer, person);
        await signer.context().close();
    }
    return admin;
}

/** A pen-drawn signature on a transparent background. */
async function signaturePng(browser: Browser, person: Person) {
    const page = await session(browser, "en");
    await page.setContent(`
        <style>body { margin: 0; background: transparent }</style>
        <svg id="signature" width="620" height="280" viewBox="0 0 310 140" fill="none"
            stroke="#1b2a6b" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
            <path d="${STROKES[person.email]}" />
        </svg>`);
    const bytes = await page.locator("#signature").screenshot({ omitBackground: true });
    await page.context().close();
    return bytes;
}

/** Storage having taken the file the page sends it; leaving the page sooner would cut it off. */
export const stored = (page: Page) =>
    page.waitForResponse((response) => response.request().method() === "PUT" && response.ok());

async function uploadSignature(browser: Browser, page: Session, person: Person) {
    await page.goto(`${ORG_URL}/signatures`);
    const before = (await props(page)).saved_signature?.uploaded_at;
    const sent = stored(page);
    await page
        .locator('input[type="file"]')
        .first()
        .setInputFiles({
            name: "signature.png",
            mimeType: "image/png",
            buffer: await signaturePng(browser, person),
        });
    await sent;
    await eventually("the signature to be processed", async () => {
        await page.reload();
        const saved = (await props(page)).saved_signature;
        return saved && saved.uploaded_at !== before;
    });
}

/** Renders every page of a PDF to images with the app's own pdf.js, in the browser. */
export async function renderPdf(browser: Browser, bytes: Buffer) {
    const page = await session(browser, "en");
    const files: Record<string, string> = {
        "pdf.mjs": "pdf.min.mjs",
        "pdf.worker.mjs": "pdf.worker.min.mjs",
    };
    await page.route("http://render.local/**", async (route) => {
        const name = new URL(route.request().url()).pathname.slice(1);
        if (name === "document.pdf")
            return route.fulfill({ body: bytes, contentType: "application/pdf" });
        if (name in files) {
            const body = await readFile(`${ROOT}node_modules/pdfjs-dist/build/${files[name]}`);
            return route.fulfill({ body, contentType: "text/javascript" });
        }
        return route.fulfill({
            body: "<!doctype html><body style='margin:0;background:#fff'>",
            contentType: "text/html",
        });
    });
    await page.goto("http://render.local/");
    const count = await page.evaluate(async () => {
        const source = "http://render.local/pdf.mjs";
        const pdfjs = await import(/* @vite-ignore */ source);
        pdfjs.GlobalWorkerOptions.workerSrc = "http://render.local/pdf.worker.mjs";
        const pdf = await pdfjs.getDocument({ url: "http://render.local/document.pdf" }).promise;
        for (let number = 1; number <= pdf.numPages; number++) {
            const pdfPage = await pdf.getPage(number);
            const viewport = pdfPage.getViewport({ scale: 2 });
            const canvas = document.createElement("canvas");
            canvas.width = viewport.width;
            canvas.height = viewport.height;
            canvas.id = `page-${number}`;
            canvas.style.display = "block";
            document.body.append(canvas);
            await pdfPage.render({ canvas, canvasContext: canvas.getContext("2d"), viewport })
                .promise;
        }
        return pdf.numPages as number;
    });
    const pages = [];
    for (let number = 1; number <= count; number++) {
        const canvas = page.locator(`#page-${number}`);
        pages.push({
            png: await canvas.screenshot(),
            jpeg: await canvas.screenshot({ type: "jpeg", quality: 80 }),
        });
    }
    await page.context().close();
    return pages;
}

/**
 * Switches the page to `scheme` as choosing it in another tab would, which Mantine follows without
 * a reload, so what's open (a zoom, a scroll) stays as it is.
 */
async function switchScheme(page: Page, scheme: (typeof SCHEMES)[number]) {
    await page.evaluate((chosen) => {
        const key = "mantine-color-scheme-value";
        window.localStorage.setItem(key, chosen);
        window.dispatchEvent(
            new StorageEvent("storage", {
                key,
                newValue: chosen,
                storageArea: window.localStorage,
            }),
        );
    }, scheme);
    await page.waitForFunction(
        (chosen) => document.documentElement.dataset.mantineColorScheme === chosen,
        scheme,
    );
    await page.waitForTimeout(400);
}

let folders: Promise<unknown> | null = null;
function makeFolders() {
    folders ??= Promise.all([
        mkdir(DOCS, { recursive: true }),
        ...(["en", "dv"] as const).flatMap((language) => [
            mkdir(`${ALL}/${language}`, { recursive: true }),
            ...SCHEMES.map((scheme) =>
                mkdir(`${PUBLIC}/${language}/${scheme}`, { recursive: true }),
            ),
        ]),
    ]);
    return folders;
}

/**
 * Saves what the page shows: `docs` for the README, `landing` for the landing page in the page's
 * language, in light and in dark. Does nothing with `SCREENSHOTS=off`.
 */
export async function shoot(
    page: Session,
    name: string,
    { docs = page.language === "en", landing = false } = {},
) {
    if (!SAVING) return;
    await makeFolders();
    await page.waitForLoadState("networkidle");
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(500);
    const png = await page.screenshot();
    await writeFile(`${ALL}/${page.language}/${name}.png`, png);
    if (docs) await writeFile(`${DOCS}/${name}.png`, png);
    if (landing) {
        for (const scheme of SCHEMES) {
            await switchScheme(page, scheme);
            if (scheme !== "light")
                await writeFile(
                    `${ALL}/${page.language}/${name}-${scheme}.png`,
                    await page.screenshot(),
                );
            await writeFile(
                `${PUBLIC}/${page.language}/${scheme}/${name}.jpg`,
                await page.screenshot({ type: "jpeg", quality: 80 }),
            );
        }
        await switchScheme(page, "light");
    }
}

/** Saves a signed PDF's page: a PNG for the README and to look at, a JPEG for the landing page. */
export async function savePdfPage(
    language: Language,
    name: string,
    image: { png: Buffer; jpeg: Buffer },
) {
    if (!SAVING) return;
    await makeFolders();
    await writeFile(`${ALL}/${language}/${name}.png`, image.png);
    if (language === "en") await writeFile(`${DOCS}/${name}.png`, image.png);
    await writeFile(`${PUBLIC}/${language}/${name}.jpg`, image.jpeg);
}

/** Saves one part of a page, for looking at only. */
export async function saveSection(part: Locator, language: Language, name: string) {
    if (!SAVING) return;
    await makeFolders();
    await part.screenshot({ path: `${ALL}/${language}/${name}.png` });
}

/** Saves the whole page as it is, for looking at only. */
export async function saveFullPage(page: Session, name: string) {
    if (!SAVING) return;
    await makeFolders();
    await page.screenshot({ path: `${ALL}/${page.language}/${name}.png`, fullPage: true });
}

export { APP_URL };
