// Takes the screenshots in docs/images and public/images by running a signature workflow, from
// upload to signed copy, once in English and once in Dhivehi, against the local app.
//
//   npm run dev                      # in another terminal
//   node scripts/screenshots.mjs
//   LANGUAGES=dv node scripts/screenshots.mjs    # one language again, after a failed run
//
// The workflows run in an organization of their own, Kashikeyo Inc. (a made-up company), which
// the first run makes with its admin and three ordinary members. Each run adds a document and a workflow per language
// to it. The sign-in page and the landing page are taken too, the landing page on the platform
// domain (APP_URL).
//
// screenshots/ (ignored by git) gets every one, in both languages.
// docs/images gets English PNGs for the README; public/images/{en,dv} gets the landing page's
// lighter copies: the app's screens in light/ and dark/, both taken by ordinary members, and the
// signed PDF's pages, which are paper in either. The Dhivehi ones need the development server,
// since built assets show English.

import { execFileSync } from "node:child_process";
import { createHmac } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const APP_URL = (process.env.APP_URL ?? "https://paperless.localhost").replace(/\/$/, "");
const ROOT = fileURLToPath(new URL("..", import.meta.url));
const DOCS = `${ROOT}docs/images`;
const PUBLIC = `${ROOT}public/images`;
/** Every screenshot in both languages, for looking at: git ignores it. */
const ALL = `${ROOT}screenshots`;
const VIEWPORT = { width: 1440, height: 900 };
const LANGUAGES = (process.env.LANGUAGES ?? "en,dv").split(",");

const ORGANIZATION = {
    slug: "kashikeyo",
    domain: `kashikeyo.${new URL(APP_URL).hostname}`,
    name: "Kashikeyo Inc.",
    dv: "ކަށިކެޔޮ އިންކ.",
};
const ORG_URL = `https://${ORGANIZATION.domain}`;
const PASSWORD = "password";

/** Sets the organization up and shows in no screenshot: the rest are ordinary members. */
const OFFICE = { name: "Kashikeyo Office", email: "office@kashikeyo.example" };
/** Asks for the approval. */
const REQUESTER = { name: "Aishath Nadha", dv: "އައިޝަތު ނަދާ", email: "nadha@kashikeyo.example" };
const FINANCE = { name: "Hassan Zahir", dv: "ޙަސަން ޒާހިރު", email: "zahir@kashikeyo.example" };
const DIRECTOR = { name: "Mariyam Shifa", dv: "މަރިޔަމް ޝިފާ", email: "shifa@kashikeyo.example" };
const PEOPLE = [REQUESTER, FINANCE, DIRECTOR];

/** Made-up signatures, as pen strokes, by email. */
const STROKES = {
    [FINANCE.email]:
        "M20 78 C34 20 48 12 46 60 C45 92 40 96 44 70 C52 40 74 34 76 18 M74 20 C66 60 64 90 70 92 C82 90 86 58 98 58 C108 58 92 88 104 88 C116 88 118 60 128 60 C138 60 124 90 138 86 C154 80 156 56 166 58 C176 62 160 88 178 84 C206 76 232 70 290 62 M30 108 C110 96 200 96 262 100",
    [DIRECTOR.email]:
        "M18 88 C22 40 34 16 42 22 C50 30 40 78 46 78 C54 76 62 24 72 26 C82 30 68 86 80 86 C94 84 96 60 106 60 C114 62 102 88 116 86 C130 82 128 58 140 60 C150 64 134 92 152 84 C180 64 190 12 200 16 C210 24 178 110 166 124 C158 130 160 112 190 92 C220 74 244 84 292 70",
};

