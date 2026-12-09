// 多場站控制台端到端驗收（MS-12）。需先 cargo build，另提供 playwright-core 與 Chromium。
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright-core');
const { spawn } = require('node:child_process');
const { mkdtempSync, writeFileSync, rmSync } = require('node:fs');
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
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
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
    await page.locator('#createForm select[name="kind"]').selectOption('AC');
    await page.locator('#submit').click();
    await page.locator('#create').waitFor({ state: 'hidden' });
    await page.locator('#detail h2').filter({ hasText: 'SIM-A-CP001' }).waitFor();
    await page.getByRole('button', { name: '停止 Runtime', exact: true }).click();
    const edit = page.getByRole('button', { name: '編輯設備', exact: true });
    await edit.click();
    await page.locator('#createForm input[name="vendor"]').fill('EditedVendor');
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
    await page.locator('#detail').getByText('沒有選取充電樁。').waitFor();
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
    assert.deepEqual(errors, []);
    console.log('MS-12 passed: site CRUD, scope, charger create/edit/copy/start/stop, polling input retention, batch/logs, 360px layout.');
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
