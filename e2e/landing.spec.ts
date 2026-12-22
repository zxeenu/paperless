import { expect, test } from "@playwright/test";
import { containing, saveFullPage, saveSection, session, shoot, word } from "./support/app";
import { APP_URL, LANGUAGES, ORG_URL } from "./support/people";

/**
 * The landing page shows the screenshots the signing tests just took, in the visitor's language
 * and colour scheme, and opens them in one viewer that the arrow keys move through. Runs after the
 * signing tests, so the finished page is saved with the new pictures.
 */
for (const language of LANGUAGES) {
    test(`the landing page's tour, in ${language === "en" ? "English" : "Dhivehi"}`, async ({
        browser,
    }) => {
        const visitor = await session(browser, language);
        await visitor.goto(APP_URL);

        const tour = visitor.locator("#tour");
        const pictures = tour.locator("img");
        await pictures.first().scrollIntoViewIfNeeded();
        await expect(pictures.first()).toHaveAttribute(
            "src",
            new RegExp(`/images/${language}/light/`),
        );

        // Images load as they're scrolled to.
        await visitor.evaluate(async () => {
            for (let y = 0; y < document.body.scrollHeight; y += 500) {
                window.scrollTo(0, y);
                await new Promise((resolve) => setTimeout(resolve, 150));
            }
            await Promise.all(
                [...document.images].map((image) =>
                    image.complete
                        ? null
                        : new Promise((done) => image.addEventListener("load", done)),
                ),
            );
            window.scrollTo(0, 0);
        });
        for (const picture of await pictures.all())
            expect(
                await picture.evaluate((image: HTMLImageElement) => image.naturalWidth),
            ).toBeGreaterThan(0);
        await saveFullPage(visitor, "landing-full");
        await saveSection(tour, visitor.language, "landing-tour");

        // The viewer opens on the one chosen and moves the way the page reads, round to the start.
        await pictures.first().click();
        const viewer = visitor.getByRole("dialog");
        const count = (current: number) =>
            containing(
                word(language, "public.landing.slideCount", { current: `${current}`, total: "6" }),
            );
        await expect(viewer).toContainText(count(1));
        const forward = language === "dv" ? "ArrowLeft" : "ArrowRight";
        await visitor.keyboard.press(forward);
        await expect(viewer).toContainText(count(2));
        await visitor.keyboard.press(language === "dv" ? "ArrowRight" : "ArrowLeft");
        await visitor.keyboard.press(language === "dv" ? "ArrowRight" : "ArrowLeft");
        await expect(viewer).toContainText(count(6));
        await visitor.keyboard.press("Escape");
        await expect(viewer).toBeHidden();

        await visitor.context().close();
    });
}

test("the landing and sign-in pages, for the README", async ({ browser }) => {
    const guest = await session(browser, "en");
    await guest.goto(APP_URL);
    await expect(guest.locator("#tour")).toBeVisible();
    await shoot(guest, "landing");
    await guest.goto(`${ORG_URL}/login`);
    await expect(guest.locator('input[type="password"]')).toBeVisible();
    await shoot(guest, "login");
    await guest.context().close();
});
