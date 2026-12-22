import { test } from "@playwright/test";
import { prepareOrganization, saveOfficeSession } from "./support/app";

test("Kashikeyo Inc. and its people are ready", async ({ browser }) => {
    const admin = await prepareOrganization(browser);
    await saveOfficeSession(admin);
    await admin.context().close();
});
