import { chromium } from 'playwright';

const BASE = 'http://127.0.0.1:5000';

const VIEWPORTS = [
  { name: 'desktop_1440', width: 1440, height: 900, mobile: false },
  { name: 'tablet_768', width: 768, height: 1024, mobile: true },
  { name: 'phone_393', width: 393, height: 851, mobile: true },
  { name: 'phone_360', width: 360, height: 800, mobile: true },
  { name: 'phone_landscape', width: 800, height: 360, mobile: false },
  { name: 'foldable_280', width: 280, height: 653, mobile: true },
];

async function checkNoOverflowAndImages(page, vp, route, failures) {
  await page.waitForTimeout(220);
  const metrics = await page.evaluate(() => {
    const imgs = Array.from(document.querySelectorAll('img'));
    const brokenImgs = imgs
      .filter((im) => im.complete && im.naturalWidth === 0)
      .map((im) => im.getAttribute('src'));
    const brandTitle = document.querySelector('.public-nav .brand-title');
    let brandLines = 1;
    let brandClipped = false;
    if (brandTitle) {
      const range = document.createRange();
      range.selectNodeContents(brandTitle);
      brandLines = range.getClientRects().length;
      const r = brandTitle.getBoundingClientRect();
      brandClipped = r.right > window.innerWidth || brandTitle.scrollWidth > brandTitle.clientWidth + 1;
    }
    return {
      scrollWidth: document.documentElement.scrollWidth,
      innerWidth: window.innerWidth,
      overflow: document.documentElement.scrollWidth > window.innerWidth,
      brokenImgs,
      imgCount: imgs.length,
      brandLines,
      brandClipped,
    };
  });
  if (metrics.overflow) {
    failures.push(`[${vp.name} ${vp.width}x${vp.height}] Horizontal overflow on ${route}: scrollWidth=${metrics.scrollWidth} > innerWidth=${metrics.innerWidth}`);
  }
  if (metrics.brandLines > 1 || metrics.brandClipped) {
    failures.push(`[${vp.name}] Brand title wrapped or clipped on ${route}: lines=${metrics.brandLines} clipped=${metrics.brandClipped}`);
  }
  if (metrics.brokenImgs.length > 0) {
    failures.push(`[${vp.name}] Broken images on ${route}: ${JSON.stringify(metrics.brokenImgs)}`);
  }
  return metrics;
}

