// Draw background.png and background@2x.png from background.html, with Playwright's Chromium: `node packaging/macos/dmg/make-background.js`, to run again when the page changes.
const path = require("path");
const { chromium } = require("playwright");

(async () => {
  const browser = await chromium.launch();
  for (const [scale, name] of [[1, "background.png"], [2, "background@2x.png"]]) {
    const page = await browser.newPage({ viewport: { width: 660, height: 480 }, deviceScaleFactor: scale });
    await page.goto("file://" + path.join(__dirname, "background.html"));
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: path.join(__dirname, name) });
  }
  await browser.close();
})();
