// 多場站控制台端到端驗收（MS-12）。需先 cargo build，另提供 playwright-core 與 Chromium。
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright-core');
const { spawn } = require('node:child_process');
const { mkdtempSync, writeFileSync, rmSync, mkdirSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const net = require('node:net');
const assert = require('node:assert/strict');

(async () => {
  const reservation = net.createServer();
  await new Promise((done) => reservation.listen(0, '127.0.0.1', done));
  const port = reservation.address().port;
  await new Promise((done) => reservation.close(done));
  const directory = mkdtempSync(join(tmpdir(), 'chargesim-ui-'));
  const config = join(directory, 'simulator.toml');
  writeFileSync(config, `sites = []\n[simulation]\nseed=42\ncsms_url="ws://127.0.0.1:1/ocpp"\nramp_up_per_second=1000\n[api]\nlisten="127.0.0.1:${port}"\n`);
  const server = spawn(resolve('target/debug/chargesim'), ['run', '--config', config], { stdio: ['ignore', 'pipe', 'pipe'] });
  let output = '';
  const record = (chunk) => { output += chunk; };
  server.stdout.on('data', record); server.stderr.on('data', record);
  let browser;
  const errors = [];
  try {
    await new Promise((done, reject) => {
      const timer = setTimeout(() => reject(new Error(`Server startup timed out: ${output}`)), 10000);
      server.once('exit', (code) => { clearTimeout(timer); reject(new Error(`Server exited ${code}: ${output}`)); });
      server.stdout.on('data', () => { if (output.includes('網頁介面')) { clearTimeout(timer); done(); } });
    });
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH, headless: true, args: ['--no-sandbox'] });
    const page = await browser.newPage({ viewport: { width: 1280, height: 1000 } });
    const screenshot = async (name) => {
      if (process.env.DASHBOARD_SCREENSHOT_DIR) {
        mkdirSync(process.env.DASHBOARD_SCREENSHOT_DIR, { recursive: true });
        await page.screenshot({ path: join(process.env.DASHBOARD_SCREENSHOT_DIR, name), fullPage: true, animations: 'disabled' });
      }
    };
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('dialog', (dialog) => dialog.accept());
    await page.goto(`http://127.0.0.1:${port}`);
    for (const id of ['SIM-A', 'SIM-B']) {
      await page.locator('#addSite').click();
      await page.locator('#siteForm input[name="id"]').fill(id);
      await page.locator('#siteForm input[name="name"]').fill(`測試站 ${id}`);
      await page.locator('#saveSite').click();
      await page.locator('#siteDialog').waitFor({ state: 'hidden' });
    }
    await page.locator('#siteSelect').selectOption('SIM-A');
    await page.locator('#add').click();
    await page.locator('#createForm select[name="kind"]').selectOption('DC');
    await page.locator('#submit').click();
    await page.locator('#create').waitFor({ state: 'hidden' });
    await page.locator('#detail h2').filter({ hasText: 'SIM-A-CP001' }).waitFor();
    assert.equal(await page.locator('.connector-card').count(), 2);
    assert.equal(await page.locator('.gauge-value strong').first().textContent(), '—');
    await screenshot('dashboard-desktop.png');
    await page.getByRole('button', { name: '設備設定', exact: true }).click();
    assert.equal(await page.locator('#createForm input[name=vendor]').isDisabled(), true);
    await page.getByRole('tab', { name: '車輛模擬', exact: true }).click();
    await page.getByText('車輛模擬尚未提供', { exact: true }).waitFor();
    await page.getByRole('tab', { name: 'OCPP', exact: true }).click();
    assert.equal(await page.locator('input[name=csms_url]').isDisabled(), true);
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: '停止 Runtime', exact: true }).click();
    const edit = page.getByRole('button', { name: '設備設定', exact: true });
    await edit.click();
    await screenshot('settings-drawer.png');
    await page.locator('#createForm input[name="vendor"]').fill('EditedVendor');
    await page.waitForResponse((r) => r.url().endsWith('/sites') && r.request().method() === 'GET');
    assert.equal(await page.locator('#createForm input[name="vendor"]').inputValue(), 'EditedVendor');
    await page.locator('#createForm input[name="max_power_kw"]').fill('11');
    await page.locator('#submit').click();
    await page.locator('#create').waitFor({ state: 'hidden' });
    await page.getByRole('button', { name: '設備資訊', exact: true }).click();
    await page.getByText('EditedVendor', { exact: true }).waitFor();
    await page.getByRole('button', { name: '啟動 Runtime', exact: true }).click();
    await page.getByRole('button', { name: '停止 Runtime', exact: true }).waitFor();
    await page.getByRole('button', { name: '複製', exact: true }).click();
    await page.locator('#submit').click();
    await page.locator('#create').waitFor({ state: 'hidden' });
    await page.locator('#detail h2').filter({ hasText: 'SIM-A-CP002' }).waitFor();
    await page.locator('#siteSelect').selectOption('SIM-B');
    await page.locator('#detail').getByText('選取一支充電樁', { exact: true }).waitFor();
    assert.equal(await page.locator('#list .device').count(), 0);
    await page.locator('[data-page="sites"]').click();
    await page.locator('#sites button').filter({ hasText: '編輯場站' }).first().click();
    const description = page.locator('#siteForm input[name="description"]');
    await description.fill('輸入中的內容');
    await page.waitForResponse((response) => response.url().endsWith('/sites') && response.request().method() === 'GET');
    assert.equal(await description.inputValue(), '輸入中的內容');
    await page.locator('#saveSite').click();
    await page.locator('#siteDialog').waitFor({ state: 'hidden' });
    await page.locator('#sites').getByText('輸入中的內容', { exact: true }).waitFor();
    await page.locator('#sites button').filter({ hasText: '刪除場站' }).first().click();
    await page.waitForFunction(() => !document.querySelector('#siteSelect option[value="SIM-A"]'));
    const remaining = await page.evaluate(() => fetch('/chargers').then((r) => r.json()));
    assert.equal(remaining.length, 0);
    // 表單開啟後目標站被其他使用者移除，必須回錯誤，不能偷偷建到另一站。
    await page.evaluate(() => fetch('/sites', { method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id: 'SIM-C', name: '另一站', heartbeat_interval: 300 }) }));
    await page.waitForFunction(() => document.querySelector('#siteSelect option[value="SIM-C"]'));
    await page.locator('#siteSelect').selectOption('SIM-B');
    await page.locator('#add').click();
    await page.evaluate(() => fetch('/sites/SIM-B', { method: 'DELETE' }));
    await page.waitForFunction(() => !document.querySelector('#siteSelect option[value="SIM-B"]'));
    await page.locator('#submit').click();
    await page.locator('#createError').getByText('找不到場站').waitFor();
    assert.equal(await page.evaluate(() => fetch('/chargers').then((r) => r.json()).then((rows) => rows.length)), 0);
    await page.locator('#cancel').click();
    await page.locator('#siteSelect').selectOption('SIM-C');
    await page.locator('[data-page="batch"]').click();
    await page.locator('#startAll').click();
    await page.locator('[data-page="logs"]').click();
    await page.locator('#logs').getByText('沒有符合的訊息。').waitFor();
    await page.setViewportSize({ width: 360, height: 800 });
    await page.locator('[data-page="sites"]').click();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), true);
    await page.locator('[data-page="chargers"]').click();
    await page.locator('#add').click();
    await page.getByRole('tab', { name: 'OCPP', exact: true }).click();
    await screenshot('settings-mobile.png');
    assert.equal(await page.locator('#create').evaluate((node) => node.scrollWidth <= node.clientWidth), true);
    await page.keyboard.press('Escape');
    assert.deepEqual(errors, []);
    console.log('MS-12 / UI-01–06 passed: dashboard, station tree, live console, hardware/vehicle/OCPP drawer, stopped-only edits, CRUD, polling input retention, 360px layout.');
  } finally {
    if (browser) await browser.close();
    server.kill('SIGINT');
    await new Promise((done) => {
      const timer = setTimeout(() => { server.kill('SIGKILL'); done(); }, 10000);
      server.once('exit', () => { clearTimeout(timer); done(); });
    });
    rmSync(directory, { recursive: true, force: true });
  }
})().catch((error) => { console.error(error); process.exitCode = 1; });
