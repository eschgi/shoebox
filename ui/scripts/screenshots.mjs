#!/usr/bin/env node
// Captures the key screens on the mock backend for review (the timeline and its menu Show, Shoebox's menu on a
// right-click, a day selected, the timeline by month, the viewer, a slideshow, Albums, Folders with a folder dragged
// onto another and a long move, the search window and its page of results, Duplicates, From phone, Settings and the
// first start), in English and the timeline, Folders, Duplicates and From phone in German and Italian, where longer
// words find a button too narrow; and the phone's page, from its build (npm run build), with Shoebox's answers stood in for:
//
//     node scripts/screenshots.mjs <folder>
//
// Uses the mock dev server on http://localhost:27320 when it runs (npm run dev:mock), else starts one and stops it at
// the end. Needs Playwright with Chromium, which it loads the CommonJS way so that a global installation is found.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const uiDirectory = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outDirectory = path.resolve(process.argv[2] ?? "screenshots");
const base = process.env.SHOEBOX_UI_URL ?? "http://localhost:27320/";

async function reachable(url) {
  try {
    const response = await fetch(url);
    return response.ok;
  } catch {
    return false;
  }
}

async function startServer() {
  if (await reachable(base)) {
    return null;
  }
  const vitePackage = require.resolve("vite/package.json", { paths: [uiDirectory] });
  const vite = path.join(path.dirname(vitePackage), require(vitePackage).bin.vite);
  const server = spawn(process.execPath, [vite, "--mode", "mock"], { cwd: uiDirectory, stdio: "ignore" });
  for (let attempt = 0; attempt < 150; attempt += 1) {
    if (await reachable(base)) {
      return server;
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  server.kill();
  throw new Error(`The mock dev server did not answer at ${base}`);
}

/** Waits until the fonts are in and every image on the screen has loaded. */
async function settled(page) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForFunction(() => [...document.images].every((image) => image.complete), undefined, { timeout: 15000 });
  await page.waitForTimeout(250);
}

async function capture(page, name) {
  await settled(page);
  const file = path.join(outDirectory, `${name}.png`);
  await page.screenshot({ path: file });
  console.log(file);
}

/** The middle of what a locator finds, where the pointer goes to press or drop on it. */
async function centre(locator) {
  const box = await locator.boundingBox();
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/** A folder of the page Folders' tree, by its name. */
function treeRow(page, name) {
  return page
    .locator(".folder-tree-rows .folder-tree-row", { has: page.locator(".folder-tree-name", { hasText: new RegExp(`^${name}$`) }) })
    .first();
}

async function openTimeline(page, query) {
  await page.goto(`${base}?tick=0${query}`);
  await page.waitForSelector(".tile img");
}

const PHONE_TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2" };

/**
 * The phone's page from dist/phone at a made-up address, with Shoebox's answers stood in for: `/api/info` says what
 * `info` holds, a password given is right, and every file is taken at once.
 */
async function phonePage(browser, info, language) {
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
    locale: language,
    colorScheme: "dark",
  });
  const page = await context.newPage();
  let allowed = info.allowed;
  let uploads = 0;
  await page.route("http://shoebox.test/**", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    if (url.pathname === "/api/info") {
      return route.fulfill({ json: { ...info, allowed, chunkSize: 20 * 1024 * 1024, version: "0.1.0" } });
    }
    if (url.pathname === "/api/session") {
      allowed = true;
      return route.fulfill({ status: 204 });
    }
    if (url.pathname === "/tus/" && request.method() === "POST") {
      uploads += 1;
      return route.fulfill({ status: 201, headers: { "tus-resumable": "1.0.0", location: `/tus/${uploads}` } });
    }
    if (url.pathname.startsWith("/tus/") && request.method() === "PATCH") {
      const length = request.postDataBuffer()?.length ?? 0;
      const offset = Number(request.headers()["upload-offset"] ?? 0);
      return route.fulfill({ status: 204, headers: { "tus-resumable": "1.0.0", "upload-offset": String(offset + length) } });
    }
    const file = path.join(uiDirectory, "dist", "phone", url.pathname === "/" ? "index.html" : url.pathname);
    if (!existsSync(file)) {
      return route.fulfill({ status: 404 });
    }
    return route.fulfill({
      body: await readFile(file),
      headers: { "content-type": PHONE_TYPES[path.extname(file)] ?? "application/octet-stream" },
    });
  });
  await page.goto("http://shoebox.test/");
  return { context, page };
}

