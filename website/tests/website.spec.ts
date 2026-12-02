import { expect, test } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { readFileSync } from "node:fs";

const slugs = (
  JSON.parse(readFileSync("../guide/meta.json", "utf8")).pages as string[]
).filter((slug) => !slug.startsWith("---"));

test("all guide pages compile with localized links and correct titles", async ({
  request,
}) => {
  for (const locale of ["en", "vi"]) {
    for (const slug of slugs) {
      const file = `../guide/${slug}${locale === "vi" ? ".vi" : ""}.mdx`;
      const title = JSON.parse(
        readFileSync(file, "utf8").match(/^title: (.+)$/m)![1],
      );
      const response = await request.get(
        `/${locale}/docs${slug === "index" ? "" : `/${slug}`}`,
      );
      expect(response.status(), `${locale}/${slug}`).toBe(200);
      const html = await response.text();
      expect(html).toContain(title.replaceAll("&", "&amp;"));
      expect(html).toContain(`<html lang="${locale}"`);
      const rawContentLinks = [
        ...html.matchAll(/href="((?:\/|\.\/)[^"\s]*\.mdx(?:#[^"]*)?)"/g),
      ].map((match) => match[1]);
      expect(rawContentLinks).toEqual([]);
    }
  }
});

test("install tabs work with keyboard and copy the selected platform command", async ({
  page,
  context,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/en");
  await expect(page.getByRole("heading", { level: 1 })).toContainText(
    "Anime from your terminal",
  );
  await page.getByRole("tab", { name: "Linux", exact: true }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(
    page.getByRole("tab", { name: "Windows", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
  await page.getByRole("button", { name: "Copy install command" }).click();
  await expect(page.getByRole("status")).toContainText("Command copied.");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
    "install.ps1 | iex",
  );
});

test("homepage exposes the CLI wordmark and keeps it visible with reduced motion", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/en");

  const wordmark = page.getByRole("img", { name: "NekoStream" });
  await expect(wordmark).toBeVisible();
  await expect(wordmark.locator(".cli-wordmark-line")).toHaveCount(3);
  await expect(wordmark.locator(".cli-wordmark-line").first()).toHaveCSS(
    "opacity",
    "1",
  );
});

test("language switch preserves the guide page and theme preference", async ({
  page,
}) => {
  await page.goto("/en/docs/installation");
  await page.getByRole("button", { name: "Toggle color theme" }).click();
  await expect(page.locator("html")).not.toHaveClass(/dark/);
  await page.getByRole("link", { name: "Chuyển sang tiếng Việt" }).click();
  await expect(page).toHaveURL("/vi/docs/installation");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Cài đặt");
  await expect(page.locator("html")).toHaveAttribute("lang", "vi");
  await expect(page.locator("html")).not.toHaveClass(/dark/);
  await page.reload();
  await expect(page.locator("html")).not.toHaveClass(/dark/);
});

test("keyboard search finds and opens English documentation", async ({
  page,
}) => {
  await page.goto("/en");
  await page.keyboard.press("Control+k");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByRole("combobox").fill("playback");
  const result = dialog
    .getByRole("option")
    .filter({ hasText: "Playback" })
    .first();
  await expect(result).toBeVisible();
  await result.click();
  await expect(page).toHaveURL(/\/en\/docs\/playback/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Playback");
});

test("search indexes Vietnamese content separately", async ({ request }) => {
  const response = await request.get("/api/search?query=phụ%20đề&locale=vi");
  expect(response.ok()).toBeTruthy();
  const results = await response.json();
  expect(results.length).toBeGreaterThan(0);
  for (const result of results) expect(result.url).toContain("/vi/docs");
});

test("mobile navigation, guide sidebar, and content fit a small screen", async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 812 });
  await page.goto("/vi");
  await page.getByRole("button", { name: "Mở menu", exact: true }).click();
  await page
    .getByRole("navigation", { name: "Điều hướng di động" })
    .getByRole("link", { name: "Hướng dẫn" })
    .click();
  await expect(page).toHaveURL("/vi/docs");
  await page.locator("#nd-subnav button").last().click();
  const link = page
    .getByRole("link", { name: "Cài đặt", exact: true })
    .filter({ visible: true })
    .first();
  await link.click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Cài đặt");
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= window.innerWidth,
    ),
  ).toBeTruthy();
  await page.screenshot({
    path: "test-results/docs-mobile.png",
    fullPage: true,
  });
});

for (const mode of ["dark", "light"]) {
  test(`homepage and docs meet WCAG AA in ${mode} mode`, async ({ page }) => {
    await page.addInitScript(
      (theme) => localStorage.setItem("theme", theme),
      mode,
    );
    for (const path of ["/en", "/en/docs/installation", "/vi/docs/playback"]) {
      await page.goto(path);
      await page.getByRole("heading", { level: 1 }).waitFor();
      const scan = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      expect(
        scan.violations.map(({ id, nodes }) => ({
          id,
          elements: nodes.map((node) => node.target),
        })),
      ).toEqual([]);
    }
    await page.goto("/en");
    await page.screenshot({
      path: `test-results/home-${mode}.png`,
      fullPage: true,
    });
  });
}

test("unknown docs return a helpful 404", async ({ page }) => {
  const response = await page.goto("/en/docs/does-not-exist");
  expect(response?.status()).toBe(404);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("404");
});

test("landing pages fit phone, tablet, and desktop viewports in both languages", async ({
  page,
}) => {
  for (const locale of ["en", "vi"]) {
    await page.goto(`/${locale}`);
    for (const width of [320, 390, 768, 1024, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= window.innerWidth,
        ),
        `${locale} at ${width}px`,
      ).toBeTruthy();
      const installation = await page.locator(".install-command").boundingBox();
      expect(installation).not.toBeNull();
      expect(installation!.y + installation!.height).toBeLessThanOrEqual(900);
    }
  }
});

test("sticky documentation navigation stays below the site header", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  for (const locale of ["en", "vi"]) {
    for (const width of [320, 375, 768, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(`/${locale}/docs/installation`);
      await expect
        .poll(() => page.evaluate(() => document.documentElement.scrollWidth))
        .toBeLessThanOrEqual(width);
      await page.evaluate(() => window.scrollTo(0, 400));
      const header = await page.locator(".site-header").boundingBox();
      expect(header).not.toBeNull();
      for (const selector of ["#nd-subnav", "#nd-sidebar", "#nd-toc"]) {
        const navigation = page.locator(selector);
        if (!(await navigation.isVisible())) continue;
        const box = await navigation.boundingBox();
        expect(box, selector).not.toBeNull();
        expect(box!.y, `${selector} at ${width}px`).toBeGreaterThanOrEqual(
          header!.y + header!.height - 1,
        );
      }
      const skipLink = page.locator(".skip-link");
      await skipLink.focus();
      await skipLink.press("Enter");
      await expect(page.locator("#main-content")).toBeFocused();
    }
  }
});

test("Markdown exports serve the guide pages linked by llms.txt", async ({
  request,
}) => {
  const index = await request.get("/llms.txt");
  expect(index.ok()).toBeTruthy();
  expect(await index.text()).toContain("/en/docs/installation.md");
  for (const locale of ["en", "vi"]) {
    const response = await request.get(`/${locale}/docs/installation.md`);
    expect(response.status()).toBe(200);
    expect(response.headers()["content-type"]).toContain("text/markdown");
    expect(await response.text()).toContain("nekostream doctor --json");
  }
});
