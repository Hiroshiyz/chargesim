'use strict';
// 模擬器控制台：只顯示 API 回傳的狀態，不在瀏覽器計算或猜測。規格見 docs/features/SIMULATOR_CONSOLE.md。
const STATUS = {
  Available: ['可使用', 'green'], Preparing: ['已插槍', 'yellow'], Charging: ['充電中', 'blue'],
  SuspendedEV: ['車輛暫停', 'yellow'], SuspendedEVSE: ['樁端暫停', 'yellow'], Finishing: ['請拔槍', 'yellow'],
  Reserved: ['已預約', 'yellow'], Unavailable: ['停用', 'gray'], Faulted: ['故障', 'red'],
};
const REGISTRATION = { Unregistered: '未註冊', Pending: '等待核准', Rejected: '被拒絕', Accepted: '已接受' };
const TABS = { control: '即時控制', info: '設備資訊', fault: '故障注入', messages: 'OCPP 訊息' };
const DEFAULTS = {
  AC: { connectors: 1, max_power_kw: 7, connector_type: 'IEC_62196_T1', vendor: 'ChargeSim', model: 'AC-7' },
  DC: { connectors: 2, max_power_kw: 180, connector_type: 'IEC_62196_T1_COMBO', vendor: 'ChargeSim', model: 'DC-180' },
};
const NO_RESPONSE = '模擬器沒有回應，畫面是最後一次取得的狀態。';

const $ = (id) => document.getElementById(id);
const state = { sites: [], site: null, createSite: null, editing: null, editSite: null, chargers: [], logs: [], selected: null, page: 'chargers', tab: 'control', stale: false };
const openLogs = new Set();
const expandedSites = new Set();
let treeSite = null;
let savingSettings = false;
const drawn = new Map();
let latest = 0;

function element(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key.startsWith('aria-') || key.startsWith('data-')) node.setAttribute(key, value);
    else node[key] = value;
  }
  node.append(...children);
  return node;
}

function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('class', 'icon');
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS(svg.namespaceURI, 'use');
  use.setAttribute('href', `#i-${name}`);
  svg.append(use);
  return svg;
}

function selectSite(id, charger = null) {
  state.site = id; state.selected = charger; state.logs = [];
  $('logCharger').value = '';
  refresh();
}

function shortId(id) { return id.match(/CP\d+$/)?.[0] ?? id; }

function button(key, label, onclick, { disabled = false, className = '', pressed } = {}) {
  const node = element('button', { type: 'button', textContent: label, onclick, disabled, className });
  node.dataset.key = key;
  if (pressed !== undefined) node.setAttribute('aria-pressed', pressed);
  return node;
}

// 內容沒變就不重建，避免打斷操作；重建後還原焦點與捲動位置。
function draw(id, data, build) {
  const next = JSON.stringify(data);
  if (drawn.get(id) === next) return;
  drawn.set(id, next);
  const box = $(id), top = box.scrollTop;
  const key = box.contains(document.activeElement) ? document.activeElement.dataset.key : null;
  box.replaceChildren(...build());
  box.scrollTop = top;
  if (key) [...box.querySelectorAll('[data-key]')].find((node) => node.dataset.key === key)?.focus();
}

function showError(message) {
  $('error').textContent = message;
  $('error').hidden = !message;
}

async function request(method, path, body) {
  let response;
  try {
    response = await fetch(path, {
      method,
      headers: body ? { 'Content-Type': 'application/json' } : {},
      body: body && JSON.stringify(body),
    });
  } catch {
    throw new Error('模擬器沒有回應');
  }
  if (!response.ok) throw new Error(await response.text() || response.statusText);
  return response;
}

const pathOf = (id) => `/chargers/${encodeURIComponent(id)}`;

async function run(method, path) {
  try {
    await request(method, path);
    showError('');
  } catch (error) {
    showError(error.message);
  }
  await refresh();
}

async function runAll(command) {
  if (!state.site) { showError('請先選擇一個場站。'); return; }
  try {
    const response = await request('POST', `/sites/${encodeURIComponent(state.site)}/${command}`);
    const results = await response.json();
    showError(results.filter((r) => !r.success).map((r) => `${r.id}：${r.error}`).join('；'));
  } catch (error) { showError(error.message); }
  await refresh();
}

const currentChargers = () => state.chargers.filter((c) => !state.site || c.site_id === state.site);

