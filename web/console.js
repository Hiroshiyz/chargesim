'use strict';
// 模擬器控制台：只顯示 API 回傳的狀態，不在瀏覽器計算或猜測。規格見 docs/UI_SPEC.md。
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
const state = { chargers: [], logs: [], selected: null, page: 'chargers', tab: 'control', stale: false };
const openLogs = new Set();
const drawn = new Map();
let latest = 0;

function element(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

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
  const failed = [];
  await Promise.all(state.chargers.map(({ id }) =>
    request('POST', `${pathOf(id)}/${command}`).catch((error) => failed.push(`${id}：${error.message}`))));
  showError(failed.join('；'));
  await refresh();
}

function logTarget() {
  if (state.page === 'logs') return $('logCharger').value;
  return state.page === 'chargers' && state.tab === 'messages' ? state.selected : null;
}

async function refresh() {
  const turn = ++latest, target = logTarget();
  try {
    const query = target ? `?charger=${encodeURIComponent(target)}` : '';
    const [chargers, logs] = await Promise.all([
      request('GET', '/chargers').then((r) => r.json()),
      target === null ? [] : request('GET', `/logs${query}`).then((r) => r.json()),
    ]);
    // 較晚發出的查詢才算數，避免舊資料蓋掉新狀態。
    if (turn !== latest) return;
    Object.assign(state, { chargers, logs, stale: false });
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
  if (c.connected) return ['已連線', 'green'];
  return c.network ? ['連線中', 'yellow'] : ['模擬斷線', 'red'];
}

const badge = ([label, color]) => element('span', { className: color, textContent: `● ${label}` });
const statusText = (status) => [`${STATUS[status][0]} ${status}`, STATUS[status][1]];
const info = (pairs) => element('dl', { className: 'info' }, ...pairs.map(([name, value]) =>
  element('div', {}, element('dt', { textContent: name }), element('dd', {}, value))));

function listItem(c) {
  const node = button(c.id, '', () => { state.selected = c.id; refresh(); },
    { className: 'device', pressed: c.id === state.selected });
  node.append(
    element('div', { className: 'row' }, element('b', { textContent: c.id }), badge(connection(c))),
    element('small', { textContent: `${c.kind} ${c.max_power_kw} kW · 註冊：${REGISTRATION[c.registration]}` }),
    element('small', {}, ...c.connectors.map((status, i) =>
      element('span', { className: STATUS[status][1], textContent: `${i + 1} 號槍 ${STATUS[status][0]}　` }))));
  return node;
}

function matches(c) {
  const text = [c.id, c.kind, connection(c)[0], ...c.connectors.flatMap((s) => [s, STATUS[s][0]])].join(' ');
  return text.toLowerCase().includes($('search').value.trim().toLowerCase());
}

// 一支槍的面板；actions 的每一項是 [命令, 按鈕文字, 是否可用]。
function connectorBox(c, status, number, actions) {
  const path = `${pathOf(c.id)}/connectors/${number}`;
  return element('div', { className: 'box' },
    element('div', { className: 'row' },
      element('h3', { textContent: `${number} 號槍 · ${c.connector_type}` }), badge(statusText(status))),
    element('div', { className: 'actions' }, ...actions.map(([command, label, enabled]) =>
      button(`${path}/${command}`, label, () => run('POST', `${path}/${command}`), { disabled: !enabled }))));
}

const tabs = {
  control: (c) => [
    ...c.connectors.map((status, i) => connectorBox(c, status, i + 1, [
      ['plug', '插槍', status === 'Available'],
      ['unplug', '拔槍', status === 'Preparing'],
    ])),
    element('p', { className: 'notice', textContent: '啟動與停止充電在 M2 加入。' }),
  ],
  info: (c) => [info([
    ['連線網址', c.url], ['類型', c.kind], ['額定功率', `${c.max_power_kw} kW`], ['接頭', c.connector_type],
    ['廠牌', c.vendor], ['型號', c.model], ['Heartbeat 間隔', `${c.heartbeat_seconds} 秒`],
  ])],
  fault: (c) => {
    const faulted = c.status === 'Faulted', path = pathOf(c.id);
    return [
      element('div', { className: 'box' },
        element('div', { className: 'row' }, element('h3', { textContent: '整支樁' }), badge(statusText(c.status))),
        element('div', { className: 'actions' },
          button(`${path}/fault`, '緊急停止', () => run('POST', `${path}/fault`), { disabled: faulted, className: 'danger' }),
          button(`${path}/clear-fault`, '故障重置', () => run('POST', `${path}/clear-fault`), { disabled: !faulted }))),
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
  if (!c) return [element('p', { className: 'muted', textContent: '沒有選取充電樁。' })];
  const path = pathOf(c.id);
  return [
    element('div', { className: 'row' }, element('h2', { textContent: c.id }), badge(connection(c))),
    element('small', { textContent: `${c.kind} ${c.max_power_kw} kW · BootNotification：${REGISTRATION[c.registration]}` }),
    element('div', { className: 'actions' },
      c.network ? button('network', '模擬斷線', () => run('POST', `${path}/disconnect`))
                : button('network', '恢復連線', () => run('POST', `${path}/connect`)),
      button('copy', '複製', () => openCreate(c)),
      button('delete', '刪除', () => {
        if (confirm(`從模擬器移除 ${c.id}？CSMS 上的資料不會被刪除。`)) run('DELETE', path);
      }, { className: 'danger' })),
    element('div', { className: 'actions' }, ...Object.entries(TABS).map(([tab, label]) =>
      button(`tab-${tab}`, label, () => { state.tab = tab; state.logs = []; refresh(); }, { pressed: tab === state.tab }))),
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
  draw('logCharger', state.chargers.map((c) => c.id), () => {
    const value = $('logCharger').value;
    return [new Option('全部', ''), ...state.chargers.map((c) => new Option(c.id, c.id, false, c.id === value))];
  });
  const text = $('logText').value.trim().toLowerCase();
  const logs = state.logs.filter((log) => `${log.action ?? ''} ${log.message_id}`.toLowerCase().includes(text));
  draw('logs', logs, () => logRows(logs));
}

function render() {
  const { chargers, page, stale } = state;
  if (!chargers.some((c) => c.id === state.selected)) state.selected = chargers[0]?.id ?? null;
  document.querySelectorAll('[data-view]').forEach((view) => { view.hidden = view.dataset.view !== page; });
  document.querySelectorAll('[data-page]').forEach((item) => {
    item.setAttribute('aria-current', item.dataset.page === page ? 'page' : 'false');
    if (item.dataset.page === page) $('heading').textContent = item.textContent;
  });
  const connectors = chargers.flatMap((c) => c.connectors);
  const stats = [
    ['充電樁', chargers.length],
    ['已連線', stale ? '—' : chargers.filter((c) => c.connected).length],
    ['已插槍', connectors.filter((s) => s === 'Preparing').length],
    ['故障槍口', connectors.filter((s) => s === 'Faulted').length],
  ];
  draw('stats', stats, () => stats.map(([name, value]) =>
    element('div', {}, element('small', { textContent: name }), element('b', { textContent: value }))));
  if (page === 'logs') renderLogs();
  if (page !== 'chargers') return;
  const visible = chargers.filter(matches);
  draw('list', [visible, state.selected, stale], () => visible.length ? visible.map(listItem)
    : [element('p', { className: 'muted', textContent: '沒有符合的充電樁。' })]);
  const current = chargers.find((c) => c.id === state.selected);
  draw('detail', [current, state.tab, state.logs, stale], () => detail(current));
}

function fill(values) {
  for (const [name, value] of Object.entries(values)) $('createForm').elements[name].value = value;
}

// 複製只帶入規格，不帶入連線、插槍或故障狀態。
function openCreate(source) {
  $('createForm').reset();
  fill(source ? { ...specOf(source), kind: source.kind } : DEFAULTS.DC);
  $('createError').hidden = true;
  $('create').showModal();
}

function specOf(c) {
  const { max_power_kw, connector_type, vendor, model } = c;
  return { connectors: c.connectors.length, max_power_kw, connector_type, vendor, model };
}

$('createForm').onsubmit = async (event) => {
  event.preventDefault();
  const spec = Object.fromEntries(new FormData(event.target));
  for (const name of ['count', 'connectors', 'max_power_kw']) spec[name] = Number(spec[name]);
  $('submit').disabled = true;
  try {
    const ids = await (await request('POST', '/chargers', spec)).json();
    Object.assign(state, { selected: ids[0], page: 'chargers' });
    $('search').value = '';
    $('create').close();
    await refresh();
  } catch (error) {
    $('createError').textContent = error.message;
    $('createError').hidden = false;
  } finally {
    $('submit').disabled = false;
  }
};
$('createForm').elements.kind.onchange = (event) => fill(DEFAULTS[event.target.value]);
$('add').onclick = () => openCreate();
$('cancel').onclick = () => $('create').close();
$('search').oninput = render;
$('logText').oninput = render;
$('logCharger').onchange = refresh;
$('offAll').onclick = () => { if (confirm('讓所有充電樁斷線？')) runAll('disconnect'); };
$('onAll').onclick = () => runAll('connect');
document.querySelectorAll('[data-page]').forEach((item) => {
  item.onclick = () => { state.page = item.dataset.page; state.logs = []; render(); refresh(); };
});

(async function poll() {
  await refresh();
  setTimeout(poll, 500);
})();
