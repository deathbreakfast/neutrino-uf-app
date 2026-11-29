import type { Page } from "@playwright/test";
import { test, expect, seedAuth, waitForHydrated, expectSecretPage } from "./fixtures";

test.use({ timezoneId: "UTC" });

async function openSecret(page: Page, id: string, name: string) {
  await page.goto(`/secrets/${id}`, { waitUntil: "domcontentloaded" });
  await waitForHydrated(page);
  await expectSecretPage(page, name);
}

const tab = (page: Page, name: string) =>
  page.getByTestId("neutrino-secret-tabs").getByRole("tab", { name });

test.describe("pw-secret-page", () => {
  test("pw-secret-page-owner-sees-details-versions-activity-access-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    const { history_secret_id: id, history_secret_name: name } = seeded.fixtures;
    await openSecret(page, id, name);

    await expect(page.getByTestId("neutrino-secret-page-version")).toHaveText("Version 2");
    await expect(page.getByTestId("neutrino-secret-scope")).toHaveText("/e2e/history");
    const actions = page.getByTestId("neutrino-secret-actions");
    await expect(actions.getByRole("button", { name: "Read value", exact: true })).toBeVisible();
    await expect(actions.getByRole("button", { name: "Rotate", exact: true })).toBeVisible();

    const details = page.getByTestId("neutrino-secret-details");
    await expect(details.getByTestId("neutrino-fact-kind")).toContainText("db_password");
    await expect(details.getByTestId("neutrino-fact-created")).toContainText("Kenji Watanabe");
    await expect(details.getByTestId("neutrino-fact-last-read")).toContainText("Kenji Watanabe");

    // Versions: stored-by names, never a value.
    const versions = page.getByTestId("neutrino-secret-versions");
    await expect(versions).toContainText(
      "Read value reads the current version. Older values stay sealed in the history.",
    );
    await expect(versions).toContainText("Version 2");
    await expect(versions).toContainText("Version 1");
    await expect(versions).toContainText("Kenji Watanabe");
    await expect(versions).toContainText("Current");
    await expect(versions).toContainText("Replaced");
    await expect(page.locator("main")).not.toContainText("history-v1");
    await expect(page.locator("main")).not.toContainText("history-v2");

    // Activity: the read, the refused read, the rotate and the create, by name.
    await tab(page, "Activity").click();
    const activity = page.getByTestId("neutrino-secret-activity");
    await expect(activity).toContainText(
      "The secret's owners, and people they give See activity to, can read this.",
    );
    await expect(activity).toContainText("Read version 2", { timeout: 60_000 });
    await expect(activity).toContainText("Tried to read it without access");
    await expect(activity).toContainText("Rotated it to version 2");
    await expect(activity).toContainText("Created it at version 1");
    await expect(activity).toContainText("Ada Okafor");
    await expect(activity).not.toContainText("user:");

    // Reads only drops the rotate and create rows without reloading the page.
    await activity.getByTestId("neutrino-activity-reads-only").getByRole("checkbox").check();
    await expect(activity).not.toContainText("Rotated it to version 2");
    await expect(activity).toContainText("Read version 2");
    await expect(page.getByTestId("neutrino-secret-page-loading")).toHaveCount(0);

    await tab(page, "Access").click();
    await expect(page.getByTestId("neutrino-access-card")).toBeVisible();

    const text = await page.locator("main").innerText();
    expect(text).not.toMatch(/\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/);
  });

  test("pw-secret-page-see-activity-only-happy", async ({ page }) => {
    // Requestor holds See it and See activity on the history secret.
    const seeded = await seedAuth(page, "requestor");
    const { history_secret_id: id, history_secret_name: name } = seeded.fixtures;
    await openSecret(page, id, name);
    await expect(tab(page, "Activity")).toBeVisible();
    await expect(tab(page, "Access")).toHaveCount(0);
    await tab(page, "Activity").click();
    await expect(page.getByTestId("neutrino-secret-activity")).toContainText("Read version 2", {
      timeout: 60_000,
    });
  });

  test("pw-secret-page-view-only-asks-the-owner-sad", async ({ page }) => {
    // Outsider holds See it only: no Read value, no Activity, a Request bar naming the owner.
    const seeded = await seedAuth(page, "outsider");
    const { history_secret_id: id, history_secret_name: name } = seeded.fixtures;
    await openSecret(page, id, name);

    const actions = page.getByTestId("neutrino-secret-actions");
    await expect(actions.getByRole("button", { name: "Read value" })).toHaveCount(0);
    await expect(actions.getByRole("button", { name: "Rotate" })).toHaveCount(0);
    await expect(tab(page, "Versions")).toBeVisible();
    await expect(tab(page, "Activity")).toHaveCount(0);
    await expect(tab(page, "Access")).toHaveCount(0);
    await expect(page.getByTestId("neutrino-fact-last-read")).toHaveCount(0);

    const bar = page.getByTestId("neutrino-request-read-bar");
    await expect(bar).toContainText("You can see this secret, not its value");
    await expect(bar).toContainText("Kenji Watanabe manages access to it.");
    await bar.getByRole("button", { name: "Request Read the value" }).click();
    await expect(
      bar.getByTestId("neutrino-request-read-sent").or(bar.getByText(/already/)),
    ).toBeVisible({ timeout: 60_000 });
    // Later projects in the same lane find the first request still pending.
    const sent = bar.getByTestId("neutrino-request-read-sent");
    if ((await sent.count()) > 0) {
      await expect(sent).toContainText("Request sent to Kenji Watanabe");
    }
  });

  test("pw-secret-page-rename-keeps-scope-path-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    await page.goto("/secrets", { waitUntil: "domcontentloaded" });
    await waitForHydrated(page);
    const name = `e2e-rename-${Date.now()}`;
    await page.getByTestId("neutrino-create-secret-btn").click();
    await page.getByTestId("neutrino-create-name").locator("input").fill(name);
    await page.getByTestId("neutrino-create-scope").locator("input").fill("/e2e/rename");
    await page.getByTestId("neutrino-create-kind").locator("select").selectOption("db_password");
    await page.getByTestId("neutrino-create-plaintext").locator("input").fill("rename-v1");
    await page.getByTestId("neutrino-create-submit").click();
    await expectSecretPage(page, name);

    await page.getByTestId("neutrino-secret-actions").getByRole("button", { name: "More" }).click();
    await page
      .getByRole("menuitem", { name: "Rename" })
      .or(page.getByText("Rename", { exact: true }))
      .first()
      .click();
    const dialog = page.getByTestId("neutrino-rename-dialog");
    await expect(dialog).toBeVisible();
    await expect(dialog.getByTestId("neutrino-rename-scope").locator("input")).toBeDisabled();
    await expect(dialog.getByTestId("neutrino-rename-scope").locator("input")).toHaveValue(
      "/e2e/rename",
    );
    await expect(dialog).toContainText(
      "Apps find this secret by its scope path, so it can't change. To move it, create a new secret there.",
    );
    const renamed = `${name}-primary`;
    await dialog.getByTestId("neutrino-rename-name").locator("input").fill(renamed);
    await dialog.getByTestId("neutrino-rename-save").getByRole("button").click();
    await expectSecretPage(page, renamed);
    await expect(page.getByTestId("neutrino-secret-scope")).toHaveText("/e2e/rename");
  });

  test("pw-secret-page-not-found-sad", async ({ page }) => {
    await seedAuth(page, "admin");
    await page.goto("/secrets/no-such-secret-id", { waitUntil: "domcontentloaded" });
    await waitForHydrated(page);
    const missing = page.getByTestId("neutrino-secret-not-found");
    await expect(missing).toContainText("No secret at this link", { timeout: 60_000 });
    await missing.getByRole("button", { name: "Back to Secrets" }).click();
    await expect(page.getByTestId("neutrino-secrets-list-page")).toBeVisible({
      timeout: 60_000,
    });
  });
});