function logTarget() {
  if (state.page === 'logs') return $('logCharger').value;
  return state.selected;
}

async function refresh() {
  const turn = ++latest, target = logTarget();
  try {
    const params = new URLSearchParams();
    if (target) params.set('charger', target);
    if (state.site) params.set('site_id', state.site);
    const query = `?${params}`;
    const [chargers, sites, logs] = await Promise.all([
      request('GET', '/chargers').then((r) => r.json()),
      request('GET', '/sites').then((r) => r.json()),
      target === null ? [] : request('GET', `/logs${query}`).then((r) => r.json()),
    ]);
    // 較晚發出的查詢才算數，避免舊資料蓋掉新狀態。
    if (turn !== latest) return;
    Object.assign(state, { chargers, sites, logs, stale: false });
    if (state.site === null || (state.site && !sites.some((s) => s.id === state.site))) {
      state.site = sites[0]?.id ?? '';
    }
    if ($('error').textContent === NO_RESPONSE) showError('');
  } catch {
    if (turn !== latest) return;
    state.stale = true;
    showError(NO_RESPONSE);
  }
  render();
}

function connection(c) {
  if (state.stale) return ['狀態未知', 'gray'];
  if (c.runtime === 'stopped') return ['Runtime 已停止', 'gray'];
  if (c.runtime === 'stopping') return ['Runtime 關閉中', 'yellow'];
  if (c.runtime === 'failed') return ['Runtime 異常', 'red'];
  if (c.connected) return ['已連線', 'green'];
  return c.network ? ['連線中', 'yellow'] : ['模擬斷線', 'red'];
}

const badge = ([label, color]) => element('span', { className: `badge ${color}` },
  element('span', { className: 'dot' }), label);
const statusText = (status) => [`${STATUS[status][0]} ${status}`, STATUS[status][1]];
const info = (pairs) => element('dl', { className: 'info' }, ...pairs.map(([name, value]) =>
  element('div', {}, element('dt', { textContent: name }), element('dd', {}, value))));

function listItem(c) {
  const node = button(c.id, '', () => { state.page = 'chargers'; selectSite(c.site_id, c.id); },
    { className: 'device', pressed: c.id === state.selected });
  node.title = `${c.id} · ${connection(c)[0]} · ${REGISTRATION[c.registration]}`;
  node.append(element('span', { className: `dot ${connection(c)[1]}` }),
    element('span', { textContent: shortId(c.id) }), element('small', { textContent: c.kind }));
  return node;
}

function renderTree() {
  if (treeSite !== state.site) {
    expandedSites.clear();
    if (state.site) expandedSites.add(state.site);
    treeSite = state.site;
  }
  const query = $('search').value.trim().toLowerCase();
  draw('list', [state.sites.map((s) => [s.id, s.name]), state.chargers, state.selected, state.stale, [...expandedSites], query], () => {
    if (!state.sites.length) return [element('p', { className: 'notice', textContent: '尚無場站，點選上方 ＋ 開始。' })];
    return state.sites.map((site) => {
      const devices = state.chargers.filter((c) => c.site_id === site.id);
      const siteMatches = `${site.id} ${site.name}`.toLowerCase().includes(query);
      const visible = devices.filter((c) => siteMatches || matches(c));
      const expanded = expandedSites.has(site.id) || Boolean(query && visible.length);
      const toggle = button(`toggle-${site.id}`, expanded ? '⌄' : '›', () => {
        if (expandedSites.has(site.id)) expandedSites.delete(site.id); else expandedSites.add(site.id);
        renderTree();
      }, { className: 'icon-button site-toggle' });
      toggle.setAttribute('aria-label', `${expanded ? '收合' : '展開'} ${site.name}`);
      toggle.setAttribute('aria-expanded', expanded);
      const label = button(`site-${site.id}`, '', () => { state.page = 'chargers'; selectSite(site.id); }, { className: 'site-name' });
      label.title = site.id;
      label.append(icon('building'), element('span', { className: 'name', textContent: site.name }),
        element('span', { className: 'count', textContent: String(devices.length).padStart(2, '0') }));
      const children = expanded ? [element('div', { className: 'tree-devices' }, ...visible.map(listItem))] : [];
      return element('section', { className: 'site-tree' }, element('div', { className: 'site-row' }, toggle, label), ...children);
    });
  });
}

