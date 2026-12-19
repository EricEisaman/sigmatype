import { createRequire } from "node:module";

const require = createRequire(new URL("../web/package.json", import.meta.url));
const { chromium } = require("playwright-core");

const baseUrl = process.env.SIGMATYPE_E2E_URL || "http://127.0.0.1:4173/";
const errors = [];

function assertEqual(actual, expected, label) {
  if (actual !== expected) {
    throw new Error(label + ": expected " + String(expected) + ", got " + String(actual));
  }
}

async function text(page, selector) {
  const value = await page.textContent(selector);
  return value === null ? "" : value.trim();
}

const browser = await chromium.launch({
  headless: true,
  args: [
    "--disable-background-networking",
    "--disable-dev-shm-usage",
    "--disable-extensions",
    "--disable-gpu",
    "--no-first-run",
  ],
});
let page;
try {
  const context = await browser.newContext({
    viewport: { width: 1024, height: 720 },
    deviceScaleFactor: 1,
    reducedMotion: "reduce",
  });
  page = await context.newPage();
  page.on("pageerror", (error) => {
    errors.push(String(error));
  });
  page.on("console", (message) => {
    if (message.type() === "error") {
      errors.push(message.text());
    }
  });
  await page.goto(baseUrl, { waitUntil: "domcontentloaded", timeout: 30000 });
  await page.waitForFunction(() => {
    const status = document.getElementById("wasm-status");
    return status !== null && status.textContent === "WASM ready";
  }, null, { timeout: 30000 });
  assertEqual(await text(page, "#wasm-status"), "WASM ready", "wasm status");
  assertEqual(await text(page, "#font-family"), "Sigma Scholar", "font family");
  assertEqual(await text(page, "#glyph-count"), "2", "glyph count");
  assertEqual(await text(page, "#mapped-count"), "1", "mapped count");
  assertEqual(await text(page, "#validation-count"), "0 issues", "validation count");
  const selected = await text(page, "#selected-glyph-info");
  if (!selected.includes("Sigma") || !selected.includes("U+03A3")) {
    throw new Error("selected glyph info missing Sigma U+03A3: " + selected);
  }
  const validation = await page.evaluate(async () => {
    if (!window.SigmaTypeAgent) {
      throw new Error("SigmaTypeAgent missing");
    }
    return window.SigmaTypeAgent.call("get_validation");
  });
  assertEqual(validation.issue_count, 0, "agent validation issue count");
  const workerProof = await page.evaluate(async () => {
    const exported = await window.SigmaTypeAgent.call("export_font_base64", {
      format: "ttf",
    });
    const imported = await window.SigmaTypeAgent.call("import_font_base64", {
      data: exported.data,
      face_index: 0,
    });
    let importError = "";
    try {
      await window.SigmaTypeAgent.call("import_font_base64", {
        data: "AAAA",
        face_index: 0,
      });
    } catch (error) {
      importError = String(error && error.message ? error.message : error);
    }
    const summary = await window.SigmaTypeAgent.call("get_font_summary");
    await window.SigmaTypeAgent.call("reset_font");
    return {
      exportedFormat: exported.format,
      exportedBytes: exported.byte_length,
      importedFamily: imported.family,
      importedGlyphs: imported.glyph_count,
      importError,
      summaryFamily: summary.family,
      summaryGlyphs: summary.glyph_count,
    };
  });
  assertEqual(workerProof.exportedFormat, "ttf", "worker export format");
  if (!(workerProof.exportedBytes > 0)) {
    throw new Error("worker export byte length was not positive");
  }
  assertEqual(workerProof.importedFamily, "Sigma Scholar", "worker import family");
  assertEqual(workerProof.importedGlyphs, 2, "worker import glyph count");
  if (!workerProof.importError) {
    throw new Error("worker import error did not surface");
  }
  assertEqual(workerProof.summaryFamily, "Sigma Scholar", "summary after worker error");
  assertEqual(workerProof.summaryGlyphs, 2, "glyph count after worker error");
  await page.evaluate(() => {
    const tab = Array.from(document.querySelectorAll(".editor-tab"))
      .find((button) => button.textContent === "Publish");
    if (!tab) {
      throw new Error("Publish tab missing");
    }
    tab.click();
  });
  await page.waitForFunction(() => {
    const explorer = document.getElementById("publish-explorer");
    return explorer !== null
      && explorer.textContent.includes("Published: Sigma Scholar")
      && explorer.textContent.includes("MIT License")
      && explorer.textContent.includes("Current font: Sigma Scholar");
  }, null, { timeout: 30000 });
  const publishProof = await page.evaluate(async () => {
    const catalog = await window.SigmaTypeAgent.call("list_published_fonts");
    const bundle = await window.SigmaTypeAgent.call("prepare_publish_bundle", {});
    const face = new FontFace(
      "Sigma Scholar Publish Proof",
      "url(fonts/sigma-scholar/sigma-scholar.ttf)",
    );
    await face.load();
    return {
      catalogLength: catalog.length,
      catalogDesigner: catalog.at(0).designer,
      catalogLicense: catalog.at(0).license,
      catalogCdn: catalog.at(0).cdn.ttf,
      bundleBytes: bundle.byte_length,
      bundleCss: bundle.css,
      bundleLicense: bundle.metadata.license,
      bundleAttribution: bundle.metadata.attribution,
      faceStatus: face.status,
    };
  });
  if (!(publishProof.catalogLength >= 1)) {
    throw new Error("published catalog empty");
  }
  assertEqual(publishProof.catalogDesigner, "SirFizX", "catalog designer");
  if (!publishProof.catalogLicense.includes("MIT License")) {
    throw new Error("catalog license missing MIT: " + publishProof.catalogLicense);
  }
  if (!publishProof.catalogCdn.includes("cdn.jsdelivr.net/gh/EricEisaman/sigmatype")) {
    throw new Error("catalog CDN URL missing jsDelivr: " + publishProof.catalogCdn);
  }
  if (!(publishProof.bundleBytes > 0)) {
    throw new Error("publish bundle byte length was not positive");
  }
  if (!publishProof.bundleCss.includes("@font-face")
    || !publishProof.bundleCss.includes("cdn.jsdelivr.net")) {
    throw new Error("publish bundle CSS missing font-face CDN: " + publishProof.bundleCss);
  }
  if (!publishProof.bundleLicense.includes("MIT License")
    || !publishProof.bundleAttribution.includes("SirFizX")) {
    throw new Error("publish bundle metadata missing license attribution");
  }
  assertEqual(publishProof.faceStatus, "loaded", "published font face status");
  if (errors.length > 0) {
    throw new Error("browser errors: " + errors.join(" | "));
  }
  await context.close();
} catch (error) {
  if (page) {
    await page.screenshot({ path: "/tmp/sigmatype-browser-failure.png" }).catch(() => {});
  }
  throw error;
} finally {
  await browser.close();
}
console.log("e2e browser ok: WASM ready, family Sigma Scholar, glyphs 2, validation 0 issues, worker export/import/error proof ok, publish explorer/bundle/font-face proof ok");
