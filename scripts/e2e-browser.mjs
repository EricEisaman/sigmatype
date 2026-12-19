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
  const clickTab = async (label) => {
    await page.evaluate((tabLabel) => {
      const tab = Array.from(document.querySelectorAll(".editor-tab"))
        .find((button) => button.textContent === tabLabel);
      if (!tab) {
        throw new Error(tabLabel + " tab missing");
      }
      tab.click();
    }, label);
  };
  const clickVectorButton = async (label) => {
    await page.evaluate((buttonLabel) => {
      const panel = document.querySelector(".vector-controls");
      if (!panel) {
        throw new Error("Vector panel missing");
      }
      const button = Array.from(panel.querySelectorAll("button"))
        .find((candidate) => candidate.textContent === buttonLabel);
      if (!button) {
        throw new Error("Vector button missing: " + buttonLabel);
      }
      button.click();
    }, label);
  };
  const setVectorField = async (className, value) => {
    await page.evaluate((field) => {
      const input = document.querySelector("." + field.className);
      if (!input) {
        throw new Error("Vector field missing: " + field.className);
      }
      input.value = field.value;
    }, { className, value });
  };
  const assertHintIncludes = async (needle, label) => {
    const hint = await text(page, "#tool-hint");
    if (!hint.includes(needle)) {
      throw new Error(label + " hint missing " + needle + ": " + hint);
    }
  };
  const dragCanvas = async (x1, y1, x2, y2) => {
    await page.locator("#editor-canvas").scrollIntoViewIfNeeded();
    const box = await page.locator("#editor-canvas").boundingBox();
    if (!box) {
      throw new Error("editor canvas missing bounding box");
    }
    await page.mouse.move(box.x + box.width * x1, box.y + box.height * y1);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * x2, box.y + box.height * y2, { steps: 12 });
    await page.mouse.up();
  };
  const assertVectorSelection = async (label) => {
    const info = await text(page, ".vector-selection-info");
    if (info.startsWith("0 selected")) {
      throw new Error(label + " marquee selected no points: " + info);
    }
    return info;
  };

  await dragCanvas(0.04, 0.04, 0.96, 0.96);
  await assertVectorSelection("sample Sigma");
  await clickTab("Vector");
  const vectorBox = await page.locator(".vector-controls").boundingBox();
  if (!vectorBox || vectorBox.height <= 0) {
    throw new Error("Vector panel not visible");
  }
  await clickVectorButton("Toggle comb G");
  const diagnostics = await text(page, ".vector-diagnostics");
  if (!diagnostics.includes("extrema")
    || !diagnostics.includes("inflections")
    || !diagnostics.includes("tangent breaks")
    || !diagnostics.includes("max handle ratio")) {
    throw new Error("Vector diagnostics incomplete: " + diagnostics);
  }
  await setVectorField("vector-dx", "5");
  await setVectorField("vector-dy", "0");
  await clickVectorButton("Move");
  await assertHintIncludes("Selection moved by numeric offset", "vector numeric move");
  await page.keyboard.press("ArrowRight");
  await assertHintIncludes("Nudge", "vector keyboard nudge");
  await page.keyboard.press("Shift+ArrowRight");
  await assertHintIncludes("Power Nudge", "vector power nudge");
  await page.keyboard.press("Alt+ArrowRight");
  await assertHintIncludes("Lever nudge complete", "vector lever nudge");
  await page.keyboard.press("g");
  await assertHintIncludes("Curvature comb off", "vector comb off");
  await page.keyboard.press("g");
  await assertHintIncludes("Curvature comb on", "vector comb on");

  await page.keyboard.press("o");
  await dragCanvas(0.35, 0.30, 0.68, 0.72);
  await assertHintIncludes("Ellipse contour added", "vector boolean setup ellipse");
  await page.keyboard.press("v");
  await clickTab("Vector");
  await setVectorField("vector-bool-a", "0");
  await setVectorField("vector-bool-b", "1");
  await clickVectorButton("Union");
  await assertHintIncludes("Boolean Union complete", "vector boolean union");

  await dragCanvas(0.04, 0.04, 0.96, 0.96);
  await assertVectorSelection("boolean result");
  await clickTab("Vector");
  await clickVectorButton("Left");
  await assertHintIncludes("Selection aligned Left", "vector align");
  await clickVectorButton("Horizontal");
  await assertHintIncludes("Points distributed horizontally", "vector distribute");
  await clickVectorButton("Flip H");
  await clickVectorButton("Flip H");
  await assertHintIncludes("Selection flipped horizontally", "vector flip horizontal");
  await clickVectorButton("Flip V");
  await clickVectorButton("Flip V");
  await assertHintIncludes("Selection flipped vertically", "vector flip vertical");
  await setVectorField("vector-sx", "1");
  await setVectorField("vector-sy", "1");
  await clickVectorButton("Scale");
  await assertHintIncludes("Selection scaled", "vector scale");
  await setVectorField("vector-rotate", "0");
  await clickVectorButton("Rotate");
  await assertHintIncludes("Selection rotated", "vector rotate");
  await setVectorField("vector-skew-x", "0");
  await setVectorField("vector-skew-y", "0");
  await clickVectorButton("Skew");
  await assertHintIncludes("Selection skewed", "vector skew");
  await clickVectorButton("Tangent");
  await assertHintIncludes("Point kind set to Tangent", "vector point kind");
  await setVectorField("vector-tension", "1.1");
  await clickVectorButton("Apply tension");
  await assertHintIncludes("Handle tension scaled", "vector tension");
  await clickVectorButton("Add extrema");
  await assertHintIncludes("xtrema", "vector add extrema");
  await clickVectorButton("Add inflections");
  await assertHintIncludes("nflection", "vector add inflections");
  await clickVectorButton("Reverse");
  await assertHintIncludes("Contour direction reversed", "vector reverse");
  const clearedInfo = await text(page, ".vector-selection-info");
  if (!clearedInfo.startsWith("0 selected")) {
    throw new Error("vector reverse did not clear selection: " + clearedInfo);
  }
  await clickVectorButton("Set start");
  await assertHintIncludes("Start point set", "vector set start");

  await page.setInputFiles(
    "#font-file",
    process.cwd() + "/crates/sigma-codec/tests/fixtures/cff-test.otf",
  );
  await page.waitForFunction(() => {
    const status = document.getElementById("import-status");
    return status !== null && status.textContent.includes("Sigma CFF Test");
  }, null, { timeout: 30000 });
  assertEqual(await text(page, "#font-family"), "Sigma CFF Test", "imported font family");
  await page.fill("#glyph-search", "U+03A3");
  await page.waitForFunction(() => {
    return Array.from(document.querySelectorAll(".glyph-button"))
      .some((button) => button.textContent.includes("Sigma")
        && button.textContent.includes("U+03A3"));
  }, null, { timeout: 30000 });
  await page.evaluate(() => {
    const button = Array.from(document.querySelectorAll(".glyph-button"))
      .find((candidate) => candidate.textContent.includes("Sigma")
        && candidate.textContent.includes("U+03A3"));
    if (!button) {
      throw new Error("imported Sigma glyph button missing");
    }
    button.click();
  });
  const importedSelected = await text(page, "#selected-glyph-info");
  if (!importedSelected.includes("Sigma") || !importedSelected.includes("U+03A3")) {
    throw new Error("imported selected glyph missing Sigma: " + importedSelected);
  }
  await page.keyboard.press("v");
  await dragCanvas(0.04, 0.04, 0.96, 0.96);
  await assertVectorSelection("imported Sigma");
  await clickTab("Vector");
  const importedDiagnostics = await text(page, ".vector-diagnostics");
  if (!importedDiagnostics.includes("extrema")
    || !importedDiagnostics.includes("tangent breaks")) {
    throw new Error("imported Vector diagnostics incomplete: " + importedDiagnostics);
  }
  await setVectorField("vector-dx", "2");
  await setVectorField("vector-dy", "2");
  await clickVectorButton("Move");
  await assertHintIncludes("Selection moved by numeric offset", "imported vector move");
  await clickVectorButton("Add extrema");
  await assertHintIncludes("xtrema", "imported vector add extrema");
  await clickVectorButton("Add inflections");
  await assertHintIncludes("nflection", "imported vector add inflections");
  await page.click("#reset-font");
  assertEqual(await text(page, "#font-family"), "Sigma Scholar", "reset font family");
  assertEqual(await text(page, "#glyph-count"), "2", "reset glyph count");
  const resetSelected = await text(page, "#selected-glyph-info");
  if (!resetSelected.includes("Sigma") || !resetSelected.includes("U+03A3")) {
    throw new Error("reset selected glyph missing Sigma: " + resetSelected);
  }
  const assertSelectorIncludes = async (selector, needle, label) => {
    const value = await text(page, selector);
    if (!value.includes(needle)) {
      throw new Error(label + " missing " + needle + ": " + value);
    }
    return value;
  };
  await clickTab("Delta");
  const deltaBox = await page.locator(".delta-controls").boundingBox();
  if (!deltaBox || deltaBox.height <= 0) {
    throw new Error("Delta panel not visible");
  }
  await assertSelectorIncludes(".delta-status", "Regular", "delta initial master");
  await assertSelectorIncludes(".delta-status", "Delta layers 0/0", "delta initial layers");
  await assertSelectorIncludes(".delta-stack-list", "No Delta layers", "delta initial list");
  await page.selectOption(".delta-kind", "condense");
  await assertHintIncludes("Delta kind Condense defaults loaded", "delta condense defaults");
  await page.click(".delta-add-layer");
  await assertHintIncludes("Delta layer added", "delta add layer");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta added layers");
  await assertSelectorIncludes(".delta-status", "preview on", "delta preview on");
  await assertSelectorIncludes(".delta-status", "vertical stem", "delta vertical stem");
  await assertSelectorIncludes(".delta-status", "horizontal stem", "delta horizontal stem");
  await assertSelectorIncludes(".delta-stack-list", "Condense", "delta stack condense");

  await page.uncheck(".delta-preview");
  await assertHintIncludes("Delta preview off", "delta preview off hint");
  await assertSelectorIncludes(".delta-status", "preview off", "delta preview off status");
  await page.check(".delta-preview");
  await assertHintIncludes("Delta preview on", "delta preview on hint");
  await assertSelectorIncludes(".delta-status", "preview on", "delta preview on status");
  await clickTab("Tools");
  await page.click('.tool-button[data-tool="edit"]');
  await assertHintIncludes("Delta preview off; stack preserved. Edit:", "delta edit tool preview recovery");
  await assertSelectorIncludes(".delta-status", "preview off", "delta edit tool preview off status");
  await clickTab("Delta");
  await page.check(".delta-preview");
  await assertSelectorIncludes(".delta-status", "preview on", "delta preview restored for ellipse");
  await clickTab("Tools");
  await page.click('.tool-button[data-tool="ellipse"]');
  await assertHintIncludes("Delta preview off; stack preserved. Ellipse:", "delta ellipse tool preview recovery");
  await dragCanvas(0.08, 0.18, 0.24, 0.42);
  await assertHintIncludes("Ellipse contour added", "delta ellipse after preview recovery");
  await clickTab("Delta");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta stack preserved after ellipse");
  await assertSelectorIncludes(".delta-status", "preview off", "delta ellipse preview off status");
  await page.check(".delta-preview");
  await assertSelectorIncludes(".delta-status", "preview on", "delta preview restored after ellipse");
  await page.selectOption(".delta-kind", "optical_oblique");
  await assertHintIncludes("defaults loaded", "delta optical defaults");
  await page.click(".delta-update");
  await assertHintIncludes("Delta layer updated", "delta update layer");
  await assertSelectorIncludes(".delta-stack-list", "Optical oblique", "delta stack optical");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta optical layers");
  await page.click(".delta-layer-toggle");
  await assertHintIncludes("disabled", "delta toggle off hint");
  await assertSelectorIncludes(".delta-status", "Delta layers 0/1", "delta toggle off status");
  await page.click(".delta-layer-toggle");
  await assertHintIncludes("enabled", "delta toggle on hint");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta toggle on status");

  await page.fill(".delta-copy-glyph", "0");
  await page.click(".delta-copy-to");
  await assertHintIncludes("Delta stack copied to glyph 0", "delta copy to hint");
  await assertSelectorIncludes("#selected-glyph-info", ".notdef", "delta copy to selected");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta copy to layers");
  await assertSelectorIncludes(".delta-stack-list", "Optical oblique", "delta copy to list");
  await page.click(".delta-revert");
  await assertHintIncludes("Delta reverted", "delta target revert hint");
  await assertSelectorIncludes(".delta-status", "Delta layers 0/0", "delta target revert layers");
  await page.fill(".delta-copy-glyph", "1");
  await page.click(".delta-copy-from");
  await assertHintIncludes("Delta stack copied from glyph 1", "delta copy from hint");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta copy from layers");
  await page.click(".delta-apply");
  await assertHintIncludes("Delta applied", "delta apply hint");
  await assertSelectorIncludes(".delta-status", "Delta layers 0/0", "delta apply layers");
  await assertSelectorIncludes(".delta-stack-list", "No Delta layers", "delta apply list");

  await page.fill("#glyph-search", "U+03A3");
  await page.waitForFunction(() => {
    return Array.from(document.querySelectorAll(".glyph-button"))
      .some((button) => button.textContent.includes("Sigma")
        && button.textContent.includes("U+03A3"));
  }, null, { timeout: 30000 });
  await page.evaluate(() => {
    const button = Array.from(document.querySelectorAll(".glyph-button"))
      .find((candidate) => candidate.textContent.includes("Sigma")
        && candidate.textContent.includes("U+03A3"));
    if (!button) {
      throw new Error("Delta Sigma glyph button missing");
    }
    button.click();
  });
  await assertSelectorIncludes("#selected-glyph-info", "Sigma", "delta reselect Sigma");
  await assertSelectorIncludes(".delta-status", "Regular", "delta Sigma Regular status");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta Sigma Regular layers");
  await assertSelectorIncludes(".delta-stack-list", "Optical oblique", "delta Sigma optical list");

  await page.fill(".delta-new-master", "Expanded");
  await page.click(".delta-add-master");
  await assertHintIncludes("Master Expanded added and active", "delta add master hint");
  await assertSelectorIncludes(".delta-status", "Expanded", "delta expanded status");
  await assertSelectorIncludes(".delta-status", "Delta layers 0/0", "delta expanded empty stack");
  await assertSelectorIncludes(".delta-stack-list", "No Delta layers", "delta expanded empty list");
  await page.selectOption(".delta-kind", "expand");
  await assertHintIncludes("defaults loaded", "delta expand defaults");
  await page.click(".delta-add-layer");
  await assertHintIncludes("Delta layer added", "delta expand add");
  await assertSelectorIncludes(".delta-status", "Expanded", "delta expand master status");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta expand layers");
  await assertSelectorIncludes(".delta-stack-list", "Expand", "delta expand list");

  await page.selectOption(".delta-master", "0");
  await assertHintIncludes("Active master Regular", "delta switch Regular hint");
  await assertSelectorIncludes(".delta-status", "Regular", "delta Regular status again");
  await assertSelectorIncludes(".delta-status", "Delta layers 1/1", "delta Regular layers again");
  await assertSelectorIncludes(".delta-stack-list", "Optical oblique", "delta Regular optical again");
  await page.click(".delta-revert");
  await assertHintIncludes("Delta reverted", "delta final revert hint");
  await assertSelectorIncludes(".delta-status", "Delta layers 0/0", "delta final revert layers");
  await assertSelectorIncludes(".delta-stack-list", "No Delta layers", "delta final revert list");
  assertEqual(await text(page, "#validation-count"), "0 issues", "delta validation count");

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