async function main() {
  await mkdir(outDirectory, { recursive: true });
  const server = await startServer();
  const browser = await chromium.launch();
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("console", (message) => {
      if (message.type() === "error") {
        errors.push(message.text());
      }
    });

    await openTimeline(page, "");
    await capture(page, "timeline");

    // Show, open: each kind of file the library holds, with how many.
    await page.getByRole("button", { name: /^Show: / }).click();
    await page.waitForSelector('[role="menuitemradio"]');
    await capture(page, "show");
    await page.keyboard.press("Escape");

    // Shoebox's menu on a right-click, with Add to album open beside it; the click selected the photo.
    const pressed = await centre(page.locator(".tile").nth(2));
    await page.mouse.click(pressed.x, pressed.y, { button: "right" });
    await page.waitForSelector(".context-menu[data-placed]");
    await page.locator(".context-menu .context-item", { hasText: "Add to album" }).hover();
    await page.waitForSelector(".context-submenu");
    await capture(page, "menu");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");

    await page.locator(".daycheck").first().click();
    await page.locator(".page-header-selecting .btn-primary").click();
    await page.waitForSelector(".picker-popover");
    await capture(page, "selected-day");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");

    await page.getByRole("button", { name: /^Sort: / }).click();
    await page.getByRole("menuitemradio", { name: "Month" }).click();
    await page.waitForSelector(".month[data-selectable]");
    // Off the tiles, which show their circle under the pointer.
    await page.mouse.move(4, 4);
    await capture(page, "timeline-by-month");
    await page.getByRole("button", { name: /^Sort: / }).click();
    await page.getByRole("menuitemradio", { name: "Day" }).click();
    await page.waitForSelector(".day");

    // A double-click opens; its first click selects, as in Explorer.
    await page.locator(".tile-open").nth(3).dblclick();
    await page.waitForSelector(".viewer .details-sections");
    await page.waitForSelector(".viewer-original[data-loaded]");
    await capture(page, "viewer");

    // A slideshow from the item shown, with its controls up as the mouse moves; Esc gives the viewer back.
    await page.locator('.viewer-actions button[aria-label="Slideshow"]').click();
    await page.waitForSelector(".slideshow .slide[data-ready]");
    await page.mouse.move(720, 450);
    await page.mouse.move(730, 460);
    await capture(page, "slideshow");
    await page.keyboard.press("Escape");
    await page.waitForSelector(".viewer");
    await page.keyboard.press("Escape");
    await page.waitForSelector(".viewer", { state: "detached" });
    await page.keyboard.press("Escape");

    await page.locator(".nav-row").nth(1).click();
    await page.waitForSelector(".album-card img");
    await capture(page, "albums");

    // Folders, at a weekend's folder: its photos, then its files, a size smaller so that they show.
    await page.locator(".nav-row").nth(2).click();
    await page.waitForSelector(".folder-tree");
    await treeRow(page, "2026").locator(".folder-tree-chevron").click();
    await treeRow(page, "2026-11 Alps weekend").locator(".folder-tree-pick").click();
    await page.waitForSelector("#timeline .tile img");
    const size = page.getByRole("slider", { name: "Thumbnail size" });
    await size.focus();
    await page.keyboard.press("ArrowLeft");
    await size.blur();
    await page.mouse.move(4, 4);
    await capture(page, "folders");
    await size.focus();
    await page.keyboard.press("ArrowRight");
    await size.blur();

    // A subfolder dragged onto a folder of the tree, before it is let go; Esc cancels it.
    await treeRow(page, "Pictures").locator(".folder-tree-pick").click();
    const dragged = await centre(page.locator("#timeline .cell", { hasText: "Saved Pictures" }));
    const target = await centre(treeRow(page, "Videos"));
    await page.mouse.move(dragged.x, dragged.y);
    await page.mouse.down();
    await page.mouse.move(target.x, target.y, { steps: 12 });
    await page.waitForSelector(".drag-ghost");
    await capture(page, "drag");
    await page.keyboard.press("Escape");
    await page.mouse.up();

    // A folder moved to another drive: the card with how far it is, then Stop, which leaves it whole.
    await page.locator("#timeline .cell-open", { hasText: "Camera Roll" }).click();
    await page.getByRole("button", { name: /^Move to/ }).first().click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("radio", { name: /^Photos/ }).first().click();
    await dialog.getByRole("button", { name: /^Move/ }).last().click();
    await page.waitForFunction(() => /(?:^|\D)[2-9]\d\s?%/.test(document.querySelector(".transfer-card")?.textContent ?? ""));
    await page.mouse.move(4, 4);
    await capture(page, "transfer");
    await page.locator(".transfer-card").getByRole("button", { name: "Stop" }).click();
    await page.waitForSelector(".transfer-card", { state: "detached" });
    await page.keyboard.press("Escape");

    await page.keyboard.press("Control+k");
    await page.waitForSelector(".palette");
    await capture(page, "search");
    await page.keyboard.type("alps");
    await page.waitForSelector(".palette-tile img");
    await capture(page, "search-alps");
    await page.keyboard.press("Control+Enter");
    await page.waitForSelector(".search-album img");
    await capture(page, "search-results");

    await page.goto(`${base}?tick=0&receive=on`);
    await page.locator(".nav-row").nth(3).click();
    await page.waitForSelector(".duplicate-preview img");
    await capture(page, "duplicates");

    await page.locator(".nav-row").nth(4).click();
    await page.waitForSelector(".delivery-thumb img");
    await capture(page, "from-phone");

    await page.locator(".nav-row", { hasText: "Settings" }).click();
    await page.locator("#settings-tab-library").click();
    await page.waitForSelector(".settings-card .folder-row");
    await capture(page, "settings");
    await page.locator("#settings-tab-clicks").click();
    await page.waitForSelector(".try-tiles");
    await capture(page, "settings-clicks");

    for (const language of ["de", "it"]) {
      await page.goto(`${base}?tick=0&receive=on&network=hotspot&lang=${language}`);
      await page.locator(".nav-row").nth(2).click();
      await page.waitForSelector(".folder-tree");
      await treeRow(page, "Pictures").locator(".folder-tree-pick").click();
      await page.waitForSelector("#timeline .cell");
      await capture(page, `folders-${language}`);
      await page.locator(".nav-row").nth(3).click();
      await page.waitForSelector(".duplicate-preview img");
      await capture(page, `duplicates-${language}`);
      await page.locator(".nav-row").nth(4).click();
      await page.waitForSelector(".delivery-thumb img");
      await capture(page, `from-phone-${language}`);
    }

    await page.goto(`${base}?tick=0&firstRun=1`);
    await page.waitForFunction(() => document.querySelectorAll(".start-folder-files").length >= 3);
    await capture(page, "first-start");

    for (const language of ["de", "it"]) {
      await openTimeline(page, `&lang=${language}`);
      await capture(page, `timeline-${language}`);
    }

    await openTimeline(page, "&lang=de");
    await page.locator(".daycheck").first().click();
    await capture(page, "selected-day-de");

    if (existsSync(path.join(uiDirectory, "dist", "phone", "index.html"))) {
      const info = {
        computer: "ANNA-PC",
        folder: "Pictures › Vom Handy",
        filesFolder: "Downloads › Vom Handy",
        password: true,
        allowed: false,
      };
      const german = await phonePage(browser, info, "de-CH");
      await german.page.waitForSelector("#phone-password");
      await german.page.fill("#phone-password", "girasole-27");
      await capture(german.page, "phone-start-de");
      await german.context.close();

      const english = await phonePage(
        browser,
        { ...info, folder: "Pictures › From phone", filesFolder: "Downloads › From phone", password: false, allowed: true },
        "en-GB",
      );
      await english.page.waitForSelector(".phone-big");
      const photos = ["alps-01", "alps-02", "alps-03"].map((name) => path.join(uiDirectory, "dev", "public", "photos", `${name}.jpg`));
      await english.page.locator('input[type="file"]').first().setInputFiles(photos.filter((photo) => existsSync(photo)));
      await english.page.waitForSelector(".phone-row[data-state='sent']");
      await english.page.getByRole("heading", { name: /sent$/ }).waitFor();
      await capture(english.page, "phone-sent");
      await english.context.close();
    } else {
      console.warn("No dist/phone: npm run build first for the phone's page.");
    }

    if (errors.length > 0) {
      console.error(`The page reported errors:\n${errors.join("\n")}`);
      process.exitCode = 1;
    }
  } finally {
    await browser.close();
    server?.kill();
  }
}

await main();
