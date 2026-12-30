// Capture the app shell for UI review (screenshots feed the cheap-subagent
// critique loop documented in .agents/skills/dokk-ui/SKILL.md).
//
// Prerequisites: server + web running (`make demo`). If signup is disabled on
// the dev DB, reset it first (`make db-reset`) or pass an existing account:
//   SHOT_EMAIL=you@example.com SHOT_PASSWORD=... node scripts/ui-screenshots.mjs
// Env: SHOT_BASE (default http://127.0.0.1:5173), SHOT_OUT (default /tmp/dokk-shots),
//      SHOT_NAME (sign-up display name), SHOT_PREFIX (filename prefix).
import { chromium } from '@playwright/test';
import { mkdirSync } from 'node:fs';

const base = process.env.SHOT_BASE || 'http://127.0.0.1:5173';
const outDir = process.env.SHOT_OUT || '/tmp/dokk-shots';
const prefix = process.env.SHOT_PREFIX || '';
const existingEmail = process.env.SHOT_EMAIL || '';
const existingPassword = process.env.SHOT_PASSWORD || '';
const email = existingEmail || `ui-shot-${Date.now()}@example.com`;
const password = existingPassword || 'ui-shot-demo-pass';

mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
const page = await ctx.newPage();

await page.goto(base, { waitUntil: 'networkidle' });
await page.screenshot({ path: `${outDir}/${prefix}01-signin.png` });

if (existingEmail) {
  await page.locator('input[name="email"]').fill(email);
  await page.locator('input[name="password"]').fill(password);
} else {
  const signUpToggle = page.getByRole('button', { name: 'Sign up' }).first();
  if (await signUpToggle.count()) await signUpToggle.click();
  await page.locator('input[name="email"]').fill(email);
  await page.locator('input[name="name"]').fill(process.env.SHOT_NAME || 'UI Shot');
  await page.locator('input[name="password"]').fill(password);
}
await page.locator('button[type="submit"]').click();
await page.waitForSelector('.dokk-sidebar', { timeout: 15000 });
await page.waitForTimeout(800);
await page.screenshot({ path: `${outDir}/${prefix}02-shell-empty.png` });

for (const title of [
  'Fix sidebar styling',
  'Add approval cards',
  'Runner smoke test'
]) {
  await page.locator('.dokk-sidebar__new-chat').click();
  await page.waitForTimeout(150);
  await page.locator('.dokk-composer textarea').fill(title);
  await page.locator('.dokk-composer textarea').press('Enter');
  await page.waitForTimeout(2500);
}
await page.waitForTimeout(800);
await page.screenshot({ path: `${outDir}/${prefix}03-shell-chats.png` });

await page.locator('.dokk-sidebar__header button').click();
await page.waitForTimeout(500);
await page.screenshot({ path: `${outDir}/${prefix}04-collapsed.png` });

await page.setViewportSize({ width: 390, height: 844 });
await page.waitForTimeout(400);
await page.locator('.dokk-shell__menu-btn button').click();
await page.waitForTimeout(500);
await page.screenshot({ path: `${outDir}/${prefix}05-mobile.png` });

await browser.close();
console.log(`ui-screenshots: wrote ${outDir}/${prefix}{01..05}-*.png`);