const PURCHASE = {
    en: {
        filename: "Purchase request PR-2026-114.pdf",
        workflow: "Laptops for the new office",
        levels: ["Finance", "Management"],
        auditTrail: "english",
        title: "Purchase Request",
        meta: "Kashikeyo Inc. · Reference PR-2026-114 · 20 December 2026",
        sections: [
            [
                "1. What is needed",
                "Equipment for the new office in Hulhumalé, which opens on 1 February 2027.",
            ],
            [
                "2. Why",
                "Eight people move to the new office. Their present computers are more than five years old and can't be moved without interrupting their work.",
            ],
            [
                "3. Price",
                "The lowest of three quotations, with delivery and a two-year warranty. It is within this year's equipment budget.",
            ],
        ],
        columns: ["Item", "Quantity", "Price (MVR)"],
        rows: [
            ["Laptop, 14-inch", "8", "148,000"],
            ["Docking station", "8", "28,800"],
            ["Laser printer", "1", "9,200"],
            ["Total", "", "186,000"],
        ],
        signatures: ["Finance Manager", "Managing Director"],
    },
    dv: {
        filename: "ގަތުމުގެ އެދުން.pdf",
        workflow: "އާ އޮފީހަށް ލެޕްޓޮޕް ގަތުން",
        levels: ["ފައިނޭންސް", "މެނޭޖްމަންޓް"],
        auditTrail: "language",
        title: "ގަތުމުގެ އެދުން",
        meta: "ކަށިކެޔޮ އިންކ. · ނަންބަރު PR-2026-115 · 20 ޑިސެމްބަރު 2026",
        sections: [
            ["1. ބޭނުންވާ ތަކެތި", "1 ފެބުރުއަރީ 2027 ގައި ހުޅުވާ، ހުޅުމާލޭގެ އާ އޮފީހަށް ބޭނުންވާ ތަކެތި."],
            [
                "2. ސަބަބު",
                "އާ އޮފީހަށް އަށް މުވައްޒަފުން ބަދަލުވާނެއެވެ. އެމީހުން މިހާރު ބޭނުންކުރާ ކޮމްޕިއުޓަރުތަކަކީ ފަސް އަހަރަށްވުރެ ބާ ކޮމްޕިއުޓަރުތަކެކެވެ.",
            ],
            ["3. އަގު", "މިއީ ތިން ތަނަކުން ހޯދި އަގުތަކުގެ ތެރެއިން އެންމެ ހެޔޮ އަގެވެ. މި އަހަރުގެ ބަޖެޓުން މި ޚަރަދު ކުރެވޭނެއެވެ."],
        ],
        columns: ["ތަކެތި", "އަދަދު", "އަގު (ރުފިޔާ)"],
        rows: [
            ["ލެޕްޓޮޕް", "8", "148,000"],
            ["ޑޮކިންގ ސްޓޭޝަން", "8", "28,800"],
            ["ޕްރިންޓަރު", "1", "9,200"],
            ["ޖުމްލަ", "", "186,000"],
        ],
        signatures: ["ފައިނޭންސް މެނޭޖަރު", "މެނޭޖިންގ ޑިރެކްޓަރު"],
    },
};

// Your installed Chrome, or another Chromium-based browser at CHROME_PATH.
const browser = await chromium.launch(
    process.env.CHROME_PATH
        ? { executablePath: process.env.CHROME_PATH, headless: true }
        : { channel: "chrome", headless: true },
);

/** The interface's own words, so buttons are found in either language. */
const words = {};
for (const language of ["en", "dv"]) {
    words[language] = {};
    for (const namespace of ["documents", "layout", "public", "workflows"])
        words[language][namespace] = JSON.parse(
            await readFile(`${ROOT}resources/js/i18n/${language}/${namespace}.json`, "utf8"),
        );
}

/** The whole landing page, and its tour up close, with the pictures this run just took. */
async function finishedLandingPage(page, language) {
    // Images load as they're scrolled to.
    await page.locator("#tour img").first().waitFor();
    await page.evaluate(async () => {
        for (let y = 0; y < document.body.scrollHeight; y += 500) {
            window.scrollTo(0, y);
            await new Promise((resolve) => setTimeout(resolve, 150));
        }
        await Promise.all(
            [...document.images].map((image) =>
                image.complete ? null : new Promise((done) => image.addEventListener("load", done)),
            ),
        );
        window.scrollTo(0, 0);
    });
    await page.waitForTimeout(500);
    const full = `${ALL}/${language}/landing-full.png`;
    await page.screenshot({ path: full, fullPage: true });
    await page.locator("#tour").screenshot({ path: `${ALL}/${language}/landing-tour.png` });
    console.log(`  landing-full, landing-tour (${language})`);
}

/** Runs one of the app's console commands. */
function run(...args) {
    execFileSync("cargo", ["run", "--quiet", "--", ...args], {
        cwd: ROOT,
        stdio: ["ignore", "ignore", "inherit"],
    });
}

async function session(language, user) {
    // Node, which sends the script's own requests, doesn't trust mkcert's local authority.
    const context = await browser.newContext({
        viewport: VIEWPORT,
        deviceScaleFactor: 2,
        ignoreHTTPSErrors: true,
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
            if (document.readyState !== "interactive" || !data) return;
            const page = JSON.parse(data.textContent);
            page.props.banner = null;
            data.textContent = JSON.stringify(page);
        });
    }, language);
    const page = await context.newPage();
    page.language = language;
    if (user) await signIn(page, user);
    return page;
}