async function main() {
  const failures = [];
  const report = { viewports: {}, flows: {} };
  const browser = await chromium.launch({ headless: true });

  try {
    // 1. Multi-viewport layout, image & bottom-nav audit
    for (const vp of VIEWPORTS) {
      const ctx = await browser.newContext({ viewport: { width: vp.width, height: vp.height } });
      const page = await ctx.newPage();
      const consoleErrors = [];
      const pageErrors = [];
      const http5xx = [];

      page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
      page.on('pageerror', (e) => pageErrors.push(String(e)));
      page.on('response', (r) => { if (r.status() >= 500) http5xx.push(`${r.status()} ${r.url()}`); });

      const routeResults = {};
      for (const route of ['/', '/rooms', '/menu', '/facilities', '/reviews', '/login', '/signup']) {
        await page.goto(BASE + route, { waitUntil: 'networkidle' });
        const m = await checkNoOverflowAndImages(page, vp, route, failures);
        if (['/rooms', '/menu', '/facilities'].includes(route) && m.imgCount === 0) {
          failures.push(`[${vp.name}] Expected loaded catalog images on ${route}, got 0`);
        }
        if (vp.mobile && ['/', '/rooms', '/menu'].includes(route)) {
          const bnavVisible = await page.locator('nav.bottom-nav').isVisible();
          if (!bnavVisible) {
            failures.push(`[${vp.name}] Bottom thumb nav not visible on ${route}`);
          }
        }
        routeResults[route] = { overflow: m.overflow, imgs: m.imgCount };
      }

      if (consoleErrors.length || pageErrors.length || http5xx.length) {
        failures.push(`[${vp.name}] Runtime errors: console=${JSON.stringify(consoleErrors)} page=${JSON.stringify(pageErrors)} http5xx=${JSON.stringify(http5xx)}`);
      }
      report.viewports[vp.name] = { routes: routeResults, consoleErrors: consoleErrors.length, pageErrors: pageErrors.length };
      await ctx.close();
    }

    // 2. End-to-end Smartphone (360x800) interactive workflows
    const mobileCtx = await browser.newContext({ viewport: { width: 360, height: 800 } });
    const page = await mobileCtx.newPage();
    const flowErrors = [];
    page.on('console', (m) => { if (m.type() === 'error') flowErrors.push(m.text()); });
    page.on('pageerror', (e) => flowErrors.push(String(e)));

    // 2a. Chatbot interaction on phone (KB timing + dish catalog + spa catalog without human fallback)
    await page.goto(BASE + '/', { waitUntil: 'networkidle' });
    await page.getByLabel('Toggle Concierge Assistant').click();
    await page.getByPlaceholder('Ask concierge...').fill('What time is check in?');
    await page.getByLabel('Send message').click();
    await page.waitForSelector('text=/2:00 PM/i', { timeout: 6000 });
    await page.getByPlaceholder('Ask concierge...').fill('Tell me about Galouti Kebab');
    await page.getByLabel('Send message').click();
    await page.waitForSelector('text=/Galouti/i', { timeout: 6000 });
    await page.getByPlaceholder('Ask concierge...').fill('Tell me about Abhyanga massage');
    await page.getByLabel('Send message').click();
    await page.waitForSelector('text=/Abhyanga/i', { timeout: 6000 });
    await page.getByLabel('Close concierge chat').click();
    report.flows.chatbot = 'passed';

    // 2b. Staff Invite tab on /signup
    await page.goto(BASE + '/signup', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: /Staff Invite/i }).click();
    await page.getByRole('button', { name: /Use Demo Invite/i }).click();
    await page.getByRole('button', { name: /Verify Token/i }).click();
    await page.waitForURL('**/invite/inv_demo_hsk_123', { timeout: 6000 });
    await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, '/invite/inv_demo_hsk_123', failures);
    report.flows.staffInviteLookup = 'passed';

    // 2c. Guest Login -> Reserve Room -> Cart -> OTP -> QR Settle -> Ticket Pass
    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Guest', exact: true }).click();
    await page.getByRole('button', { name: 'Sign In', exact: true }).click();
    await page.waitForURL('**/dashboard', { timeout: 8000 });
    await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, '/dashboard', failures);

    await page.goto(BASE + '/rooms', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Reserve', exact: true }).first().click();
    await page.waitForURL('**/cart', { timeout: 6000 });
    await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, '/cart', failures);

    await page.getByRole('button', { name: /Proceed to Phone Verification/i }).click();
    await page.waitForURL('**/pay/**/otp', { timeout: 8000 });
    await page.getByPlaceholder('Enter 6-digit code').fill('482913');
    await page.getByRole('button', { name: /Verify & Continue/i }).click();
    await page.waitForURL('**/pay/*', { timeout: 8000 });
    await page.waitForSelector('img[alt="UPI Payment QR"]', { timeout: 6000 });
    await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, '/pay/:txnId', failures);

    await page.getByRole('button', { name: /Simulate Instant UPI Settlement/i }).click();
    await page.waitForSelector('text=Payment Settled', { timeout: 6000 });
    report.flows.bookingOtpQrSettle = 'passed';

    // 2d. Drawer Sign Out -> Front Desk Mobile Queue -> Admin Portals
    await page.getByLabel('Open full menu').click();
    await page.getByRole('dialog', { name: 'Mobile menu' }).waitFor({ state: 'visible' });
    await page.getByRole('button', { name: 'Sign Out' }).click();
    await page.waitForURL(BASE + '/', { timeout: 6000 });

    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Front Desk', exact: true }).click();
    await page.getByRole('button', { name: 'Enter Staff Workspace' }).click();
    await page.waitForURL('**/staff/front-desk', { timeout: 8000 });
    await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, '/staff/front-desk', failures);
    report.flows.frontDeskMobile = 'passed';

    // Switch to Admin and check key CRUD & Accounts views on phone
    await page.getByLabel('Open full menu').click();
    await page.getByRole('button', { name: 'Sign Out' }).click();
    await page.waitForURL(BASE + '/', { timeout: 6000 });

    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Admin', exact: true }).click();
    await page.getByRole('button', { name: 'Enter Staff Workspace' }).click();
    await page.waitForURL('**/admin', { timeout: 8000 });

    for (const adminRoute of ['/admin/rooms', '/admin/menu', '/admin/facilities', '/admin/proposals', '/admin/refunds', '/accounts/ledger', '/accounts/invoices/b_demo_8812', '/manager/calendar', '/super-admin/audit-log']) {
      await page.goto(BASE + adminRoute, { waitUntil: 'networkidle' });
      await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, adminRoute, failures);
    }
    report.flows.adminAndAccountsMobile = 'passed';

    // 2e. Chef Proposes New Recipe (with image URL) -> Spa Portal check -> Admin Accepts & Publishes
    await page.getByLabel('Open full menu').click();
    await page.getByRole('button', { name: 'Sign Out' }).click();
    await page.waitForURL(BASE + '/', { timeout: 6000 });

    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Kitchen/Chef', exact: true }).click();
    await page.getByRole('button', { name: 'Enter Staff Workspace' }).click();
    await page.waitForURL('**/staff/kitchen', { timeout: 8000 });
    await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, '/staff/kitchen', failures);

    await page.getByRole('button', { name: 'Propose New Recipe / Dish' }).click();
    await page.getByPlaceholder('e.g. Saffron Kashmiri Pulao').fill('E2E Royal Saffron Pulao');
    const priceInput = page.locator('#proposal-price');
    await priceInput.fill('');
    await priceInput.pressSequentially('200');
    const priceVal = await priceInput.inputValue();
    if (priceVal !== '200') {
      failures.push(`[phone_360] Price input retained leading zero: expected '200', got '${priceVal}'`);
    }
    await page.getByPlaceholder('Guest-facing description, key highlights...').fill('Aged basmati slow-cooked with saffron and toasted almonds.');
    await page.getByPlaceholder('https://... or attach photo below').fill('/static/images/dish-fallback.svg');
    await page.getByRole('button', { name: 'Submit Proposal to Admin' }).click();
    await page.waitForSelector('text=E2E Royal Saffron Pulao', { timeout: 6000 });

    await page.getByLabel('Open full menu').click();
    await page.getByRole('button', { name: 'Sign Out' }).click();
    await page.waitForURL(BASE + '/', { timeout: 6000 });

    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Spa & Wellness', exact: true }).click();
    await page.getByRole('button', { name: 'Enter Staff Workspace' }).click();
    await page.waitForURL('**/wellness/spa', { timeout: 8000 });
    await checkNoOverflowAndImages(page, { name: 'phone_360', width: 360, height: 800 }, '/wellness/spa', failures);

    await page.getByLabel('Open full menu').click();
    await page.getByRole('button', { name: 'Sign Out' }).click();
    await page.waitForURL(BASE + '/', { timeout: 6000 });

    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Admin', exact: true }).click();
    await page.getByRole('button', { name: 'Enter Staff Workspace' }).click();
    await page.waitForURL('**/admin', { timeout: 8000 });
    await page.goto(BASE + '/admin/proposals', { waitUntil: 'networkidle' });
    await page.waitForSelector('text=E2E Royal Saffron Pulao', { timeout: 6000 });
    await page.getByRole('button', { name: 'Accept & Publish' }).first().click();
    await page.waitForTimeout(400);
    report.flows.chefSpaProposalsAndAdminApproval = 'passed';

    // 2f. Read-only Demo Preview Mode blocks writes cleanly
    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: 'Preview Read-Only Demo (No Writes)' }).click();
    await page.waitForSelector('text=/Demo Preview \\(Read-Only\\)/i', { timeout: 6000 });
    report.flows.readOnlyDemoPreview = 'passed';

    if (flowErrors.length > 0) {
      failures.push(`Mobile E2E console/page errors: ${JSON.stringify(flowErrors)}`);
    }
    await mobileCtx.close();
  } finally {
    await browser.close();
  }

  console.log(JSON.stringify({ ok: failures.length === 0, failures, report }, null, 2));
  process.exit(failures.length === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