function matches(c) {
  const text = [c.id, c.kind, connection(c)[0], ...c.connectors.flatMap((s) => [s, STATUS[s][0]])].join(' ');
  return text.toLowerCase().includes($('search').value.trim().toLowerCase());
}

// 一支槍的即時面板；目前無功率／SoC／電量快照，不用額定功率填入量測值。
function connectorBox(c, status, number, actions) {
  const path = `${pathOf(c.id)}/connectors/${number}`;
  const gauge = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  gauge.setAttribute('viewBox', '0 0 220 130');
  gauge.setAttribute('aria-hidden', 'true');
  const arc = document.createElementNS(gauge.namespaceURI, 'path');
  arc.setAttribute('d', 'M 20 110 A 90 90 0 0 1 200 110');
  arc.setAttribute('class', 'gauge-track');
  gauge.append(arc);
  return element('article', { className: 'connector-card' },
    element('div', { className: 'connector-title' }, `CONNECTOR ${String(number).padStart(2, '0')}`, icon('bolt')),
    element('div', { className: 'gauge' }, gauge, element('div', { className: 'gauge-value' },
      element('strong', { textContent: '—' }), element('small', { textContent: `kW · 整樁額定 ${c.max_power_kw} kW` }))),
    element('div', { className: `connector-status ${state.stale ? 'gray' : STATUS[status][1]}`, textContent: state.stale ? '狀態未知' : `${status.toUpperCase()} · ${STATUS[status][0]}` }),
    element('div', { className: 'metric-row' }, 'Vehicle SOC', element('strong', { textContent: '—' })),
    element('div', { className: 'soc-track' }),
    element('div', { className: 'metric-row' }, '已充電量', element('strong', { textContent: '— kWh' })),
    element('div', { className: 'metric-caption', textContent: '功率、SoC 與電量尚未提供' }),
    element('div', { className: 'connector-controls' }, ...actions.map(([command, label, enabled]) =>
      button(`${path}/${command}`, label, () => run('POST', `${path}/${command}`), { disabled: !enabled || state.stale || c.runtime !== 'running' }))));
}

function powerPanel(c) {
  return element('section', { className: 'power-panel', 'aria-label': '即時輸出功率' },
    element('div', { className: 'row' }, element('h3', { textContent: '即時輸出功率' }), element('small', { textContent: 'LAST 60 SEC' })),
    element('div', { className: 'chart-empty' }, element('strong', { textContent: '等待功率量測' }),
      element('small', { textContent: '引擎尚未提供 MeterValues，暫無歷史曲線' })),
    element('div', { className: 'chart-axis' }, element('span', { textContent: '−60 s' }), element('span', { textContent: '現在' })),
    element('div', { className: 'chart-legend' }, ...c.connectors.map((_, i) =>
      element('span', { className: i % 2 ? 'blue' : 'green' }, element('span', { className: 'dot' }), `Connector ${i + 1}`))));
}

const tabs = {
  control: (c) => [
    element('div', { className: 'connector-grid' }, ...c.connectors.map((status, i) => connectorBox(c, status, i + 1, [
      ['plug', '插槍', status === 'Available'], ['unplug', '拔槍', status === 'Preparing'],
    ]))),
    powerPanel(c),
  ],
  info: (c) => [info([
    ['所屬場站', c.site_id], ['Runtime', c.runtime], ['連線網址', c.url], ['類型', c.kind], ['額定功率', `${c.max_power_kw} kW`], ['接頭', c.connector_type],
    ['廠牌', c.vendor], ['型號', c.model], ['Heartbeat 間隔', `${c.heartbeat_seconds} 秒`],
  ])],
  fault: (c) => {
    const faulted = c.status === 'Faulted', path = pathOf(c.id);
    return [
      element('div', { className: 'box' },
        element('div', { className: 'row' }, element('h3', { textContent: '整支樁' }), badge(statusText(c.status))),
        element('div', { className: 'actions' },
          button(`${path}/fault`, '緊急停止', () => run('POST', `${path}/fault`), { disabled: faulted || c.runtime !== 'running', className: 'danger' }),
          button(`${path}/clear-fault`, '故障重置', () => run('POST', `${path}/clear-fault`), { disabled: !faulted || c.runtime !== 'running' }))),
      ...c.connectors.map((status, i) => connectorBox(c, status, i + 1, [
        ['fault', '注入故障', status !== 'Faulted'],
        ['clear-fault', '清除故障', status === 'Faulted' && !faulted],
      ])),
      element('p', { className: 'notice', textContent: '緊急停止後要重置整支樁。故障排除後槍口回到可使用，視同車輛已離開。' }),
    ];
  },
  messages: () => logRows(state.logs),
};

