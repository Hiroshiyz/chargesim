'use strict';
/* 3D 場站畫面，造型依 docs/UI_SPEC.md。只負責顯示；狀態由 index.html 透過 show() 傳入。 */

// eslint-disable-next-line no-unused-vars
function createScene(fig, onPick) {
  if (!window.THREE) throw new Error('three.js 載入失敗');
  const renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.outputEncoding = THREE.sRGBEncoding;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  fig.replaceChildren(renderer.domElement);

  const scene = new THREE.Scene();
  scene.environment = new THREE.PMREMGenerator(renderer).fromScene(new THREE.RoomEnvironment(), 0.04).texture;
  scene.background = new THREE.Color(0xffffff);
  scene.fog = new THREE.Fog(0xffffff, 40, 90);
  const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 120);
  camera.position.set(10, 2.8, 12);
  const controls = new THREE.OrbitControls(camera, renderer.domElement);
  Object.assign(controls, { enableDamping: true, maxPolarAngle: Math.PI * 0.48, minDistance: 2.5, maxDistance: 40 });
  controls.target.set(0, 1.4, 1);
  scene.add(new THREE.HemisphereLight(0xffffff, 0x101010, 0.2));
  const sun = new THREE.DirectionalLight(0xffffff, 0.95);
  sun.position.set(-10, 16, 8);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.bias = -0.0004;
  sun.shadow.normalBias = 0.02;
  Object.assign(sun.shadow.camera, { left: -16, right: 16, top: 16, bottom: -16 });
  scene.add(sun);

  /* 素模材質：非發光物件一律轉成灰階 */
  const clay = (color) => {
    const light = (0.3 * (color >> 16 & 255) + 0.59 * (color >> 8 & 255) + 0.11 * (color & 255)) / 255;
    const grey = Math.round(95 + light * 95);
    return new THREE.MeshStandardMaterial({ color: grey << 16 | grey << 8 | grey, roughness: 0.72, metalness: 0, envMapIntensity: 0.35 });
  };
  const glow = (color, emissive, emissiveIntensity) => new THREE.MeshStandardMaterial({ color, emissive, emissiveIntensity, roughness: 0.6 });
  const place = (geometry, material, [x, y, z], parent = scene) => {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.position.set(x, y, z);
    mesh.castShadow = mesh.receiveShadow = true;
    parent.add(mesh);
    return mesh;
  };
  const box = (w, h, d, material, x, y, z, parent) =>
    place(new THREE.RoundedBoxGeometry(w, h, d, 3, Math.min(0.06, Math.min(w, h, d) * 0.3)), material, [x, y, z], parent);
  const cylinder = (top, bottom, h, material, x, y, z, parent) =>
    place(new THREE.CylinderGeometry(top, bottom, h, 36), material, [x, y, z], parent);
  const tube = (points, radius, parent) =>
    place(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(points.map((p) => new THREE.Vector3(...p))), 48, radius, 8), black, [0, 0, 0], parent);
  const white = clay(0xeef2f7), dark = clay(0x1c222c), black = clay(0x0e1117), yellow = clay(0xf5c518), steel = clay(0xdfe5ee);

  buildSite({ scene, clay, glow, place, box, cylinder, steel });
  buildCar({ scene, glow, box });

  /* 充電樁 */
  const pickable = [];
  const units = {};
  function unit(kind, x, width, height, screenSize, screenPosition) {
    box(1.8, 0.18, 1.2, clay(0x8b919b), x, 0.09, 0.8);
    [-0.8, 0.8].forEach((dx) => cylinder(0.07, 0.07, 0.9, yellow, x + dx, 0.5, 1.55));
    const group = new THREE.Group();
    group.position.set(x, 0.18, 0.8);
    scene.add(group);
    const haloMaterial = new THREE.MeshBasicMaterial({ transparent: true, toneMapped: false, depthWrite: false });
    const halo = new THREE.Mesh(new THREE.RingGeometry(1.05, 1.35, 64), haloMaterial);
    halo.rotation.x = -Math.PI / 2;
    halo.position.set(x, 0.03, 0.8);
    scene.add(halo);
    // 螢幕以 3 倍解析度繪製，近看文字才清楚。
    const canvas = document.createElement('canvas');
    canvas.width = width * 3;
    canvas.height = height * 3;
    const context = canvas.getContext('2d');
    context.scale(3, 3);
    const texture = new THREE.CanvasTexture(canvas);
    texture.encoding = THREE.sRGBEncoding;
    texture.anisotropy = renderer.capabilities.getMaxAnisotropy();
    const screen = new THREE.Mesh(new THREE.PlaneGeometry(...screenSize), new THREE.MeshBasicMaterial({ map: texture }));
    screen.position.set(...screenPosition);
    group.add(screen);
    units[kind] = { group, halo: haloMaterial, leds: [], context, texture, width, height, drawn: '', visual: { state: 'offline', title: '', power: '', lines: [] } };
    return units[kind];
  }
  const led = (target, t) => {
    const material = new THREE.MeshBasicMaterial({ toneMapped: false });
    target.leds.push({ material, t });
    return material;
  };
  const clickable = (mesh, kind, part) => {
    mesh.userData = { kind, part };
    pickable.push(mesh);
  };

  const ac = unit('AC', -3, 256, 170, [0.26, 0.17], [0, 1.18, 0.132]);
  ac.group.scale.setScalar(1.35);
  box(0.38, 1.45, 0.26, white, 0, 0.72, 0, ac.group);
  box(0.4, 0.12, 0.28, dark, 0, 1.5, 0, ac.group);
  place(new THREE.TorusGeometry(0.1, 0.022, 12, 40), led(ac, 0.5), [0, 1.42, 0.135], ac.group);
  [-0.19, 0.19].forEach((x) => { for (let k = 0; k < 6; k++) box(0.025, 0.1, 0.03, led(ac, k / 5), x, 0.3 + k * 0.13, 0.12, ac.group); });
  box(0.16, 0.12, 0.01, clay(0x555555), 0, 0.93, 0.135, ac.group);
  clickable(box(0.12, 0.18, 0.12, dark, 0, 0.62, 0.18, ac.group), 'AC', 1);
  clickable(box(0.06, 0.2, 0.08, black, 0, 0.7, 0.26, ac.group), 'AC', 1);
  tube([[0.15, 0.5, 0.1], [0.3, 0.2, 0.3], [0.2, 0.05, 0.55], [-0.1, 0.1, 0.4], [0, 0.6, 0.26]], 0.028, ac.group);

  const dc = unit('DC', 3, 512, 340, [0.7, 0.465], [0, 1.55, 0.335]);
  box(1, 2.05, 0.62, white, 0, 1.02, 0, dc.group);
  box(1.04, 0.18, 0.66, dark, 0, 2.1, 0, dc.group);
  box(0.8, 0.95, 0.02, dark, 0, 1.4, 0.32, dc.group);
  box(0.2, 0.14, 0.01, clay(0x555555), -0.2, 1.07, 0.335, dc.group);
  box(0.14, 0.14, 0.01, clay(0xffffff), 0.2, 1.07, 0.335, dc.group);
  [-0.51, 0.51].forEach((x) => { for (let k = 0; k < 10; k++) box(0.045, 0.15, 0.06, led(dc, k / 9), x, 0.3 + k * 0.17, 0.3, dc.group); });
  box(0.86, 0.05, 0.03, led(dc, 1), 0, 2.03, 0.335, dc.group);
  const stop = cylinder(0.07, 0.07, 0.06, glow(0xdc2626, 0x7a0000, 0.6), 0, 1.95, 0.35, dc.group);
  const stopBase = cylinder(0.1, 0.1, 0.02, yellow, 0, 1.95, 0.335, dc.group);
  [stop, stopBase].forEach((mesh) => { mesh.rotation.x = Math.PI / 2; clickable(mesh, 'DC', 'stop'); });
  [[-1, 1], [1, 2]].forEach(([side, connector]) => {
    clickable(box(0.06, 0.3, 0.18, dark, side * 0.53, 1.05, 0.05, dc.group), 'DC', connector);
    clickable(box(0.1, 0.24, 0.12, black, side * 0.6, 1.08, 0.08, dc.group), 'DC', connector);
    tube([[side * 0.5, 0.35, -0.1], [side * 0.75, 0.12, 0.2], [side * 0.7, 0.05, 0.6], [side * 0.6, 0.4, 0.5], [side * 0.6, 0.96, 0.12]], 0.028, dc.group);
  });
  const plug = tube([[2.4, 1, 0.95], [2.3, 0.5, 1.4], [2.1, 0.25, 2.3], [2.05, 0.6, 3], [2.03, 0.9, 3.2]], 0.03);
  plug.visible = false;

  /* 標籤：部件標籤只在靠近時顯示 */
  const labels = [
    ['AC 螢幕', ac.group, [0.2, 1.2, 0.14]], ['AC 狀態燈', ac.group, [-0.19, 1.5, 0.14]], ['AC RFID', ac.group, [-0.19, 0.95, 0.14]], ['AC 充電槍', ac.group, [0, 0.75, 0.3]],
    ['DC 螢幕', dc.group, [0.62, 1.62, 0.34]], ['DC 緊急停止', dc.group, [0, 2.2, 0.33]], ['DC RFID / QR', dc.group, [-0.42, 1.08, 0.34]],
    ['DC 1 號槍', dc.group, [-0.6, 1.2, 0.1]], ['DC 2 號槍', dc.group, [0.6, 1.2, 0.1]],
    ['變壓器', scene, [9, 1.8, -3.5]], ['雨棚照明', scene, [0, 4.5, 1.2]],
  ].map(([text, parent, anchor]) => {
    const node = document.createElement('div');
    node.className = 'lbl';
    node.textContent = text;
    fig.append(node);
    return { node, parent, anchor: new THREE.Vector3(...anchor) };
  });

  const COLORS = { idle: 0x16c172, plugged: 0x1e6bff, charging: 0x1e6bff, done: 0x16c172, reserved: 0xf5b400, fault: 0xef2b2b, offline: 0x3a3f47 };
  const TITLES = { idle: '可使用', plugged: '已插槍', charging: '充電中', done: '請拔槍', reserved: '已預約', fault: '暫停服務', offline: '離線' };
  function drawScreen(target) {
    const { context: c, width, height, visual } = target;
    const time = new Date().toTimeString().slice(0, 5);
    const content = JSON.stringify([visual, time]);
    if (content === target.drawn) return;
    target.drawn = content;
    const color = `#${COLORS[visual.state].toString(16).padStart(6, '0')}`;
    const unit = width / 512;
    const write = (text, x, y, size, fill, weight = 400) => {
      c.fillStyle = fill;
      c.font = `${weight} ${size}px sans-serif`;
      c.fillText(text, x, y, width - x - 8);
    };
    c.fillStyle = '#0a1626';
    c.fillRect(0, 0, width, height);
    c.fillStyle = color;
    c.fillRect(0, 0, width, 60 * unit);
    write(visual.power, 18 * unit, 42 * unit, 32 * unit, '#ffffff', 700);
    write(time, width - 110 * unit, 42 * unit, 32 * unit, '#ffffff', 700);
    write(visual.title || TITLES[visual.state], 24 * unit, 136 * unit, 56 * unit, visual.state === 'offline' ? '#a7afbb' : '#e6edf7', 700);
    visual.lines.slice(0, 3).forEach((line, i) => write(line, 24 * unit, (200 + i * 50) * unit, 36 * unit, '#cfe0f7'));
    target.texture.needsUpdate = true;
  }

  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  function animate(target, now) {
    const { state } = target.visual;
    const blink = Math.floor(now / 350) % 2;
    const still = reduced.matches;
    target.leds.forEach(({ material, t }) => {
      let level = 1;
      if (!still && state === 'charging') level = 0.25 + 0.75 * Math.max(0, 1 - (((now / 900 - t) % 1 + 1) % 1) * 3);
      if (!still && state === 'fault') level = blink ? 1 : 0.12;
      if (!still && state === 'done') level = 0.65 + 0.35 * Math.sin(now / 900);
      material.color.setHex(COLORS[state]).convertSRGBToLinear().multiplyScalar(level);
    });
    let opacity = state === 'offline' ? 0 : 0.55;
    if (!still && state === 'charging') opacity = 0.35 + 0.3 * Math.sin(now / 300);
    if (!still && state === 'fault') opacity = blink ? 0.6 : 0.1;
    target.halo.color.setHex(COLORS[state]).convertSRGBToLinear();
    target.halo.opacity = opacity;
  }

  const VIEWS = { all: [[10, 2.8, 12], [0, 1.4, 1]], AC: [[-2.9, 1.85, 3.4], [-3, 1.3, 0.8]], DC: [[4.4, 1.85, 3.4], [3, 1.4, 0.8]] };
  let tween = null;
  function moveCamera(now) {
    if (!tween) return;
    tween.start ??= now;
    const k = reduced.matches ? 1 : Math.min(1, (now - tween.start) / 900);
    const eased = k < 0.5 ? 2 * k * k : 1 - (-2 * k + 2) ** 2 / 2;
    camera.position.lerpVectors(tween.from, tween.to, eased);
    controls.target.lerpVectors(tween.fromTarget, tween.toTarget, eased);
    if (k === 1) tween = null;
  }
  controls.addEventListener('start', () => { tween = null; });

  const point = new THREE.Vector3();
  function placeLabels() {
    labels.forEach(({ node, parent, anchor }) => {
      parent.localToWorld(point.copy(anchor));
      const near = parent === scene || point.distanceTo(camera.position) < 9;
      point.project(camera);
      const visible = near && point.z < 1 && Math.abs(point.x) < 1.05 && Math.abs(point.y) < 1.05;
      node.style.display = visible ? '' : 'none';
      if (visible) node.style.transform = `translate(${(point.x * 0.5 + 0.5) * fig.clientWidth}px,${(-point.y * 0.5 + 0.5) * fig.clientHeight}px) translate(-50%,calc(-100% - 10px))`;
    });
  }

  /* 點擊部件；拖曳旋轉不算點擊 */
  const raycaster = new THREE.Raycaster();
  const hit = (event) => {
    const area = renderer.domElement.getBoundingClientRect();
    raycaster.setFromCamera({ x: (event.clientX - area.left) / area.width * 2 - 1, y: 1 - (event.clientY - area.top) / area.height * 2 }, camera);
    return raycaster.intersectObjects(pickable)[0]?.object.userData;
  };
  let down = null;
  renderer.domElement.addEventListener('pointerdown', (event) => { down = [event.clientX, event.clientY]; });
  renderer.domElement.addEventListener('click', (event) => {
    if (!down || Math.hypot(event.clientX - down[0], event.clientY - down[1]) > 5) return;
    const target = hit(event);
    if (target) onPick(target.kind, target.part);
  });
  renderer.domElement.addEventListener('pointermove', (event) => {
    renderer.domElement.style.cursor = event.buttons === 0 && hit(event) ? 'pointer' : '';
  });

  new ResizeObserver(() => {
    renderer.setSize(fig.clientWidth, fig.clientHeight, false);
    camera.aspect = fig.clientWidth / fig.clientHeight;
    camera.updateProjectionMatrix();
  }).observe(fig);
  requestAnimationFrame(function loop(now) {
    requestAnimationFrame(loop);
    moveCamera(now);
    controls.update();
    Object.values(units).forEach((target) => { animate(target, now); drawScreen(target); });
    renderer.render(scene, camera);
    placeLabels();
  });

  return {
    /** 更新 AC 或 DC 樁的燈號與螢幕。 */
    show(kind, visual) {
      units[kind].visual = visual;
      if (kind === 'DC') plug.visible = visual.state === 'charging';
    },
    /** 切換到 all、AC 或 DC 視角。 */
    view(name) {
      const [to, toTarget] = VIEWS[name].map((v) => new THREE.Vector3(...v));
      tween = { from: camera.position.clone(), fromTarget: controls.target.clone(), to, toTarget };
    },
  };
}

