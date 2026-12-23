import assert from "node:assert/strict";
import test from "node:test";
import { guideScreenshotName, guideSteps } from "../lib/guide-shots.mjs";

test("guide screenshots use the matching desktop-monitor title for each language", () => {
  assert.equal(guideSteps("zh-CN").steps.at(-1).captureWindow.title, "桌面监控");
  assert.equal(guideSteps("en-US").steps.at(-1).captureWindow.title, "Desktop monitor");
});

test("locale-specific process sorting selects Windows Explorer and Microsoft Edge", () => {
  const rowIndices = (language) => guideSteps(language).steps.slice(1, 3).map((step) => Object.values(step.control)[0]);
  assert.deepEqual(rowIndices("zh-CN"), [6, 12]);
  assert.deepEqual(rowIndices("en-US"), [5, 10]);
  for (const language of ["zh-CN", "en-US"]) {
    assert.equal(guideSteps(language).steps[2].expect.selectedRow, "Microsoft Edge");
  }
});

test("guide screenshot names match the bilingual documentation paths", () => {
  assert.equal(guideScreenshotName("processes.png", "zh-CN", "light"), "processes-light.png");
  assert.equal(guideScreenshotName("desktop-monitor.png", "en-US", "dark"), "desktop-monitor-en-dark.png");
  assert.throws(() => guideScreenshotName("../processes.png", "en-US", "light"), /invalid guide screenshot name/);
});

test("guide screenshot generation rejects unsupported locales and themes", () => {
  assert.throws(() => guideSteps("fr-FR"), /unsupported guide screenshot language/);
  assert.throws(() => guideScreenshotName("processes.png", "fr-FR", "light"), /unsupported guide screenshot language/);
  assert.throws(() => guideScreenshotName("processes.png", "en-US", "sepia"), /unsupported guide screenshot theme/);
});