function detail(c) {
  if (!c) return [element('div', { className: 'empty-detail' }, icon('server'),
    element('h2', { textContent: '選取一支充電樁' }), element('p', { textContent: '從左側場站選擇設備，或建立新的模擬充電樁。' }))];
  const path = pathOf(c.id);
  const site = state.sites.find((s) => s.id === c.site_id);
  const settings = button('edit', '設備設定', () => openCreate(c, true), { className: 'quiet', disabled: state.stale });
  settings.prepend(icon('settings'), ' ');
  return [
    element('div', { className: 'device-header' },
      element('div', { className: 'device-heading' }, element('h2', { textContent: c.id }),
        element('small', { textContent: `${site?.name ?? c.site_id} · ${c.kind} ${c.max_power_kw} kW · ${c.configured_connectors} Connectors · OCPP 1.6J` })),
      badge(connection(c))),
    element('div', { className: 'device-subline' },
      element('span', { textContent: `註冊：${REGISTRATION[c.registration]}` }),
      element('span', { textContent: `設備：${{ running: '運行中', stopped: '已停止', stopping: '關閉中', failed: '異常' }[c.runtime]}` })),
    element('div', { className: 'detail-toolbar' },
    element('div', { className: 'device-actions actions' }, settings,
      c.runtime === 'running' ? button('stop', '停止 Runtime', () => run('POST', `${path}/stop`), { disabled: state.stale })
        : button('start', '啟動 Runtime', () => run('POST', `${path}/start`), { disabled: state.stale || c.runtime === 'stopping' }),
      c.network ? button('network', '模擬斷線', () => run('POST', `${path}/disconnect`), { disabled: state.stale || c.runtime !== 'running' })
        : button('network', '恢復連線', () => run('POST', `${path}/connect`), { disabled: state.stale || c.runtime !== 'running' }),
      button('copy', '複製', () => openCreate(c), { disabled: state.stale }),
      button('delete', '刪除', () => { if (confirm(`從模擬器移除 ${c.id}？CSMS 上的資料不會被刪除。`)) run('DELETE', path); }, { className: 'danger', disabled: state.stale })),
    element('div', { className: 'detail-tabs' }, ...Object.entries(TABS).map(([tab, label]) =>
      button(`tab-${tab}`, label, () => { state.tab = tab; refresh(); }, { pressed: tab === state.tab })))),
    ...tabs[state.tab](c),
  ];
}

function logRows(logs) {
  if (!logs.length) return [element('p', { className: 'notice', textContent: '沒有符合的訊息。' })];
  return logs.map((log) => {
    const time = new Date(log.time).toLocaleTimeString('zh-TW', { hour12: false });
    const elapsed = log.elapsed_ms === null ? '' : ` · ${log.elapsed_ms} ms`;
    const summary = element('summary', {},
      element('span', { className: log.direction === 'TX' ? 'blue' : 'green', textContent: log.direction }),
      ` ${time} ${log.charger_id} `,
      element('span', { className: ['CALLERROR', 'INVALID'].includes(log.kind) ? 'red' : '', textContent: log.kind }),
      ` ${log.action ?? ''} #${log.message_id}${elapsed}`);
    summary.dataset.key = `log-${log.sequence}`;
    const node = element('details', { open: openLogs.has(log.sequence) }, summary,
      element('pre', { textContent: JSON.stringify(log.payload, null, 2) }));
    node.ontoggle = () => (node.open ? openLogs.add(log.sequence) : openLogs.delete(log.sequence));
    return node;
  });
}

function renderLogs() {
  draw('logCharger', currentChargers().map((c) => c.id), () => {
    const value = $('logCharger').value;
    return [new Option('全部', ''), ...currentChargers().map((c) => new Option(c.id, c.id, false, c.id === value))];
  });
  const text = $('logText').value.trim().toLowerCase();
  const logs = state.logs.filter((log) => `${log.action ?? ''} ${log.message_id}`.toLowerCase().includes(text));
  draw('logs', logs, () => logRows(logs));
}