/** The marks that keep Dhivehi text in order, which the app adds around labels and values. */
const BIDI_MARKS = "[\\u200e\\u200f\\u2066-\\u2069]*";

/** A button's whole name, as `exact` would match it, wherever the app adds bidi marks to it. */
const named = (label) => ({
    name: new RegExp(
        `^${BIDI_MARKS}${[...label].map((c) => c.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + BIDI_MARKS).join("")}$`,
    ),
});

async function signIn(page, { email }) {
    await page.goto(`${ORG_URL}/login`);
    await page.locator('input[type="email"], input[name="email"]').first().fill(email);
    await page.locator('input[type="password"]').fill(PASSWORD);
    await page.getByRole("button", named(words[page.language].public.login.signIn)).click();
    await page.waitForURL((url) => !url.pathname.startsWith("/login"));
}

const SCHEMES = ["light", "dark"];

/**
 * Switches the page to `scheme` as choosing it in another tab would, which Mantine follows without
 * a reload, so what's open (a zoom, a scroll) stays as it is.
 */
async function switchScheme(page, scheme) {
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

/**
 * Saves what the page shows: `docs` for the README, `landing` for the landing page in the page's
 * language, in light and in dark.
 */
async function shoot(page, name, { docs = page.language === "en", landing = false } = {}) {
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
    console.log(`  ${name} (${page.language})`);
}

/** The props of the Inertia page currently shown. */
async function props(page) {
    return page.evaluate(
        () => JSON.parse(document.querySelector('script[data-page="app"]').textContent).props,
    );
}

async function send(page, method, path, data) {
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

const json = async (...request) => (await send(...request)).json();

async function eventually(what, check, { tries = 60, every = 500 } = {}) {
    for (let attempt = 0; attempt < tries; attempt++) {
        const result = await check();
        if (result) return result;
        await new Promise((resolve) => setTimeout(resolve, every));
    }
    throw new Error(`Timed out waiting for ${what}. Is the queue worker running (npm run dev)?`);
}

/** The code an authenticator app shows for `secret` now. */
function oneTimeCode(secret) {
    const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    const bits = [...secret.replace(/=+$/, "")]
        .map((letter) => alphabet.indexOf(letter).toString(2).padStart(5, "0"))
        .join("");
    const key = Buffer.from(bits.match(/.{8}/g).map((byte) => Number.parseInt(byte, 2)));
    const counter = Buffer.alloc(8);
    counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000)));
    const digest = createHmac("sha1", key).update(counter).digest();
    const offset = digest.at(-1) & 0xf;
    return String((digest.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

/** The organization and its people, made if they're missing, named in both languages. */
async function prepareOrganization() {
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
    const admin = await session("en", OFFICE);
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
        const signer = await session("en", person);
        await send(signer, "PUT", "/settings/aliases", {
            aliases: [{ code: "dv", name: person.dv }],
        });
        if (person !== REQUESTER) await uploadSignature(signer, person);
        await signer.context().close();
    }
    return admin;
}

const setting = (page, key, value) => send(page, "PUT", `/organization/configs/${key}`, { value });

/** A one-page purchase request with two signature lines, printed by Chrome. */
async function purchaseRequest(language) {
    const text = PURCHASE[language];
    const thaana = language === "dv";
    const font = (await readFile(`${ROOT}resources/fonts/Faruma.ttf`)).toString("base64");
    const cells = (tag, row) => row.map((cell) => `<${tag}>${cell}</${tag}>`).join("");
    const page = await session(language);
    await page.setContent(`
        <html lang="${language}" dir="${thaana ? "rtl" : "ltr"}">
        <style>
            @font-face { font-family: Faruma; src: url(data:font/ttf;base64,${font}) }
            @page { size: A4; margin: 0 }
            body { font: 11pt/1.6 ${thaana ? "Faruma" : "Georgia, 'DejaVu Serif', serif"}; color: #1f2933; margin: 0; padding: 22mm 24mm }
            h1, h2 { font-family: ${thaana ? "Faruma" : "Helvetica, Arial, sans-serif"}; font-weight: ${thaana ? 400 : 600} }
            h1 { font-size: 20pt; line-height: 1.4; margin: 0 0 3mm }
            h2 { font-size: 11.5pt; margin: 6mm 0 1mm; color: #0b7285 }
            p { margin: 0 }
            .meta { color: #52606d; font-size: 10pt; margin-bottom: 8mm }
            table { width: 100%; border-collapse: collapse; margin-top: 8mm; font-size: 10.5pt }
            th, td { text-align: start; padding: 2mm; border-bottom: 1px solid #cbd2d9; font-weight: 400 }
            th { color: #52606d }
            th:last-child, td:last-child { text-align: end }
            tr:last-child td { border-bottom: 0; border-top: 1px solid #1f2933 }
            .signatures { position: absolute; top: 225mm; left: 24mm; right: 24mm; display: flex; gap: 20mm }
            .signatures div { flex: 1; border-top: 1px solid #1f2933; padding-top: 2mm; font-size: 10pt }
        </style>
        <h1>${text.title}</h1>
        <div class="meta">${text.meta}</div>
        ${text.sections.map(([title, body]) => `<h2>${title}</h2><p>${body}</p>`).join("")}
        <table>
            <tr>${cells("th", text.columns)}</tr>
            ${text.rows.map((row) => `<tr>${cells("td", row)}</tr>`).join("")}
        </table>
        <div class="signatures">${text.signatures.map((title) => `<div>${title}</div>`).join("")}</div>`);
    await page.evaluate(() => document.fonts.ready);
    const bytes = await page.pdf({ format: "A4", printBackground: true });
    await page.context().close();
    return bytes;
}

/** A pen-drawn signature on a transparent background. */
async function signaturePng(person) {
    const page = await session("en");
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
const stored = (page) =>
    page.waitForResponse((response) => response.request().method() === "PUT" && response.ok());

async function uploadSignature(page, person) {
    await page.goto(`${ORG_URL}/signatures`);
    const before = (await props(page)).saved_signature?.uploaded_at;
    const sent = stored(page);
    await page
        .locator('input[type="file"]')
        .first()
        .setInputFiles({
            name: "signature.png",
            mimeType: "image/png",
            buffer: await signaturePng(person),
        });
    await sent;
    await eventually("the signature to be processed", async () => {
        await page.reload();
        const saved = (await props(page)).saved_signature;
        return saved && saved.uploaded_at !== before;
    });
}

/** Renders every page of a PDF to PNG with the app's own pdf.js, in the browser. */
async function renderPdf(bytes) {
    const page = await session("en");
    const files = { "pdf.mjs": "pdf.min.mjs", "pdf.worker.mjs": "pdf.worker.min.mjs" };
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
        const pdfjs = await import("http://render.local/pdf.mjs");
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
        return pdf.numPages;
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

/** One approval in `language`, from upload to signed copy. */
async function runWorkflow(office, language) {
    const text = PURCHASE[language];
    const { documents: labels, layout, workflows } = words[language];
    await setting(office, "audit_trail.mode", text.auditTrail);
    await setting(office, "notifications.mode", text.auditTrail);

    const requester = await session(language, REQUESTER);

    console.log(`Uploading the request (${language})`);
    // So the bell shows only this run's notifications.
    await send(requester, "POST", "/notification-reads", {});
    await requester.goto(`${ORG_URL}/documents`);
    const known = new Set((await props(requester)).documents.map(({ id }) => id));
    await requester.getByRole("button", named(labels.upload)).first().click();
    const dialog = requester.getByRole("dialog");
    await dialog.locator('input[type="file"]').setInputFiles({
        name: text.filename,
        mimeType: "application/pdf",
        buffer: await purchaseRequest(language),
    });
    const sent = stored(requester);
    const submit = labels.uploader.submitCount_one.replace("{{count}}", "1");
    await dialog.getByRole("button", named(submit)).click();
    await sent;
    const document = await eventually("the upload to complete", async () => {
        await requester.waitForTimeout(1000);
        await requester.goto(`${ORG_URL}/documents`);
        return (await props(requester)).documents.find(
            ({ id, upload_ended: ended }) => !known.has(id) && ended,
        );
    });
    await shoot(requester, "1-documents", { landing: true });

    console.log("Building the workflow");
    const { signatories } = await json(requester, "GET", "/eligible-signatories");
    const idOf = ({ email }) => signatories.find((user) => user.email === email).id;
    const { id: workflowId } = await json(
        requester,
        "POST",
        `/documents/${document.id}/workflows`,
        {
            name: text.workflow,
            levels: [
                { name: text.levels[0], user_ids: [idOf(FINANCE)] },
                { name: text.levels[1], user_ids: [idOf(DIRECTOR)] },
            ],
        },
    );

    await requester.goto(`${ORG_URL}/workflows/${workflowId}/signature-placement`);
    const [finance, director] = (await props(requester)).levels.map(
        (level) => level.participants[0],
    );
    // Just above the signature lines, 225 mm down the A4 page; the first is on the right in Dhivehi.
    const box = { page: 1, y: 0.69, width: 0.3, height: 0.062, rotation: 0 };
    const [first, second] = language === "dv" ? [0.585, 0.15] : [0.115, 0.5476];
    await json(requester, "PUT", `/workflows/${workflowId}/fields`, {
        fields: [
            { ...box, participant_id: finance.id, x: first },
            { ...box, participant_id: director.id, x: second },
        ],
    });
    await requester.reload();
    // Small enough that the whole page, with both boxes, fits on screen.
    for (let step = 0; step < 5; step++)
        await requester
            .getByRole("button", { name: workflows.pdfSignaturePlacement.zoomOut })
            .click();
    await requester.mouse.move(0, 0);
    // Down to the signature boxes at the foot of the page.
    await requester.evaluate(() => window.scrollTo(0, 130));
    await requester.waitForTimeout(300);
    await shoot(requester, "2-signature-placement", { landing: true });

    await send(requester, "POST", `/workflows/${workflowId}/start`, {});
    await requester.goto(`${ORG_URL}/workflows/${workflowId}/approvals`);
    await shoot(requester, "3-approvals-pending");

    for (const person of [FINANCE, DIRECTOR]) {
        console.log(`Signing as ${person.name}`);
        const signer = await session(language, person);
        if (person === FINANCE) {
            await signer.goto(`${ORG_URL}/signatures`);
            await shoot(signer, "4-saved-signature");
        }
        await signer.goto(`${ORG_URL}/workflows/${workflowId}/review`);
        if (person === FINANCE) await shoot(signer, "6-review", { landing: true });
        const approve = named(workflows.review.approveAndSign2);
        await signer.getByRole("button", approve).first().click();
        const confirmation = signer.getByRole("dialog");
        await confirmation.getByRole("button", approve).waitFor();
        // Where the organization has people confirm it's them before signing.
        const password = confirmation.locator('input[type="password"]');
        if (await password.count()) await password.fill(PASSWORD);
        await confirmation.getByRole("button", approve).click();
        await confirmation.waitFor({ state: "hidden" });
        await signer.waitForTimeout(1500);
        await signer.context().close();
    }

    console.log("Waiting for the signed copy");
    const signed = await eventually("the signed copy", async () => {
        const response = await requester.request.get(
            `${ORG_URL}/workflows/${workflowId}/signed-document/file`,
        );
        return response.ok() && response.body();
    });
    await requester.goto(`${ORG_URL}/workflows/${workflowId}/approvals`);
    await shoot(requester, "7-approvals-signed", { landing: true });

    if (language === "en") {
        // The requester hears that it's approved and that the signed copy is ready.
        await requester.goto(`${ORG_URL}/dashboard`);
        await requester
            .getByRole("button", { name: new RegExp(`^${layout.bell.label}`) })
            .first()
            .click();
        await requester.getByText(layout.bell.seeAll).waitFor();
        await shoot(requester, "5-notification");
        await requester.keyboard.press("Escape");
    }

    const pages = await renderPdf(signed);
    for (const [name, image] of [
        ["8-signed-page", pages[0]],
        ["9-audit-trail", pages[1]],
    ]) {
        await writeFile(`${ALL}/${language}/${name}.png`, image.png);
        if (language === "en") await writeFile(`${DOCS}/${name}.png`, image.png);
        await writeFile(`${PUBLIC}/${language}/${name}.jpg`, image.jpeg);
    }
    await requester.context().close();
    console.log(`  8-signed-page, 9-audit-trail (${language}, ${pages.length} pages)`);
}

await mkdir(DOCS, { recursive: true });
for (const language of ["en", "dv"]) {
    for (const scheme of SCHEMES)
        await mkdir(`${PUBLIC}/${language}/${scheme}`, { recursive: true });
    await mkdir(`${ALL}/${language}`, { recursive: true });
}

try {
    console.log("Preparing the organization");
    const office = await prepareOrganization();
    for (const language of LANGUAGES) await runWorkflow(office, language);

    console.log("Landing and sign-in");
    for (const language of LANGUAGES) {
        const visitor = await session(language);
        await visitor.goto(APP_URL);
        await finishedLandingPage(visitor, language);
        await visitor.context().close();
    }
    const guest = await session("en");
    await guest.goto(APP_URL);
    await shoot(guest, "landing");
    await guest.goto(`${ORG_URL}/login`);
    await shoot(guest, "login");
} finally {
    await browser.close();
}
