import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";
import { test, expect, seedAuth, waitForHydrated } from "./fixtures";

const PICKER_PLACEHOLDER = "Search by name";

function unique(prefix: string) {
  return `${prefix}${Math.random().toString(36).slice(2, 8)}`;
}

async function openAclPage(page: Page) {
  const seeded = await seedAuth(page, "admin");
  // A full load of /secrets/acl often forges hydrate before the WASM effects run
  // (see help_spotlight.spec.ts), so hydrate on /secrets and client-navigate.
  await page.goto("/secrets", { waitUntil: "domcontentloaded" });
  await waitForHydrated(page);
  // The shell nav can already be open here; expand it only when it is closed.
  const expandNav = page.getByRole("button", { name: "Expand navigation" });
  await expect(expandNav.or(page.getByRole("button", { name: "Collapse navigation" }))).toBeVisible();
  if (await expandNav.isVisible()) await expandNav.click();
  await page.getByTestId("nav-secrets-acl").getByRole("link").click();
  await expect(page.getByTestId("neutrino-acl-page")).toBeVisible({
    timeout: 15_000,
  });
  // The list can open on a secret the admin can't manage; pick the one they own.
  const select = page.locator("#secrets-acl-secret-select select");
  await expect(
    select.locator(`option[value="${seeded.fixtures.admin_secret_id}"]`),
  ).toBeAttached({ timeout: 15_000 });
  await select.selectOption(seeded.fixtures.admin_secret_id);
  await expect(page.getByTestId("secrets-acl-grant-form")).toBeVisible({
    timeout: 60_000,
  });
}

async function seedPerson(page: Page, display_name: string) {
  const res = await page.request.post("/api/test/person-lab", {
    data: { action: "person", id: unique("grantee"), display_name },
  });
  expect(res.ok()).toBeTruthy();
}

/** Gauge lists a service user by its handle, so the specs look rows up by it. */
async function seedServiceUser(page: Page, display_name: string) {
  const handle = unique("bot-");
  const res = await page.request.post("/api/test/person-lab", {
    data: { action: "service_user", owner: "admin", handle, display_name },
  });
  expect(res.ok()).toBeTruthy();
  return handle;
}

/**
 * Open the picker's list and type `query`. The list opens on a key event, and fill()
 * sends none, so open it with ArrowDown first.
 */
async function searchPicker(page: Page, query: string) {
  const input = page.getByPlaceholder(PICKER_PLACEHOLDER);
  await input.focus();
  if ((await input.getAttribute("aria-expanded")) !== "true") {
    await input.press("ArrowDown");
  }
  await input.fill(query);
  await expect(input).toHaveAttribute("aria-expanded", "true");
}

/** Type into the picker and click the row whose name matches. */
async function pickByName(page: Page, query: string, name: string) {
  await searchPicker(page, query);
  const option = page.getByRole("option", { name: new RegExp(name) });
  await expect(option.first()).toBeVisible({ timeout: 30_000 });
  // The list floats under the box. On a phone, once grants pile up and push the form
  // to the bottom of the page, the row can sit below the viewport where no scroll
  // reaches it, so send the click to the row directly.
  await option.first().dispatchEvent("click");
}

const viewGrants = (page: Page) => page.getByTestId("acl-action-View");

async function grantView(page: Page) {
  await page.getByRole("button", { name: "Grant access" }).click();
}