/* 地面、雨棚、便利商店、變壓器、樹與人形 */
function buildSite({ scene, clay, glow, place, box, cylinder, steel }) {
  const flat = (w, d, material, x, y, z) => {
    const mesh = place(new THREE.PlaneGeometry(w, d), material, [x, y, z]);
    mesh.rotation.x = -Math.PI / 2;
    mesh.castShadow = false;
  };
  const matte = (color) => new THREE.MeshStandardMaterial({ color, roughness: 1, envMapIntensity: 0 });
  flat(160, 160, matte(0xf4f4f4), 0, 0, 0);
  flat(30, 20, matte(0xebebeb), 0, 0.004, 2);
  [[160, 0xe4e4e4, 0.006], [16, 0xc4c4c4, 0.008]].forEach(([divisions, color, y]) => {
    const grid = new THREE.GridHelper(160, divisions, color, color);
    grid.position.y = y;
    scene.add(grid);
  });
  [[[-80, 0.01, 0], [80, 0.01, 0], 0x8a2c2c], [[0, 0.01, -80], [0, 0.01, 80], 0x3546b8], [[0, 0, 0], [0, 60, 0], 0x8f9a3a]].forEach(([from, to, color]) => {
    const geometry = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(...from), new THREE.Vector3(...to)]);
    scene.add(new THREE.Line(geometry, new THREE.LineBasicMaterial({ color })));
  });
  const line = matte(0x8c8c8c);
  for (let i = -3; i <= 3; i++) box(0.08, 0.01, 5, line, i * 3 - 1.5, 0.02, 4.5);
  box(18, 0.01, 0.08, line, -1.5, 0.02, 7);
  [-3, 0, 3].forEach((x) => flat(1.6, 1.6, new THREE.MeshBasicMaterial({ color: 0x2f55ff }), x, 0.015, 5.8));
  const bay = new THREE.LineSegments(new THREE.EdgesGeometry(new THREE.BoxGeometry(2.8, 0.01, 4.8)), new THREE.LineDashedMaterial({ color: 0x777777, dashSize: 0.25, gapSize: 0.15 }));
  bay.position.set(-9, 0.02, 4.5);
  bay.computeLineDistances();
  scene.add(bay);

  const panel = glow(0xffffff, 0xffffff, 0.25);
  [[-7, -1], [7, -1], [-7, 6], [7, 6]].forEach(([x, z]) => cylinder(0.18, 0.18, 4.6, steel, x, 2.3, z));
  box(16, 0.35, 8.4, clay(0xf1f4f8), 0, 4.7, 2.5);
  box(16.2, 0.5, 0.12, clay(0xb0b0b0), 0, 4.75, 6.75);
  [-4.5, 0, 4.5].forEach((x) => [1.2, 4.2].forEach((z) => box(2.6, 0.04, 0.5, panel, x, 4.5, z)));
  box(8, 3.4, 5, clay(0x2a3242), -12, 1.7, -6);
  box(8.3, 0.3, 5.3, clay(0xf1f4f8), -12, 3.5, -6);
  box(5, 1.8, 0.05, clay(0x5a5a5a), -12, 1.4, -3.47);
  box(1.2, 2.2, 0.06, clay(0x4a4a4a), -9, 1.1, -3.47);
  box(2.2, 1.6, 1.4, clay(0x7d8794), 9, 0.8, -3.5);
  box(2.3, 0.1, 1.5, clay(0x5d6672), 9, 1.65, -3.5);
  box(0.6, 0.6, 0.02, clay(0x606060), 9, 1, -2.79);
  box(0.9, 5, 0.4, clay(0x1a2436), 12, 2.5, 7);
  box(0.92, 1.4, 0.42, clay(0xeeeeee), 12, 4.2, 7);
  [[-14, 8], [14, -6], [-3, 10]].forEach(([x, z]) => {
    cylinder(0.08, 0.1, 6, steel, x, 3, z);
    box(1, 0.12, 0.3, panel, x + 0.4, 6, z);
  });
  const leaf = clay(0x1f4d3a), trunk = clay(0x4a3626), skin = clay(0xe0e0e0);
  [[-18, 2], [-17, -1], [17, 3], [16, 9], [-8, -12], [4, -11], [18, -2]].forEach(([x, z], i) => {
    cylinder(0.15, 0.2, 1.4, trunk, x, 0.7, z);
    place(new THREE.ConeGeometry(1.2 + i % 2 * 0.4, 3, 28), leaf, [x, 2.8, z]);
  });
  [[-1.2, 2.2], [6, -0.6], [-10, 1.5], [-6.5, 7.5], [1, 8.5]].forEach(([x, z]) => {
    place(new THREE.CapsuleGeometry(0.2, 0.75, 4, 8), skin, [x, 0.85, z]);
    place(new THREE.SphereGeometry(0.13, 10, 8), skin, [x, 1.58, z]);
  });
}

