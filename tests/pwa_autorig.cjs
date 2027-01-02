// Automated PWA & Auto-Rig browser verification (browser emulation — NOT physical device checks).
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');

(async () => {
  const origin = 'http://127.0.0.1:3000';
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
    const page = await context.newPage();
    page.setDefaultTimeout(30000);

    // 1. Verify Web App Manifest and real PNG icons.
    const manifestRes = await page.request.get(`${origin}/manifest.webmanifest`);
    assert.equal(manifestRes.status(), 200, 'manifest status');
    assert.match(manifestRes.headers()['content-type'] || '', /application\/manifest\+json/i);
    const manifest = await manifestRes.json();
    assert.equal(manifest.id, '/Home.rs');
    assert.equal(manifest.name, 'YearCraft');
    assert.equal(manifest.start_url, '/Home.rs');
    assert.equal(manifest.display, 'standalone');
    for (const iconPath of [
      '/icons/icon-192.png',
      '/icons/icon-512.png',
      '/icons/icon-maskable-512.png',
      '/icons/apple-touch-icon.png',
    ]) {
      const r = await page.request.get(`${origin}${iconPath}`);
      assert.equal(r.status(), 200, `icon ${iconPath}`);
      assert.match(r.headers()['content-type'] || '', /image\/png/i);
      const buf = await r.body();
      assert(buf.length > 1000, `icon ${iconPath} non-empty`);
    }
    assert(manifest.icons.some((i) => i.sizes === '192x192' && i.type === 'image/png'));
    assert(manifest.icons.some((i) => i.sizes === '512x512' && i.purpose === 'maskable'));

    // 2. Verify branded offline fallback shell.
    const offlineRes = await page.request.get(`${origin}/offline.html`);
    assert.equal(offlineRes.status(), 200);
    const offlineHtml = await offlineRes.text();
    assert.match(offlineHtml, /You're offline/);
    assert.match(offlineHtml, /Try again/);

    // 3. Verify Service Worker headers and private-API exclusion rules.
    const swRes = await page.request.get(`${origin}/sw.js`);
    assert.equal(swRes.status(), 200);
    const swCacheControl = swRes.headers()['cache-control'] || '';
    assert.match(swCacheControl, /no-cache/i);
    assert.match(swCacheControl, /no-store/i);
    const swBody = await swRes.text();
    assert.match(swBody, /yearcraft-shell-v3/);
    assert.match(swBody, /url\.pathname\.startsWith\("\/api\/"\)/);
    assert.match(swBody, /SKIP_WAITING/);
    assert.match(swBody, /\/Health\.rs/);

    // 4. Register isolated test account and verify mobile head metadata.
    const reg = await page.request.post(`${origin}/api/auth/register`, {
      headers: { Origin: origin },
      data: {
        email: `pwa-${Date.now()}@example.com`,
        password: 'Yearcraft-test-82!',
        display_name: 'PWA Verifier',
      },
    });
    assert(reg.ok(), `register failed: ${reg.status()}`);

    await page.goto(`${origin}/Home.rs`, { waitUntil: 'networkidle' });
    const meta = await page.evaluate(() => ({
      viewport: document.querySelector('meta[name="viewport"]')?.getAttribute('content') || '',
      appleIcon: document.querySelector('link[rel="apple-touch-icon"]')?.getAttribute('href') || '',
      manifestHref: document.querySelector('link[rel="manifest"]')?.getAttribute('href') || '',
      hasOverflowX: document.documentElement.scrollWidth > window.innerWidth + 1,
    }));
    assert.match(meta.viewport, /viewport-fit=cover/);
    assert.equal(meta.appleIcon, '/icons/apple-touch-icon.png');
    assert.equal(meta.manifestHref, '/manifest.webmanifest');
    assert.equal(meta.hasOverflowX, false, 'no horizontal overflow at Android 390x844');

    // Verify iOS viewport (393x852) horizontal fit (emulation only).
    await page.setViewportSize({ width: 393, height: 852 });
    const iosOverflow = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth + 1
    );
    assert.equal(iosOverflow, false, 'no horizontal overflow at iOS 393x852');

    // 5. Verify Service Worker cache contains ZERO /api/ entries.
    const cachedApis = await page.evaluate(async () => {
      if (!('caches' in window)) return [];
      const hits = [];
      for (const name of await caches.keys()) {
        const cache = await caches.open(name);
        for (const req of await cache.keys()) {
          if (new URL(req.url).pathname.startsWith('/api/')) hits.push(req.url);
        }
      }
      return hits;
    });
    assert.deepEqual(cachedApis, [], 'SW must never cache /api/ responses');

    // 6. Verify Auto-Rig PNG analysis & live Canvas rendering in Animation Studio + global popup.
    await page.goto(`${origin}/Settings.rs`, { waitUntil: 'domcontentloaded' });
    await page.getByRole('link', { name: 'Companion', exact: true }).click();
    const bipedBase64 = await page.evaluate(() => {
      const c = document.createElement('canvas');
      c.width = 96;
      c.height = 96;
      const ctx = c.getContext('2d');
      ctx.fillStyle = '#2d5a43';
      // Head
      ctx.fillRect(36, 8, 24, 24);
      // Narrow neck
      ctx.fillRect(43, 32, 10, 6);
      // Outstretched arms + torso
      ctx.fillRect(14, 38, 68, 14);
      ctx.fillRect(32, 52, 32, 12);
      // Split legs
      ctx.fillRect(32, 64, 11, 24);
      ctx.fillRect(53, 64, 11, 24);
      return c.toDataURL('image/png').split(',')[1];
    });
    const fileInput = page.locator('#yc-companion-upload, input[type="file"][accept*="image"]').first();
    await fileInput.setInputFiles({
      name: 'biped-hero.png',
      mimeType: 'image/png',
      buffer: Buffer.from(bipedBase64, 'base64'),
    });

    await page.getByText(/Biped character/i).waitFor({ timeout: 15000 });
    const studioCanvas = page.locator('canvas.yc-autorig-canvas');
    await studioCanvas.waitFor({ timeout: 15000 });
    await page.waitForTimeout(350);
    const frameA = await studioCanvas.evaluate((c) => c.toDataURL('image/png'));
    await page.waitForTimeout(350);
    const frameB = await studioCanvas.evaluate((c) => c.toDataURL('image/png'));
    assert(frameA.length > 500, 'studio canvas rendered pixels');
    assert.notEqual(frameA, frameB, 'studio canvas limbs visibly animate between frames');

    // Verify global companion popup renders Auto-Rig canvas.
    await page.getByRole('button', { name: 'Test on screen', exact: true }).click();
    const popupCanvas = page.locator('aside.yc-companion canvas');
    await popupCanvas.waitFor({ timeout: 15000 });
    await page.waitForTimeout(250);
    const popupFrame = await popupCanvas.evaluate((c) => c.toDataURL('image/png'));
    assert(popupFrame.length > 500, 'global companion popup canvas rendered pixels');

    // Clean up test account.
    const del = await page.request.delete(`${origin}/api/account`, { headers: { Origin: origin } });
    assert.equal(del.status(), 200);
    console.log('PWA & Auto-Rig browser verification PASSED (emulation only).');
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
