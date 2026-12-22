import { readFile } from "node:fs/promises";
import type { Browser } from "@playwright/test";
import { ROOT, session } from "./app";
import { type Language, PURCHASE } from "./people";

/** A one-page purchase request with two signature lines, printed by Chrome. */
export async function purchaseRequest(browser: Browser, language: Language) {
    const text = PURCHASE[language];
    const thaana = language === "dv";
    const font = (await readFile(`${ROOT}resources/fonts/Faruma.ttf`)).toString("base64");
    const cells = (tag: string, row: string[]) =>
        row.map((cell) => `<${tag}>${cell}</${tag}>`).join("");
    const page = await session(browser, language);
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