/* 通用電動休旅車，不含品牌標誌 */
function buildCar({ scene, glow, box }) {
  const car = new THREE.Group();
  car.position.set(3, 0, 5.2);
  scene.add(car);
  const paint = new THREE.MeshPhysicalMaterial({ color: 0xd4d4d4, roughness: 0.32, clearcoat: 1, clearcoatRoughness: 0.12, envMapIntensity: 0.8 });
  const glass = new THREE.MeshPhysicalMaterial({ color: 0x1a1a1a, roughness: 0.06, metalness: 0.2, clearcoat: 1, envMapIntensity: 1.2 });
  const trim = new THREE.MeshStandardMaterial({ color: 0x2b2b2b, roughness: 0.5 });
  const tyre = new THREE.MeshStandardMaterial({ color: 0x1c1c1c, roughness: 0.9 });
  const rim = new THREE.MeshStandardMaterial({ color: 0xbdbdbd, roughness: 0.35, metalness: 0.6 });
  const extrude = (shape, depth, bevel, material) => {
    const geometry = new THREE.ExtrudeGeometry(shape, { depth, bevelThickness: bevel, bevelSize: bevel, bevelSegments: 5, curveSegments: 24 });
    geometry.translate(0, 0, -depth / 2);
    const mesh = new THREE.Mesh(geometry, material);
    mesh.rotation.y = -Math.PI / 2;
    mesh.castShadow = mesh.receiveShadow = true;
    car.add(mesh);
  };
  const body = new THREE.Shape();
  body.moveTo(2.2, 0.26);
  body.quadraticCurveTo(2.36, 0.27, 2.37, 0.42);
  body.lineTo(2.37, 0.6);
  body.bezierCurveTo(2.38, 0.84, 2.2, 0.9, 1.95, 0.92);
  body.lineTo(1.1, 1);
  body.lineTo(-1.55, 1.04);
  body.bezierCurveTo(-2.15, 1.04, -2.33, 0.98, -2.36, 0.82);
  body.lineTo(-2.38, 0.4);
  body.quadraticCurveTo(-2.37, 0.27, -2.2, 0.26);
  body.lineTo(2.2, 0.26);
  extrude(body, 1.72, 0.11, paint);
  const roof = new THREE.Shape();
  roof.moveTo(1.16, 0.98);
  roof.bezierCurveTo(0.75, 1.28, 0.4, 1.56, 0, 1.6);
  roof.lineTo(-0.45, 1.6);
  roof.bezierCurveTo(-1.2, 1.58, -1.7, 1.3, -2.08, 1.03);
  roof.lineTo(1.16, 0.98);
  extrude(roof, 1.42, 0.07, glass);
  box(1.55, 0.05, 0.06, trim, 0, 0.72, 2.47, car);
  box(1.85, 0.06, 0.06, glow(0xffffff, 0xff2a2a, 0.5), 0, 0.9, -2.47, car);
  box(1.6, 0.04, 0.04, glow(0xffffff, 0xffffff, 0.6), 0, 0.83, 2.46, car);
  box(0.03, 0.12, 0.16, trim, -0.95, 0.9, -2, car);
  [-1, 1].forEach((side) => {
    box(0.14, 0.09, 0.22, paint, side, 1.06, 1, car);
    box(0.03, 0.1, 2.2, trim, side * 0.975, 0.3, 0, car);
    [-1.42, 1.45].forEach((z) => {
      const wheel = new THREE.Group();
      wheel.position.set(side * 0.93, 0.37, z);
      car.add(wheel);
      const ring = new THREE.Mesh(new THREE.TorusGeometry(0.27, 0.1, 16, 40), tyre);
      const disc = new THREE.Mesh(new THREE.CylinderGeometry(0.26, 0.26, 0.2, 40), rim);
      const arch = new THREE.Mesh(new THREE.TorusGeometry(0.43, 0.04, 8, 32, Math.PI), trim);
      ring.rotation.y = arch.rotation.y = disc.rotation.z = Math.PI / 2;
      arch.position.set(side * 0.03, 0.01, 0);
      wheel.add(ring, disc, arch);
      for (let k = 0; k < 5; k++) {
        const spoke = new THREE.Mesh(new THREE.BoxGeometry(0.03, 0.22, 0.05).translate(0, 0.08, 0), trim);
        spoke.position.x = side * 0.125;
        spoke.rotation.x = k * Math.PI * 2 / 5;
        wheel.add(spoke);
      }
    });
  });
}