test.describe("pw-vault-acl", () => {
  test("pw-vault-acl-manage-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    // Cold-load `/secrets` first so the WASM bundle finishes under a route that
    // hydrates reliably; direct `/secrets/acl` can stick in Orbital boot error.
    await page.goto("/secrets", { waitUntil: "domcontentloaded" });
    await waitForHydrated(page);
    await page.goto("/secrets/acl", { waitUntil: "domcontentloaded" });
    await waitForHydrated(page);
    await expect(page.getByTestId("neutrino-acl-page")).toBeVisible({
      timeout: 60_000,
    });
    await expect(page.getByText("Secret access grants", { exact: true })).toBeVisible();
    await expect(page.locator("#secrets-acl-secret-select")).toBeVisible();
    // After hydrate + SecretsGrantManage, either grant form (secret selected) or
    // empty-state copy when no selectable secret is available yet.
    const grantForm = page.getByTestId("secrets-acl-grant-form");
    const emptyPick = page.getByText("Pick a secret to manage grants.", {
      exact: true,
    });
    await expect(grantForm.or(emptyPick)).toBeVisible({ timeout: 60_000 });
  });

  test("pw-vault-acl-grant-person-happy", async ({ page }) => {
    const name = `Grace ${unique("Hopper")}`;
    await openAclPage(page);
    await seedPerson(page, name);
    await pickByName(page, "Grace", name);
    await grantView(page);
    const row = viewGrants(page).getByTestId("acl-grant-row").filter({ hasText: name });
    await expect(row).toBeVisible({ timeout: 60_000 });
    await expect(row).toHaveAttribute("data-kind", "user");
  });

  test("pw-vault-acl-grant-service-user-happy", async ({ page }) => {
    const name = `Deploy ${unique("bot")}`;
    await openAclPage(page);
    const handle = await seedServiceUser(page, name);
    await pickByName(page, "Deploy", name);
    await grantView(page);
    const row = viewGrants(page).getByTestId("acl-grant-row").filter({ hasText: handle });
    await expect(row).toBeVisible({ timeout: 60_000 });
    await expect(row).toHaveAttribute("data-kind", "service_user");
  });

  test("pw-vault-acl-revoke-person-and-service-user-happy", async ({ page }) => {
    const person = `Revoke ${unique("Person")}`;
    const bot = `Revoke ${unique("Bot")}`;
    await openAclPage(page);
    await seedPerson(page, person);
    const handle = await seedServiceUser(page, bot);
    // [name to pick, text the grants list shows for that row]
    const targets: [string, string][] = [
      [person, person],
      [bot, handle],
    ];
    for (const [name, shown] of targets) {
      await pickByName(page, name, name);
      await grantView(page);
      await expect(
        viewGrants(page).getByTestId("acl-grant-row").filter({ hasText: shown }),
      ).toBeVisible({ timeout: 60_000 });
    }
    for (const [, shown] of targets) {
      const row = viewGrants(page)
        .locator("div")
        .filter({ has: page.getByTestId("acl-grant-row").filter({ hasText: shown }) })
        .last();
      await row.getByRole("button", { name: "Revoke" }).click();
      await expect(
        viewGrants(page).getByTestId("acl-grant-row").filter({ hasText: shown }),
      ).toHaveCount(0, { timeout: 60_000 });
    }
  });

  test("pw-vault-acl-grant-nothing-picked-sad", async ({ page }) => {
    await openAclPage(page);
    const before = await viewGrants(page).getByTestId("acl-grant-row").count();
    await grantView(page);
    await expect(
      page.getByText("Pick a person or service user.", { exact: true }),
    ).toBeVisible();
    await expect(viewGrants(page).getByTestId("acl-grant-row")).toHaveCount(before);
  });

  test("pw-vault-acl-picker-short-and-unknown-query-sad", async ({ page }) => {
    await openAclPage(page);
    await searchPicker(page, "G");
    // The hint and result count sit in a status line beside the listbox.
    await expect(page.getByRole("status").getByText("Type 2 or more letters to search.")).toBeVisible();
    // Native selects also expose options; the picker's list is the listbox.
    const pickable = page.getByRole("listbox").getByRole("option", { disabled: false });
    await expect(pickable).toHaveCount(0);
    await searchPicker(page, "Zzqxnobody");
    // "No one matches." only shows once the search answered ("Searching…" before).
    await expect(page.getByRole("status").getByText("No one matches.")).toBeVisible();
    await expect(pickable).toHaveCount(0);
    const before = await viewGrants(page).getByTestId("acl-grant-row").count();
    await grantView(page);
    await expect(viewGrants(page).getByTestId("acl-grant-row")).toHaveCount(before);
  });

  test("pw-vault-acl-no-raw-user-id-field-and-axe", async ({ page }) => {
    await openAclPage(page);
    await expect(page.getByText("User id", { exact: true })).toHaveCount(0);
    await expect(page.getByLabel("User id")).toHaveCount(0);
    await expect(page.getByPlaceholder(PICKER_PLACEHOLDER)).toBeVisible();
    const results = await new AxeBuilder({ page })
      .include("#secrets-acl-grant-form")
      .withTags(["wcag2a", "wcag2aa"])
      .analyze();
    expect(results.violations).toEqual([]);
  });
});