function renderLiveLogs() {
  $('consoleContext').textContent = state.selected ?? '尚未選取設備';
  $('consoleLive').textContent = state.stale ? '● PAUSED' : '● LIVE';
  $('consoleLive').className = `console-live ${state.stale ? 'yellow' : ''}`;
  $('liveConsole').hidden = state.page === 'logs';
  const logs = state.selected ? state.logs.filter((log) => log.charger_id === state.selected).slice(0, 6) : [];
  draw('liveLogs', logs, () => logs.length ? logs.map((log) => {
    const time = new Date(log.time).toLocaleTimeString('zh-TW', { hour12: false });
    const summary = element('summary', {}, element('span', { className: 'log-time', textContent: time }),
      element('span', { className: log.direction === 'TX' ? 'blue' : 'green', textContent: log.direction }),
      element('span', { textContent: log.action ?? log.kind }),
      element('span', { className: 'log-meta', textContent: `${log.kind} · ${log.elapsed_ms === null ? shortId(log.charger_id) : `${log.elapsed_ms} ms`}` }));
    summary.dataset.key = `live-${log.sequence}`;
    const row = element('details', { open: openLogs.has(log.sequence) }, summary,
      element('pre', { textContent: JSON.stringify(log.payload, null, 2) }));
    row.ontoggle = () => row.open ? openLogs.add(log.sequence) : openLogs.delete(log.sequence);
    return row;
  }) : [element('p', { className: 'notice', textContent: '等待選取設備的 OCPP 訊息…' })]);
}

function render() {
  const { page, stale } = state;
  const chargers = currentChargers();
  if (!chargers.some((c) => c.id === state.selected)) state.selected = chargers[0]?.id ?? null;
  draw('siteSelect', [state.sites.map((s) => [s.id, s.name]), state.site], () => [new Option('全部場站', '', false, !state.site),
    ...state.sites.map((s) => new Option(s.name, s.id, false, s.id === state.site))]);
  $('add').disabled = !state.site || stale;
  $('engineStatus').textContent = stale ? 'Connection lost' : 'Engine running';
  $('engine').dataset.stale = stale;
  $('batchScope').textContent = state.site ? `僅操作 ${state.sites.find((s) => s.id === state.site)?.name ?? state.site} 的設備。` : '請先在左側選擇一個場站。';
  for (const id of ['startAll', 'stopAll', 'offAll', 'onAll']) $(id).disabled = !state.site || stale;
  document.querySelectorAll('[data-view]').forEach((view) => { view.hidden = view.dataset.view !== page; });
  document.querySelectorAll('[data-page]').forEach((item) => {
    item.setAttribute('aria-current', item.dataset.page === page ? 'page' : 'false');
    if (item.dataset.page === page) $('heading').textContent = item.textContent;
  });
  $('viewScope').textContent = state.site ? state.sites.find((s) => s.id === state.site)?.id ?? '' : 'ALL STATIONS';
  const activeConnectors = state.chargers.filter((c) => c.runtime === 'running').flatMap((c) => c.connectors);
  const stats = [
    ['pin', '模擬場站', String(state.sites.length).padStart(2, '0'), '全服務邏輯分組'],
    ['server', '充電樁', String(state.chargers.length).padStart(2, '0'), `${state.chargers.filter((c) => c.connected).length} 已連線 / 上限 50 支`],
    ['bolt', '充電中槍口', stale ? '—' : String(activeConnectors.filter((status) => status === 'Charging').length).padStart(2, '0'), '依設備真實狀態'],
    ['activity', '總輸出功率', '— kW', '尚未提供量測'],
  ];
  draw('stats', stats, () => stats.map(([name, label, value, note]) => element('div', { className: 'stat' }, icon(name),
    element('span', { className: 'stat-label', textContent: label }), element('strong', { className: 'stat-value', textContent: value }),
    element('p', { className: 'stat-note', textContent: note }))));
  renderTree();
  if (page === 'logs') renderLogs();
  if (page === 'sites') renderSites();
  if (page === 'chargers') {
    const current = chargers.find((c) => c.id === state.selected);
    draw('detail', [current, state.tab, state.logs, stale, state.sites.map((s) => [s.id, s.name])], () => detail(current));
  }
  renderLiveLogs();
  syncSettings();
}

function fill(values) {
  for (const [name, value] of Object.entries(values)) $('createForm').elements[name].value = value;
}

