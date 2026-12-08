// Takes the screenshots in docs/images and public/images by running one signature workflow, from
// upload to signed copy, against the local app. It drives your installed Chrome and writes a
// document, a workflow and two signatures to the local database.
//
//   npm run dev                      # in another terminal
//   node scripts/screenshots.mjs
//
// The landing page is taken on the platform domain (APP_URL). The workflow runs in an ordinary
// organization (ORG_URL), so the pages show what its members see, without the platform admin
// tabs: its admin (ADMIN_EMAIL) uploads and requests, and two of its other members sign. All of
// them use the password "password".

import { mkdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const APP_URL = (process.env.APP_URL ?? "https://paperless.localhost").replace(/\/$/, "");
const ORG_URL = (process.env.ORG_URL ?? "https://alibase.paperless.localhost").replace(/\/$/, "");
const ADMIN = { email: process.env.ADMIN_EMAIL ?? "ali@example.com", password: "password" };
const ROOT = fileURLToPath(new URL("..", import.meta.url));
const DOCS = `${ROOT}docs/images`;
const PUBLIC = `${ROOT}public/images`;
const VIEWPORT = { width: 1440, height: 900 };
const FILENAME = `services-agreement-${Date.now().toString(36)}.pdf`;

// Your installed Chrome, or another Chromium-based browser at CHROME_PATH.
const browser = await chromium.launch(
    process.env.CHROME_PATH
        ? { executablePath: process.env.CHROME_PATH, headless: true }
        : { channel: "chrome", headless: true },
);

async function session(user) {
    // Node, which sends the script's own requests, doesn't trust mkcert's local authority.
    const context = await browser.newContext({
        viewport: VIEWPORT,
        deviceScaleFactor: 2,
        ignoreHTTPSErrors: true,
    });
    const page = await context.newPage();
    if (user) await signIn(page, user);
    return page;
}

async function signIn(page, { email, password }) {
    await page.goto(`${ORG_URL}/login`);
    await page.locator('input[type="email"], input[name="email"]').first().fill(email);
    await page.locator('input[type="password"]').fill(password);
    await page.getByRole("button", { name: "Sign in" }).click();
    await page.waitForURL((url) => !url.pathname.startsWith("/login"));
}

async function shoot(page, name, { landing = false, fullPage = false } = {}) {
    await page.waitForLoadState("networkidle");
    await page.waitForTimeout(400);
    await writeFile(`${DOCS}/${name}.png`, await page.screenshot({ fullPage }));
    // The landing page gets lighter copies.
    if (landing)
        await writeFile(
            `${PUBLIC}/${name}.jpg`,
            await page.screenshot({ fullPage, type: "jpeg", quality: 80 }),
        );
    console.log(`  ${name}.png`);
}

/** The props of the Inertia page currently shown. */
async function props(page) {
    return page.evaluate(
        () => JSON.parse(document.querySelector('script[data-page="app"]').textContent).props,
    );
}

async function json(page, method, path, data) {
    const response = await page.request.fetch(`${ORG_URL}${path}`, {
        method,
        data,
        // Same-origin requests pass the CSRF check, as they do from the app's own pages.
        headers: { Accept: "application/json", Origin: ORG_URL, "Sec-Fetch-Site": "same-origin" },
    });
    if (!response.ok())
        throw new Error(`${method} ${path}: ${response.status()} ${await response.text()}`);
    return response.json();
}

async function eventually(what, check, { tries = 60, every = 500 } = {}) {
    for (let attempt = 0; attempt < tries; attempt++) {
        const result = await check();
        if (result) return result;
        await new Promise((resolve) => setTimeout(resolve, every));
    }
    throw new Error(`Timed out waiting for ${what}. Is the queue worker running (npm run dev)?`);
}

/** A one-page services agreement with two signature lines, printed by Chrome. */
async function samplePdf() {
    const page = await session();
    await page.setContent(`
        <style>
            @page { size: A4; margin: 0 }
            body { font: 11pt/1.55 Georgia, serif; color: #1f2933; margin: 0; padding: 22mm 24mm }
            h1 { font: 600 20pt/1.2 -apple-system, Helvetica, sans-serif; margin: 0 0 4mm }
            h2 { font: 600 11pt -apple-system, Helvetica, sans-serif; margin: 6mm 0 1mm; color: #0b7285 }
            .meta { color: #52606d; font-size: 10pt; margin-bottom: 8mm }
            .signatures { position: absolute; top: 225mm; left: 24mm; right: 24mm; display: flex; gap: 20mm }
            .signatures div { flex: 1; border-top: 1px solid #1f2933; padding-top: 2mm; font-size: 10pt }
        </style>
        <h1>Services Agreement</h1>
        <div class="meta">Between Paperless Maldives Pvt Ltd and Northwind Logistics · Reference SA-2026-114</div>
        <h2>1. Scope</h2>
        <p>Northwind Logistics will provide warehousing, last-mile delivery and returns handling for the
        client's Malé and Hulhumalé customers, as set out in Schedule A.</p>
        <h2>2. Term</h2>
        <p>This agreement starts on 1 January 2027 and runs for twelve months. Either party may end it
        with sixty days' written notice.</p>
        <h2>3. Fees</h2>
        <p>The client pays the monthly fee in Schedule B within thirty days of each invoice. Fees are
        reviewed once a year by agreement.</p>
        <h2>4. Confidentiality</h2>
        <p>Each party keeps the other's business information confidential, during this agreement and
        for two years after it ends.</p>
        <div class="signatures">
            <div>For Paperless Maldives Pvt Ltd<br>Operations Manager</div>
            <div>For Northwind Logistics<br>Managing Director</div>
        </div>`);
    const bytes = await page.pdf({ format: "A4", printBackground: true });
    await page.context().close();
    return bytes;
}

/** A handwritten-looking signature on a transparent background. */
async function signaturePng(name) {
    const page = await session();
    await page.setContent(`
        <style>body { margin: 0; background: transparent }</style>
        <div id="sig" style="display:inline-block; padding: 10px 24px; font: 64px 'Snell Roundhand', 'Brush Script MT', cursive; color: #1b2a6b">
            ${name}
        </div>`);
    const bytes = await page.locator("#sig").screenshot({ omitBackground: true });
    await page.context().close();
    return bytes;
}

async function uploadSignature(page, name) {
    await page.goto(`${ORG_URL}/signatures`);
    const chooser = page.waitForEvent("filechooser");
    await page
        .getByRole("button", { name: /upload|replace|choose/i })
        .first()
        .click();
    await (await chooser).setFiles({
        name: "signature.png",
        mimeType: "image/png",
        buffer: await signaturePng(name),
    });
    await eventually("the signature to be processed", async () => {
        await page.reload();
        return (await props(page)).saved_signature;
    });
}

/** Renders every page of a PDF to PNG with the app's own pdf.js, in the browser. */
async function renderPdf(bytes) {
    const page = await session();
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

await mkdir(DOCS, { recursive: true });
await mkdir(PUBLIC, { recursive: true });

try {
    console.log("Landing and sign-in");
    const guest = await session();
    await guest.goto(APP_URL);
    await shoot(guest, "landing");
    await guest.goto(`${ORG_URL}/login`);
    // Locally the form comes filled in with the development admin, who isn't in this organization.
    await guest.locator('input[type="email"]').fill("");
    await guest.locator('input[type="password"]').fill("");
    await shoot(guest, "login");
    await guest.context().close();

    console.log("Uploading the agreement");
    const admin = await session(ADMIN);
    // So the bell shows only this run's notifications.
    await json(admin, "POST", "/notification-reads", {});
    await admin.goto(`${ORG_URL}/documents`);
    const pdf = await samplePdf();
    await admin.getByRole("button", { name: "Upload", exact: true }).click();
    const chooser = admin.waitForEvent("filechooser");
    await admin.getByRole("dialog").getByText("Choose a PDF").click();
    await (await chooser).setFiles({ name: FILENAME, mimeType: "application/pdf", buffer: pdf });
    await admin.getByRole("button", { name: "Upload document" }).click();
    await admin.getByText("Upload complete").waitFor();
    await admin.keyboard.press("Escape");
    const document = await eventually("the upload to complete", async () => {
        await admin.reload();
        return (await props(admin)).documents.find(
            (doc) => doc.original_filename === FILENAME && doc.upload_ended,
        );
    });
    await shoot(admin, "1-documents");

    console.log("Building the workflow");
    const { signatories } = await json(admin, "GET", "/eligible-signatories");
    const [first, second] = signatories.filter((user) => user.email !== ADMIN.email);
    const { id: workflowId } = await json(admin, "POST", `/documents/${document.id}/workflows`, {
        name: "Northwind services agreement",
        levels: [
            { name: "Operations", user_ids: [first.id] },
            { name: "Northwind", user_ids: [second.id] },
        ],
    });

    await admin.goto(`${ORG_URL}/workflows/${workflowId}/signature-placement`);
    const [operations, northwind] = (await props(admin)).levels.map(
        (level) => level.participants[0],
    );
    // Just above the signature lines, 225 mm down the A4 page.
    const box = { page: 1, y: 0.69, width: 0.3, height: 0.062, rotation: 0 };
    await json(admin, "PUT", `/workflows/${workflowId}/fields`, {
        fields: [
            { ...box, participant_id: operations.id, x: 0.115 },
            { ...box, participant_id: northwind.id, x: 0.535 },
        ],
    });
    await admin.reload();
    // Small enough that the whole page, with both boxes, fits on screen.
    for (let step = 0; step < 4; step++)
        await admin.getByRole("button", { name: "Zoom out" }).click();
    await admin.mouse.move(0, 0);
    await shoot(admin, "2-signature-placement", { landing: true });

    await json(admin, "POST", `/workflows/${workflowId}/start`, {});
    await admin.goto(`${ORG_URL}/workflows/${workflowId}/approvals`);
    await shoot(admin, "3-approvals-pending");

    const signers = [
        { user: first, participant: operations },
        { user: second, participant: northwind },
    ];
    for (const [index, { user }] of signers.entries()) {
        console.log(`Signing as ${user.name}`);
        const signer = await session({ email: user.email, password: "password" });
        await uploadSignature(signer, user.name);
        if (index === 0) await shoot(signer, "4-saved-signature");

        await signer.goto(`${ORG_URL}/workflows/${workflowId}/review`);
        if (index === 0) await shoot(signer, "6-review", { landing: true });
        await signer.getByRole("button", { name: "Approve and sign" }).first().click();
        await signer.getByRole("dialog").getByRole("button", { name: "Approve and sign" }).click();
        await signer.waitForTimeout(1500);
        await signer.context().close();
    }

    console.log("Waiting for the signed copy");
    const { url } = await eventually("the signed copy", async () => {
        const response = await admin.request.get(
            `${ORG_URL}/workflows/${workflowId}/signed-document/download-link`,
            {
                headers: { Accept: "application/json" },
            },
        );
        return response.ok() && response.json();
    });
    await admin.goto(`${ORG_URL}/workflows/${workflowId}/approvals`);
    await shoot(admin, "7-approvals-signed", { landing: true });

    // The requester hears that it's approved and that the signed copy is ready.
    await admin.goto(`${ORG_URL}/dashboard`);
    await admin
        .getByRole("button", { name: /^Notifications/ })
        .first()
        .click();
    await admin.getByText("See all notifications").waitFor();
    await shoot(admin, "5-notification");
    await admin.keyboard.press("Escape");

    const signed = await (await admin.request.get(url)).body();
    const pages = await renderPdf(signed);
    for (const [name, image] of [
        ["8-signed-page", pages[0]],
        ["9-audit-trail", pages.at(-1)],
    ]) {
        await writeFile(`${DOCS}/${name}.png`, image.png);
        await writeFile(`${PUBLIC}/${name}.jpg`, image.jpeg);
    }
    console.log(`  8-signed-page.png, 9-audit-trail.png (${pages.length} pages)`);
} finally {
    await browser.close();
}
