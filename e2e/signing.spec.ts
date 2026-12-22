import { createHash } from "node:crypto";
import { expect, test } from "@playwright/test";
import {
    containing,
    eventually,
    json,
    named,
    officeSession,
    props,
    renderPdf,
    type Session,
    savePdfPage,
    send,
    session,
    setting,
    shoot,
    stored,
    word,
} from "./support/app";
import { purchaseRequest } from "./support/documents";
import {
    DIRECTOR,
    FINANCE,
    LANGUAGES,
    ORG_URL,
    PASSWORD,
    PURCHASE,
    REQUESTER,
} from "./support/people";

/**
 * A purchase request at Kashikeyo Inc., from upload to signed copy, as the people involved do it:
 * the requester uploads it, builds a two-level workflow, places a box for each signatory and
 * starts it; Finance signs, then the Managing Director; the signed copy verifies. Each step saves
 * the screenshots the README and the landing page show.
 */
for (const language of LANGUAGES) {
    test.describe(`A purchase request signed in ${language === "en" ? "English" : "Dhivehi"}`, () => {
        test.describe.configure({ mode: "serial" });

        const text = PURCHASE[language];
        let requester: Session;
        let documentId: string;
        let workflowId: string;

        test.beforeAll(async ({ browser }) => {
            // The audit trail and notifications in the run's language.
            const office = await officeSession(browser);
            await setting(office, "audit_trail.mode", text.auditTrail);
            await setting(office, "notifications.mode", text.auditTrail);
            await office.context().close();

            // So everyone's bell shows only this run's notifications.
            for (const person of [FINANCE, DIRECTOR]) {
                const signer = await session(browser, language, person);
                await send(signer, "POST", "/notification-reads", {});
                await signer.context().close();
            }
            requester = await session(browser, language, REQUESTER);
            await send(requester, "POST", "/notification-reads", {});
        });

        test.afterAll(async () => {
            await requester?.context().close();
        });

        test("the requester uploads the request", async ({ browser }) => {
            await requester.goto(`${ORG_URL}/documents`);
            const known = new Set(
                (await props(requester)).documents.map(({ id }: { id: string }) => id),
            );

            await requester
                .getByRole("button", named(word(language, "documents.upload")))
                .first()
                .click();
            const drawer = requester.getByRole("dialog");
            await drawer.locator('input[type="file"]').setInputFiles({
                name: text.filename,
                mimeType: "application/pdf",
                buffer: await purchaseRequest(browser, language),
            });
            const sent = stored(requester);
            await drawer
                .getByRole(
                    "button",
                    named(word(language, "documents.uploader.submitCount_one", { count: "1" })),
                )
                .click();
            // The drawer hands the file to the upload tray and closes.
            await expect(drawer).toBeHidden();
            await sent;

            const document = await eventually("the upload to finish", async () => {
                await requester.goto(`${ORG_URL}/documents`);
                return (await props(requester)).documents.find(
                    ({ id, upload_ended }: { id: string; upload_ended: string | null }) =>
                        !known.has(id) && upload_ended,
                );
            });
            documentId = document.id;
            await expect(requester.getByText(containing(text.filename)).first()).toBeVisible();
            await shoot(requester, "1-documents", { landing: true });
        });

        test("builds a two-level workflow and places a box for each signatory", async () => {
            const { signatories } = await json(requester, "GET", "/eligible-signatories");
            const idOf = ({ email }: { email: string }) =>
                signatories.find((user: { email: string }) => user.email === email).id;
            ({ id: workflowId } = await json(
                requester,
                "POST",
                `/documents/${documentId}/workflows`,
                {
                    name: text.workflow,
                    levels: [
                        { name: text.levels[0], user_ids: [idOf(FINANCE)] },
                        { name: text.levels[1], user_ids: [idOf(DIRECTOR)] },
                    ],
                },
            ));

            await requester.goto(`${ORG_URL}/workflows/${workflowId}/signature-placement`);
            const start = requester.getByRole(
                "button",
                named(word(language, "workflows.signaturePlacement.startWorkflow")),
            );
            // Nobody has a box yet, so it can't start.
            await expect(start).toBeDisabled();

            const [finance, director] = (await props(requester)).levels.map(
                (level: { participants: { id: string }[] }) => level.participants[0],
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
            await expect(start).toBeEnabled();
            const toolbar = requester.getByRole("toolbar");
            await expect(toolbar).toBeVisible();

            // Small enough that the whole page, with both boxes, fits on screen.
            const zoomOut = toolbar.getByRole(
                "button",
                named(word(language, "workflows.pdfSignaturePlacement.zoomOut")),
            );
            for (let step = 0; step < 5; step++) await zoomOut.click();
            await requester.mouse.move(0, 0);
            // Down to the signature boxes at the foot of the page.
            await requester.evaluate(() => window.scrollTo(0, 130));
            await shoot(requester, "2-signature-placement", { landing: true });
        });

        test("starting it asks Finance to sign first", async ({ browser }) => {
            await requester.evaluate(() => window.scrollTo(0, 0));
            await requester
                .getByRole(
                    "button",
                    named(word(language, "workflows.signaturePlacement.startWorkflow")),
                )
                .click();
            const confirmation = requester.getByRole("dialog");
            await confirmation
                .getByRole("button", named(word(language, "workflows.workflows.startWorkflow")))
                .click();
            await requester.waitForURL(`**/workflows/${workflowId}/approvals`);

            const { workflow } = await props(requester);
            expect(workflow.status).toBe("pending");
            expect(workflow.current_level).toBe(1);
            await shoot(requester, "3-approvals-pending");

            // Finance has it waiting; the Managing Director doesn't yet.
            const finance = await session(browser, language, FINANCE);
            await finance.goto(`${ORG_URL}/workflows/${workflowId}/review`);
            expect((await props(finance)).participation.can_decide).toBe(true);
            await finance.context().close();
            const director = await session(browser, language, DIRECTOR);
            const early = await director.goto(`${ORG_URL}/workflows/${workflowId}/review`);
            const canDecide = early?.ok() && (await props(director)).participation?.can_decide;
            expect(canDecide).toBeFalsy();
            await director.context().close();
        });

        test("Finance signs, then the Managing Director", async ({ browser }) => {
            for (const person of [FINANCE, DIRECTOR]) {
                const signer = await session(browser, language, person);
                if (person === FINANCE) {
                    await signer.goto(`${ORG_URL}/signatures`);
                    await shoot(signer, "4-saved-signature");
                }
                await signer.goto(`${ORG_URL}/workflows/${workflowId}/review`);
                if (person === FINANCE) await shoot(signer, "6-review", { landing: true });

                const approve = named(word(language, "workflows.review.approveAndSign2"));
                await signer.getByRole("button", approve).first().click();
                const confirmation = signer.getByRole("dialog");
                // Where the organization has people confirm it's them before signing. The field
                // appears with the dialog, so ask the page rather than look for it straight away.
                const { participation } = await props(signer);
                if (participation.must_confirm_identity)
                    await confirmation
                        .getByLabel(word(language, "workflows.review.yourPassword"))
                        .fill(PASSWORD);
                await confirmation.getByRole("button", approve).click();
                await expect(confirmation).toBeHidden();
                await signer.context().close();
            }

            await requester.goto(`${ORG_URL}/workflows/${workflowId}/approvals`);
            const status = await eventually("the workflow to be approved", async () => {
                await requester.reload();
                const { workflow } = await props(requester);
                return workflow.status === "approved" && workflow.status;
            });
            expect(status).toBe("approved");
        });

        test("the signed copy verifies, with its audit trail", async ({ browser, request }) => {
            const signed = await eventually("the signed copy", async () => {
                const response = await requester.request.get(
                    `${ORG_URL}/workflows/${workflowId}/signed-document/file`,
                );
                return response.ok() && response.body();
            });
            expect(signed.subarray(0, 5).toString()).toBe("%PDF-");

            // Anyone can check a copy on the public PDF check, by its fingerprint.
            const sha256 = createHash("sha256").update(signed).digest("hex");
            const check = await request.get(`${ORG_URL}/verify/${sha256}`, {
                headers: { Accept: "application/json" },
            });
            expect(check.ok()).toBe(true);
            expect((await check.json()).signed_copy).toBeTruthy();

            await requester.goto(`${ORG_URL}/workflows/${workflowId}/approvals`);
            await shoot(requester, "7-approvals-signed", { landing: true });

            if (language === "en") {
                // The requester hears that it's approved and that the signed copy is ready.
                await requester.goto(`${ORG_URL}/dashboard`);
                await requester
                    .getByRole("button", {
                        name: new RegExp(`^${word(language, "layout.bell.label")}`),
                    })
                    .first()
                    .click();
                await expect(
                    requester.getByText(word(language, "layout.bell.seeAll")),
                ).toBeVisible();
                await shoot(requester, "5-notification");
                await requester.keyboard.press("Escape");
            }

            // The signed page, then the audit trail after it.
            const pages = await renderPdf(browser, signed);
            expect(pages.length).toBeGreaterThanOrEqual(2);
            await savePdfPage(language, "8-signed-page", pages[0]);
            await savePdfPage(language, "9-audit-trail", pages[1]);
        });
    });
}