// 複製只帶入規格，不帶入連線、插槍或故障狀態。
function openCreate(source, editing = false) {
  if (!editing && !state.site) { showError('請先選擇目標場站。'); return; }
  state.editing = editing ? source.id : null;
  state.createSite = state.site;
  $('createForm').reset();
  fill(source ? { ...specOf(source), kind: source.kind } : DEFAULTS.DC);
  $('createTitle').textContent = editing ? '設備設定' : '新增充電樁';
  $('drawerSubtitle').textContent = editing ? source.id : `建立至 ${state.sites.find((s) => s.id === state.createSite)?.name ?? state.createSite}`;
  $('countField').hidden = editing;
  $('createForm').elements.count.disabled = editing;
  $('createForm').elements.csms_url.disabled = !editing;
  $('createForm').elements.heartbeat_interval.disabled = !editing;
  $('ocppCreateHint').hidden = editing;
  $('createError').hidden = true;
  selectSettingsTab('hardware');
  renderConnectorSpecs();
  $('create').showModal();
  syncSettings();
}

function selectSettingsTab(tab) {
  document.querySelectorAll('[data-settings-tab]').forEach((node) => {
    node.setAttribute('aria-selected', node.dataset.settingsTab === tab);
    node.tabIndex = node.dataset.settingsTab === tab ? 0 : -1;
  });
  document.querySelectorAll('[data-settings-panel]').forEach((node) => { node.hidden = node.dataset.settingsPanel !== tab; });
}

function syncSettings() {
  if (!$('create').open) return;
  const charger = state.editing ? state.chargers.find((c) => c.id === state.editing) : null;
  const locked = Boolean(state.editing && (!charger || charger.runtime !== 'stopped'));
  $('hardwareFields').disabled = locked || state.stale;
  $('ocppFields').disabled = locked || !state.editing || state.stale;
  $('submit').disabled = savingSettings || locked || state.stale;
  $('submit').textContent = savingSettings ? '儲存中…' : state.editing ? '儲存設定' : '建立設備';
  $('editWarning').hidden = !locked;
  $('editWarning').textContent = charger ? '設備運行中。請先停止設備，再修改硬體規格與 OCPP 設定。' : '這支設備已被移除，無法儲存設定。';
  $('drawerStop').hidden = !charger || charger.runtime !== 'running';
  $('drawerStop').disabled = state.stale;
}

function renderConnectorSpecs() {
  const count = Math.min(10, Math.max(0, Number($('createForm').elements.connectors.value) || 0));
  draw('connectorSpecs', count, () => Array.from({ length: count }, (_, i) => element('div', { className: 'connector-spec' },
    element('h3', { textContent: `CONNECTOR ${String(i + 1).padStart(2, '0')}` }), info([
      ['最大電壓 (V)', '尚未提供'], ['最大電流 (A)', '尚未提供'],
    ]))));
}

function specOf(c) {
  const { max_power_kw, connector_type, vendor, model } = c;
  return { connectors: c.configured_connectors, max_power_kw, connector_type, vendor, model,
    csms_url: c.csms_url, heartbeat_interval: c.heartbeat_interval };
}

$('createForm').onsubmit = async (event) => {
  event.preventDefault();
  const spec = Object.fromEntries(new FormData(event.target));
  for (const name of ['count', 'connectors', 'max_power_kw', 'heartbeat_interval']) {
    if (name in spec) spec[name] = Number(spec[name]);
  }
  savingSettings = true;
  syncSettings();
  try {
    if (state.editing) {
      await request('PATCH', pathOf(state.editing), spec);
      state.selected = state.editing;
    } else {
      const ids = await (await request('POST', `/sites/${encodeURIComponent(state.createSite)}/chargers`, spec)).json();
      state.selected = ids[0];
    }
    state.page = 'chargers';
    $('search').value = '';
    $('create').close();
    await refresh();
  } catch (error) {
    $('createError').textContent = error.message;
    $('createError').hidden = false;
  } finally {
    savingSettings = false;
    syncSettings();
  }
};
$('createForm').elements.kind.onchange = (event) => { fill(DEFAULTS[event.target.value]); renderConnectorSpecs(); };
$('createForm').elements.connectors.oninput = renderConnectorSpecs;
$('createForm').addEventListener('invalid', (event) => {
  const panel = event.target.closest('[data-settings-panel]');
  if (panel) selectSettingsTab(panel.dataset.settingsPanel);
}, true);
document.querySelectorAll('[data-settings-tab]').forEach((tab, index, tabs) => {
  tab.onclick = () => selectSettingsTab(tab.dataset.settingsTab);
  tab.onkeydown = (event) => {
    const step = { ArrowRight: 1, ArrowLeft: -1, Home: -index, End: tabs.length - 1 - index }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    const next = tabs[(index + step + tabs.length) % tabs.length];
    selectSettingsTab(next.dataset.settingsTab);
    next.focus();
  };
});
$('drawerStop').onclick = () => run('POST', `${pathOf(state.editing)}/stop`);
$('closeDrawer').onclick = () => $('create').close();
$('add').onclick = () => openCreate();
$('cancel').onclick = () => $('create').close();
$('search').oninput = render;
$('logText').oninput = render;
$('logCharger').onchange = refresh;
$('offAll').onclick = () => { if (confirm(`讓 ${state.site || '所選場站'} 的充電樁斷線？`)) runAll('disconnect'); };
$('startAll').onclick = () => runAll('start');
$('stopAll').onclick = () => { if (confirm(`停止 ${state.site || '所選場站'} 的全部 Runtime？`)) runAll('stop'); };
$('onAll').onclick = () => runAll('connect');
document.querySelectorAll('[data-page]').forEach((item) => {
  item.onclick = () => { state.page = item.dataset.page; state.logs = []; render(); refresh(); };
});

function renderSites() {
  draw('sites', [state.sites, state.site], () => state.sites.length ? state.sites.map((site) =>
    element('article', { className: 'box' },
      element('h2', { textContent: `${site.name} · ${site.id}` }),
      element('p', { textContent: site.description }),
      element('p', { textContent: `${site.charger_count} 支樁 · ${site.connected_count} 已連線 · ${site.accepted_count} 已註冊 · ${site.running_count} 運行 · ${site.stopped_count} 停止 · ${site.failed_count} 異常 · ${site.stopping_count} 關閉中` }),
      element('small', { textContent: `總功率：${site.total_power_kw === null ? '尚未提供' : `${site.total_power_kw} kW`} · 建立 ${site.created_at} · 更新 ${site.updated_at}` }),
      element('div', { className: 'actions' },
        button(`site-${site.id}`, '查看充電樁', () => { state.site = site.id; state.page = 'chargers'; refresh(); }),
        button(`edit-${site.id}`, '編輯場站', () => openSite(site)),
        button(`delete-${site.id}`, '刪除場站', () => {
          if (confirm(`移除 ${site.name} 與 ${site.charger_count} 支樁？會關閉相關連線，CSMS 資料保留。`)) {
            run('DELETE', `/sites/${encodeURIComponent(site.id)}`);
          }
        }, { className: 'danger' })))) : [element('p', { textContent: '尚無場站，請先新增場站。' })]);
}

function openSite(site) {
  state.editSite = site?.id ?? null;
  const form = $('siteForm');
  form.reset();
  for (const name of ['id', 'name', 'description', 'heartbeat_interval']) {
    if (site) form.elements[name].value = site[name];
  }
  form.elements.id.readOnly = Boolean(site);
  form.elements.heartbeat_interval.disabled = Boolean(site);
  $('siteTitle').textContent = site ? '編輯場站' : '新增場站';
  $('siteError').hidden = true;
  $('siteDialog').showModal();
}

$('siteSelect').onchange = (event) => selectSite(event.target.value);
$('addSite').onclick = () => openSite();
$('cancelSite').onclick = () => $('siteDialog').close();
$('siteForm').onsubmit = async (event) => {
  event.preventDefault();
  const values = Object.fromEntries(new FormData(event.target));
  const id = state.editSite;
  const body = id ? { name: values.name, description: values.description }
    : { ...values, heartbeat_interval: Number(values.heartbeat_interval), chargers: [] };
  $('saveSite').disabled = true;
  try {
    await request(id ? 'PATCH' : 'POST', id ? `/sites/${encodeURIComponent(id)}` : '/sites', body);
    if (!id) { state.site = values.id; state.page = 'chargers'; }
    $('siteDialog').close(); await refresh();
  } catch (error) { $('siteError').textContent = error.message; $('siteError').hidden = false; }
  finally { $('saveSite').disabled = false; }
};

(async function poll() {
  await refresh();
  setTimeout(poll, 500);
})();
