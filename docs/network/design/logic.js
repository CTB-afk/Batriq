const I = {
  file: 'M7 3h7l5 5v13H7zM 14 3v5h5', db: 'M5 6c0-1.700 3-3 7-3s7 1.300 7 3-3 3-7 3-7-1.300-7-3zM5 6v12c0 1.700 3 3 7 3s7-1.300 7-3V6M5 12c0 1.700 3 3 7 3s7-1.300 7-3',
  skill: 'M12 3l8 4.500v9L12 21l-8-4.500v-9z', check: 'M4 4h16v16H4zM8 12.300l3 3 5-6', image: 'M4 5h16v14H4zM4 17l5-5 4 3.500 2.500-2L20 17',
  gold: 'M12 3l9 9-9 9-9-9z', msg: 'M20 11.500a7.500 7.500 0 0 1-11 6.600L4 19.500l1.400-4.400A7.500 7.500 0 1 1 20 11.500z', turn: 'M12 5a7 7 0 1 0 0  14 7 7 0 0 0 0-14z',
  ok: 'M5 12.500l4.500 4.500L19 7.500', bang: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.500v5.500M12 16.300h.01', clock: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 8v4.500l3 2',
  move: 'M4 12h15M13 6l6 6-6 6', people: 'M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3 19c0-3 2.500-5 6-5s6 2 6 5M16 5.500a3 3 0 0 1 0 5.500M17.500 14.300c2.200.6 3.500 2.300 3.500 4.700',
  play: 'M8 5l11 7-11 7z', pause: 'M9 5v14M15 5v14', out: 'M 14 4h6v6M20 4l-9 9M18 14v6H4V6h6', x: 'M6 6l12 12M18 6L6 18'
};
const HUB = { x: 800, y: 455 };
// each member has a silhouette of its own, so that it is known without its colour
const BEND = (s, t) => { const u = 1 - t, q = (j) => u * u * u * s[0][j] + 3 * u * u * t * s[1][j] + 3 * u * t * t * s[2][j] + t * t * t * s[3][j]; return [q(0), q(1)]; };
const SVG = 'http://www.w3.org/2000/svg', FILM = __FILM__;
const ROUND = (n, f) => Array.from({ length: n }, (_, j) => { const a = (j / n) * 6.2832 - 1.5708, q = f(j); return [Math.cos(a) * q, Math.sin(a) * q]; });
const SHAPE = { claude: ROUND(24, (j) => (j % 2 ? 0.86 : 0.74)), chatgpt: ROUND(6, () => 0.9), gemini: ROUND(4, () => 0.98), team: [[-0.72, -0.72], [0.72, -0.72], [0.72, 0.72], [-0.72, 0.72]] };
function rng(s) { return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }; }
const clock = (s) => Math.floor(s / 60) + ':' + String(Math.floor(s % 60)).padStart(2, '0');

class Component extends DCLogic {
  constructor(props) {
    super(props);
    const p = props || {}; this.now = 380;
    this.state = { mode: p.mode ?? 'overview', sel: p.sel ?? 'mv1', chat: p.chat === true, list: p.list === true, T: Number(p.at ?? 380), live: Number(p.at ?? 380) >= 380, play: false, speed: 1, cam: null, w: 0, h: 0, off: {}, query: p.find ?? '', back: [], draft: '', note: '', menu: null, fixed: false, look: null, said: [], moving: p.motion !== 'off', byUse: false, src: false, useful: false, lone: false, ww: typeof window === 'undefined' ? 1440 : window.innerWidth };
    this.mapRef = (el) => { this.map = el; if (el) this.measure(); };
    this.skyRef = (el) => { this.sky = el; }; this.netRef = (el) => { this.net = el; };
  }
  componentDidMount() {
    this.onSize = () => { this.measure(); if (window.innerWidth !== this.state.ww) this.setState({ ww: window.innerWidth }); };
    window.addEventListener('resize', this.onSize);
    if (typeof ResizeObserver !== 'undefined') { this.ro = new ResizeObserver(this.onSize); if (this.map) this.ro.observe(this.map); }
    this.onSize(); if (this.props.still !== true) this.animate();
  }
  componentWillUnmount() { cancelAnimationFrame(this.frame); window.removeEventListener('resize', this.onSize); if (this.ro) this.ro.disconnect(); clearInterval(this.timer); }
  measure() {
    if (!this.map) return;
    const w = this.map.clientWidth, h = this.map.clientHeight;
    if (w && (w !== this.state.w || h !== this.state.h)) this.setState({ w, h });
  }
  L(ar, en) { return (this.props.lang ?? 'ar') === 'en' ? en : ar; }

  // everything on the map is a recorded thing; all of it is made up here
  world() {
    const scene = this.props.scene ?? 'normal', lang = this.props.lang ?? 'ar', id = scene + lang;
    if (this.kept && this.kept.id === id) return this.kept;
    const L = (a, e) => this.L(a, e);
    const M = {
      claude: { name: 'Claude', c: 'var(--claude)', x: 1170, y: 270, rx: 325, ry: 205, n: 235, turn: 'rotate(45)', doing: L('يكتب orders.mjs', 'Writing orders.mjs'), model: 'Opus', maker: 'Anthropic', left: '75%', tool: 'Claude Code 2.1' },
      chatgpt: { name: 'ChatGPT', c: 'var(--chatgpt)', x: 430, y: 270, rx: 325, ry: 205, n: 205, turn: 'rotate(90)', doing: L('يصلح اختبار الدفع', 'Fixing the payment test'), model: 'GPT', maker: 'OpenAI', left: '45%', tool: 'Codex CLI 0.162' },
      gemini: { name: 'Gemini', c: 'var(--gemini)', x: 800, y: 745, rx: 360, ry: 185, n: 190, turn: 'rotate(-45)', doing: L('ينتظر عقد الطلبات', 'Waits for the order contract'), model: 'Gemini Pro', maker: 'Google', left: '12%', tool: 'Antigravity 1.6' }
    };
    let ids = ['claude', 'chatgpt', 'gemini'];
    if (scene === 'one') { ids = ['claude']; M.claude = { ...M.claude, x: 800, y: 430, rx: 560, ry: 350, n: 330 }; }
    if (scene === 'empty') ids = [];
    if (scene === 'huge') {
      const place = { claude: [1200, 200], chatgpt: [400, 200], gemini: [800, 800] };
      for (const k of ids) M[k] = { ...M[k], x: place[k][0], y: place[k][1], rx: 270, ry: 165, n: 190, doing: k === 'claude' ? L('3,210 عناصر', '3,210 items') : k === 'chatgpt' ? L('2,980 عنصراً', '2,980 items') : L('2,440 عنصراً', '2,440 items') };
      M.t1 = { name: L('فريق الاختبار', 'Test team'), c: 'var(--team)', x: 265, y: 650, rx: 225, ry: 145, n: 120, turn: 'rotate(20)', doing: L('4 أعضاء · 960 عنصراً', '4 members · 960 items'), team: true };
      M.t2 = { name: L('فريق الترجمة', 'Language team'), c: 'var(--team)', x: 1335, y: 650, rx: 225, ry: 145, n: 110, turn: 'rotate(-20)', doing: L('3 أعضاء · 650 عنصراً', '3 members · 650 items'), team: true };
      ids = ['claude', 'chatgpt', 'gemini', 't1', 't2'];
    }
    if (scene === 'offline') for (const k of ids) M[k].doing = L('آخر خبر 6:20', 'Last heard 6:20');
    const long = scene === 'long';
    let N = [
      ['schema', 'claude', 'file', 'db', 'schema.sql', 1400, 185, 60, 'ok', '12 KB', 'v3'],
      ['server', 'claude', 'file', 'file', 'src/server.mjs', 1285, 98, 130, 'ok', '18 KB', 'v2'],
      ['orders', 'claude', 'file', 'file', 'orders.mjs', 975, 215, 200, 'work', '9 KB', 'v1'],
      ['sql', 'claude', 'skill', 'skill', L('قواعد البيانات', 'Databases'), 955, 335, 48, 'ok', '', '1.4'],
      ['ctest', 'claude', 'check', 'check', L('اختبار الطلبات', 'Orders test'), 1025, 108, 235, 'ok', '', ''],
      ['checkout', 'chatgpt', 'file', 'file', 'checkout.mjs', 245, 160, 150, 'work', ' 14 KB', 'v2'],
      ['contract', 'chatgpt', 'file', 'file', long ? 'عقد الطلبات والمرتجعات والاستلام من الفرع api-contract-orders-v2.md' : 'api-contract.md', 575, 105, 95, 'work', '6 KB', 'v2'],
      ['ux', 'chatgpt', 'skill', 'skill', L('تجربة المستخدم', 'User experience'), 205, 300, 82, 'ok', '', '2.0'],
      ['auth', 'chatgpt', 'file', 'file', 'auth.mjs', 655, 220, 175, 'ok', '7 KB', 'v1'],
      ['ptest', 'chatgpt', 'check', 'check', L('اختبار الدفع', 'Payment test'), 345, 415, 262, 'bad', '', ''],
      ['index', 'gemini', 'file', 'file', 'index.html', 565, 690, 165, 'ok', '11 KB', 'v2'],
      ['card', 'gemini', 'file', 'file', 'product-card.mjs', 1065, 690, 245, 'stuck', '4 KB', 'v1'],
      ['arabic', 'gemini', 'skill', 'skill', L('التصميم العربي', 'Arabic design'), 545, 815, 205, 'ok', '', '1.1'],
      ['theme', 'gemini', 'file', 'file', 'theme.css', 1015, 835, 188, 'ok', '5 KB', 'v2'],
      ['hero', 'gemini', 'file', 'image', 'hero.png', 800, 885, 225, 'ok', '240 KB', 'v1'],
      ['pickup', 'app', 'gold', 'gold', L('قرار: استلام من الفرع', 'Decision: branch pickup'), 580, 555, 30, 'ok', '', ''],
      ['pay', 'app', 'gold', 'gold', L('ينتظر قرارك: الدفع', 'Your call: payment'), 1035, 560, 352, 'ask', '', '']
    ].map(([id, m, kind, icon, name, x, y, t, s, size, ver]) => ({ id, m, kind, icon, name, x, y, t, s, size, ver }));
    if (scene === 'one') {
      const at = { schema: [1190, 250], server: [980, 165], orders: [470, 270], sql: [440, 440], ctest: [640, 160], checkout: [1200, 420], contract: [700, 640], auth: [1080, 600], index: [500, 600] };
      N = N.filter((n) => at[n.id]).map((n) => ({ ...n, m: 'claude', x: at[n.id][0], y: at[n.id][1], s: n.s === 'work' ? 'ok' : n.s }));
    }
    if (scene === 'empty') N = [];
    if (scene === 'huge') {
      const g = (id, m, ar, en, x, y, s) => ({ id, m, kind: 'group', icon: 'people', name: L(ar, en), x, y, t: 0, s, size: '', ver: '' });
      N = [g('g1', 'claude', 'السلة · 1,240', 'Cart · 1,240', 1340, 130, 'ok'), g('g2', 'claude', 'المخزون · 870', 'Stock · 870', 1050, 120, 'ok'), g('g3', 'claude', 'الطلبات · 1,100', 'Orders · 1,100', 1375, 270, 'work'), g('g4', 'chatgpt', 'الدفع · 1,420', 'Payment · 1,420', 250, 125, 'stuck'), g('g5', 'chatgpt', 'الحسابات · 910', 'Accounts · 910', 560, 115, 'ok'), g('g6', 'gemini', 'الواجهة · 1,630', 'Pages · 1,630', 640, 740, 'ok'), g('g7', 'gemini', 'الصور · 810', 'Pictures · 810', 965, 870, 'ok')];
    }
    const pool = ['cart.css', 'price.mjs', 'menu.js', 'stock.sql', 'i18n.json', 'form.mjs', 'routes.mjs', 'tax.mjs', 'search.mjs', 'print.css'];
    const isles = {};
    ids.forEach((k, i) => {
      const m = M[k], r = rng(77 + i * 991), own = N.filter((n) => n.m === k), dots = [];
      for (let j = 0; j < m.n; j++) {
        const a = r() * 6.2832, far = r() < 0.12 ? 1 + r() * 0.16 : Math.sqrt(r()) * 0.97;
        const v = r(), kind = v < 0.5 ? 'msg' : v < 0.68 ? 'turn' : v < 0.86 ? 'file' : 'check';
        const d = { id: k + j, m: k, kind, x: m.x + Math.cos(a) * m.rx * far, y: m.y + Math.sin(a) * m.ry * far, t: Math.round(12 + r() * (k === 'gemini' && scene !== 'huge' ? 296 : 355)), used: r() < 0.3, s: 'ok' };
        if (scene === 'huge') d.t = 0;
        const near = [...own, ...dots].map((o) => [Math.hypot(o.x - d.x, (o.y - d.y) * 1.2), o]).filter((q) => q[0] > 12).sort((a, b) => a[0] - b[0]);
        d.to = near[0] && near[0][1]; d.also = near.slice(2, d.used ? 6 : 4).map((q) => q[1]);
        d.name = kind === 'file' ? pool[j % pool.length] : kind === 'check' ? L('شرط ', 'Condition ') + (j + 1) : kind === 'turn' ? L('محاولة ', 'Try ') + (j + 1) : L('رسالة ', 'Message ') + clock(d.t);
        dots.push(d);
      }
      isles[k] = { ...m, id: k, dots, own };
    });
    const has = (id) => N.some((n) => n.id === id);
    const E = [
      [30, 'app', 'gold', 'pickup', 'اعتمدت الخطة، والاستلام من الفرع', 'You approved the plan, with branch pickup'],
      [60, 'claude', 'file', 'schema', 'كتب Claude ‏schema.sql', 'Claude wrote schema.sql'],
      [95, 'chatgpt', 'file', 'contract', 'كتب ChatGPT ‏api-contract.md', 'ChatGPT wrote api-contract.md'],
      [161, 'claude', 'move', 'mv1', 'انتقل schema.sql من Claude إلى ChatGPT', 'schema.sql went from Claude to ChatGPT'],
      [172, 'claude', 'move', 'mv2', 'انتقلت حقول المنتجات من Claude إلى Gemini', 'Product fields went from Claude to Gemini'],
      [205, 'gemini', 'skill', 'arabic', 'وجّهت Gemini لمهارة التصميم العربي', 'You told Gemini to use Arabic design'],
      [262, 'chatgpt', 'bad', 'ptest', 'فشل اختبار الدفع', 'The payment test failed'],
      [290, 'chatgpt', 'move', 'hand', 'انتقلت auth.mjs من ChatGPT إلى Claude: حصته كانت منتهية', 'auth.mjs was handed from ChatGPT to Claude: its usage had ended'],
      [310, 'gemini', 'bad', 'card', 'تعثّر product-card.mjs: ينتظر عقد الطلبات', 'product-card.mjs is stuck: it waits for the order contract'],
      [352, 'app', 'gold', 'pay', 'ينتظر قرارك: طريقة الدفع', 'Waits for you: how to pay']
    ].filter((e) => scene === 'normal' || scene === 'offline' || scene === 'long' || (scene === 'one' && has(e[3]))).map(([t, m, kind, id, ar, en]) => ({ t, m, kind, id, text: L(ar, en) }));
    const V = scene === 'one' || scene === 'huge' || scene === 'empty' ? {} : {
      mv1: { t: 161, from: 'claude', to: 'chatgpt', node: 'schema', name: 'schema.sql', size: '12 KB', ver: 'v3' },
      mv2: { t: 172, from: 'claude', to: 'gemini', node: 'schema', name: L('حقول المنتجات', 'Product fields'), size: '2 KB', ver: 'v3' },
      hand: { t: 290, from: 'chatgpt', to: 'claude', node: 'auth', name: 'auth.mjs', size: '7 KB', ver: 'v1', hand: true }
    };
    this.kept = { id, M: isles, N, E, V, ids }; this.tie(this.kept); this.hot = null;
    return this.kept;
  }

  // ---- the body of the network: every thing has a weight and a spring, and every thread is tied at both its ends
  tie(W) {
    const hub = { x: HUB.x, y: HUB.y, px: HUB.x, py: HUB.y, sw: 0 }; W.hub = hub; W.at = {};
    for (const m of Object.values(W.M)) Object.assign(m, { px: m.x, py: m.y, x0: m.x, y0: m.y, vx: 0, vy: 0, sw: 0, sv: 0, ph: m.x * 0.7, lines: [] });
    const set = (o, c) => Object.assign(o, { c, ox: o.x - c.x, oy: o.y - c.y, ox0: o.x - c.x, oy0: o.y - c.y, vx: 0, vy: 0, tx: o.x, ty: o.y, ph: (o.x * 7.3 + o.y * 3.1) % 6.28, w: 0.5 + ((o.x * 13 + o.y * 7) % 10) / 14, ln: [] });
    for (const n of W.N) { set(n, W.M[n.m] || hub); W.at[n.id] = n; }
    for (const m of Object.values(W.M)) { for (const d of m.dots) { set(d, m); W.at[d.id] = d; d.ok = d.kind === 'msg' ? d.t : d.t + 6 + ((d.x * 17) % 70); } for (const d of m.dots) this.bind(m, d); for (const n of m.own) m.lines.push({ a: n, b: m, r: Math.hypot(n.x - m.x, n.y - m.y), root: true }); }
  }
  bind(m, d) { for (const q of [d.to, ...d.also]) if (q && !d.ln.includes(q)) { d.ln.push(q); q.ln.push(d); m.lines.push({ a: d, b: q, r: Math.hypot(d.x - q.x, d.y - q.y) || 1 }); } }
  kick(o, x, y, by) { const l = Math.hypot(x, y) || 1; o.vx += (x / l) * by; o.vy += (y / l) * by; }
  settle(dt, pushers) {
    const W = this.kept, go = this.state.moving && (this.props.scene ?? 'normal') !== 'offline', t = this.clockMs, s = Math.min(2.4, dt / 16.7), damp = Math.pow(0.86, s), heavy = Math.pow(0.9, s);
    // two members never lie over each other: they meet, the harder the faster, and the one that is not held makes room
    const all = Object.values(W.M), view = this.eye;
    for (const a of all) if (a.fx || a.fy) { a.px += a.fx * s; a.py += a.fy * s; const f = Math.pow(0.93, s); a.fx *= f; a.fy *= f; if (Math.hypot(a.fx, a.fy) < 0.15) { a.fx = a.fy = 0; this.forceUpdate(); } }
    if (all.length > 1) for (const a of all) {
      for (const b of [...all, W.hub]) {
        if (a === b || a.grab) continue; const h = b === W.hub, rx = (a.rx + (h ? 40 : b.rx)) * 0.93, ry = (a.ry + (h ? 55 : b.ry)) * 0.93, x = (a.px - b.px) / rx, y = (a.py - b.py) / ry, l = Math.hypot(x, y); if (l >= 1) continue;
        const u = l || 1, nx = (x / u || 0.3) * rx, ny = (y / u || 0.3) * ry, q = Math.hypot(nx, ny), hard = (((b.grab ? b.vx : b.fx || 0) - (a.fx || 0)) * nx + ((b.grab ? b.vy : b.fy || 0) - (a.fy || 0)) * ny) / q; if (hard > 5) this.crash(a, b, nx / q, ny / q, Math.min(60, hard));
        const f = (1 - l) * 0.09 * s; a.px += nx * f; a.py += ny * f;
      }
      if (!a.grab) for (const [p, f, lo, hi] of [['px', 'fx', (75 - view.x) / view.k, (this.state.w - 75 - view.x) / view.k], ['py', 'fy', (110 - view.y) / view.k, (this.state.h - 125 - view.y) / view.k]]) { if (this.state.cam || this.state.look || lo > hi) continue; const v = a[p]; if (v < lo || v > hi) { const e = v < lo ? lo : hi; if (Math.abs(a[f] || 0) > 5) { this.jolt(a, p === 'px' ? Math.sign(e - v) : 0, p === 'py' ? Math.sign(e - v) : 0, Math.abs(a[f])); a[f] *= -0.55; } a[p] += (e - v) * Math.min(1, 0.25 * s); } }
    }
    for (const m of Object.values(W.M)) {
      if (m.grab) { m.vx = m.vx * 0.55 + ((m.grab.x - m.x) / s) * 0.45; m.vy = m.vy * 0.55 + ((m.grab.y - m.y) / s) * 0.45; m.x = m.grab.x; m.y = m.grab.y; }
      else { const tx = m.px + (go ? Math.sin(t / 2300 + m.ph) * 7 : 0), ty = m.py + (go ? Math.cos(t / 2900 + m.ph) * 6 : 0); m.vx = (m.vx + (tx - m.x) * 0.03 * s) * heavy; m.vy = (m.vy + (ty - m.y) * 0.03 * s) * heavy; m.x += m.vx * s; m.y += m.vy * s; }
      m.sv = (m.sv + ((go ? Math.sin(t / 1700 + m.ph) * 0.014 : 0) - m.sw) * 0.05 * s) * heavy; m.sw += m.sv * s;
      for (const d of m.own) this.pull(d, s, damp, t, go, pushers, 0.6); for (const d of m.dots) this.pull(d, s, damp, t, go, pushers, 1);
    }
    for (const n of W.N) if (n.c === W.hub) this.pull(n, s, damp, t, go, pushers, 0.6);
  }
  // b runs into a: a is thrown along (x, y), b is stopped, and what is loose near the place flies about
  crash(a, b, x, y, hard) {
    if (this.clockMs - (a.met || -999) < 380) return; a.met = b.met = this.clockMs; a.fx = (a.fx || 0) + x * hard * 0.75; a.fy = (a.fy || 0) + y * hard * 0.75; if (!b.grab && b.fx !== undefined) { b.fx -= x * hard * 0.55; b.fy -= y * hard * 0.55; }
    this.jolt(a, x, y, hard); if (b.dots) this.jolt(b, -x, -y, hard * 0.7); else { this.beat = 1.6; this.act(b, 'bump', 480); } if (!this.state.moving) return;
    const part = a.rx / (a.rx + (b.rx || 60)), cx = a.x + (b.x - a.x) * part, cy = a.y + (b.y - a.y) * part; this.blast = { x: cx, y: cy, at: this.tick, hard }; for (let j = 0; j < 14 + hard; j++) { const g = Math.random() * 6.2832, v = (0.25 + Math.random()) * hard * 0.42; this.sparks.push({ x: cx, y: cy, vx: Math.cos(g) * v - x * v * 0.3, vy: Math.sin(g) * v - y * v * 0.3, c: j % 2 ? a.id : b.id || 'hub', at: this.tick, life: 500 + Math.random() * 700, r: 1.4 + Math.random() * 2.6 }); }
  }
  // the blow goes through him: hardest where it came from
  jolt(m, x, y, hard) { m.sv -= hard * 0.0011; this.act(m, 'bump', 480, hard > 9 ? 1300 + hard * 25 : 0); if (this.state.moving) for (const d of [...m.dots, ...m.own]) { const side = -((d.ox / m.rx) * x + (d.oy / m.ry) * y), f = hard * (0.18 + Math.max(0, side) * 0.75) * (0.5 + Math.random()); d.vx += x * f + (Math.random() - 0.5) * f * 1.1; d.vy += y * f + (Math.random() - 0.5) * f * 1.1; } }
  pull(d, s, damp, t, go, pushers, loose) {
    const c = d.c, out = Math.hypot(d.ox, d.oy) / 330, drift = go ? 6.5 * loose * d.w : 0;
    d.tx = c.x + d.ox * (1 + c.sw) + Math.sin(t / (1100 + d.w * 900) + d.ph) * drift; d.ty = c.y + d.oy * (1 + c.sw) + Math.cos(t / (1300 + d.w * 800) + d.ph * 2) * drift;
    if (d.grab) { d.vx = (d.grab.x - d.x) * 0.5; d.vy = (d.grab.y - d.y) * 0.5; d.x = d.grab.x; d.y = d.grab.y; return; }
    // what it is tied to pulls it along
    let ax = 0, ay = 0; for (const q of d.ln) { ax += q.x - q.tx; ay += q.y - q.ty; } const n = d.ln.length || 1, k = 0.1 / (1 + out * 1.5);
    d.vx += (d.tx + (ax / n) * 0.82 - d.x) * k * s; d.vy += (d.ty + (ay / n) * 0.82 - d.y) * k * s;
    for (const p of pushers) { const x = d.x - p.x, y = d.y - p.y, l = Math.hypot(x, y); if (l < p.r && l > 0.1) { const f = (1 - l / p.r) * p.f * s; d.vx += (x / l) * f; d.vy += (y / l) * f; } }
    d.vx *= damp; d.vy *= damp; d.x += d.vx * s; d.y += d.vy * s;
  }

  route(v) {
    const n = this.kept.at[v.node], m = this.kept.M[v.to], low = n.y > 600, side = n.x > HUB.x ? 848 : 752, dx = n.x - HUB.x, a = Math.atan2(m.y - HUB.y, m.x - HUB.x), bend = m.x > HUB.x ? 60 : -60, q = [Math.cos(a), Math.sin(a)];
    const out = low ? [[n.x, n.y - 18], [n.x, HUB.y + 190], [HUB.x + dx * 0.3, HUB.y + 130], [800, HUB.y + 78]] : [[n.x, n.y + 20], [n.x - dx * 0.12, HUB.y - 40], [HUB.x + dx * 0.55, HUB.y - 15], [side, HUB.y]];
    return [out, [[HUB.x + q[0] * 62, HUB.y + q[1] * 74], [HUB.x + q[0] * 190, HUB.y + q[1] * 190 + Math.abs(bend)], [m.x - q[0] * 170, m.y - q[1] * 170 + Math.abs(bend)], [m.x - q[0] * 80, m.y - q[1] * 92]]];
  }
  lane(k, back) { const m = this.kept.M[k], dx = m.x - HUB.x, dy = m.y - HUB.y, l = Math.hypot(dx, dy) || 1, side = back ? -16 : 16, a = [HUB.x + (dx / l) * 70, HUB.y + (dy / l) * 70], b = [m.x - (dx / l) * 78, m.y - (dy / l) * 78], c = [(a[0] + b[0]) / 2 - (dy / l) * side * 2, (a[1] + b[1]) / 2 + (dx / l) * side * 2], p = [a, c, c, b]; return back ? p.reverse() : p; }

  // what moves stands for something that happened: a request, an answer, a file, a reading, a new item
  born(m, t, kind) {
    const a = Math.random() * 6.2832, far = Math.sqrt(Math.random()) * 0.98, ox = Math.cos(a) * m.rx * far, oy = Math.sin(a) * m.ry * far;
    const near = [...m.own, ...m.dots].map((o) => [Math.hypot(o.ox - ox, (o.oy - oy) * 1.2), o]).filter((q) => q[0] > 12).sort((p, q) => p[0] - q[0]);
    const n = m.dots.length + 1, d = { id: m.id + 'n' + n, m: m.id, kind, x: m.x + ox, y: m.y + oy, t, used: Math.random() < 0.25, s: 'ok', to: near[0] && near[0][1], also: near.slice(1, 4).map((q) => q[1]), c: m, ox, oy, vx: 0, vy: 0, tx: m.x + ox, ty: m.y + oy, ph: a, w: 0.5 + Math.random() * 0.7, ln: [], ok: kind === 'msg' ? t : t + 5 + Math.random() * 12 };
    d.name = kind === 'file' ? 'part-' + n + '.mjs' : kind === 'check' ? this.L('شرط ', 'Condition ') + n : kind === 'turn' ? this.L('محاولة ', 'Try ') + n : this.L('رسالة ', 'Message ') + clock(t);
    this.bind(m, d); this.kept.at[d.id] = d; m.dots.push(d); d.hide = true; return d;
  }
  // a short act: it is played once, and what follows a hard blow is a dizzy head
  act(o, name, ms, dizzy) { const t = performance.now(); o.act = { name, at: t, till: t + ms }; o.dizzy = dizzy ? t + ms + dizzy : 0; o.flew = false; }
  // what is seen of a member now. The hand and the blow come first, then the work that is on record
  film(k, o, base) {
    const t = performance.now(), v = Math.hypot(o.fx || 0, o.fy || 0), held = o.grab && this.drag && this.drag.moved; if (o.act && o.act.till < t) o.act = null;
    if (o.act && o.act.name === 'bump') return 'bump'; if (held) { o.flew = true; o.dizzy = 0; return 'held'; }
    if (o.dizzy > t) return 'dizzy'; if (o.flew) { if (v > 2.2) return 'fly'; this.act(o, 'land', 640); } if (o.act) return o.act.name;
    if (k === 'hub') { const p = (this.packs || []).find((q) => q.name && q.spot && Math.hypot(q.spot[0] - HUB.x, q.spot[1] - HUB.y) < 190); if (p) { o.left = p.spot[0] < HUB.x; return 'carry'; } return ''; }
    return base.endsWith('-work') && o.does && o.does.from <= this.tick && o.does.till > this.tick ? o.does.name : '';
  }
  // the frames are one table of parts and numbers; only the one on show is made
  show(el, k, o, still) {
    const svg = el.querySelector('svg[data-pose]'), use = svg && svg.firstElementChild; if (!use) return; const who = k === 'hub' || o.team ? 'batriq' : k, base = svg.getAttribute('data-pose'), name = this.state.moving ? this.film(k, o, base) : '', id = 'film-' + k; let href = base;
    if (name) {
      const [ms, loop, , shapes, frames] = FILM[1][who + '-' + name]; if (o.shot !== name) { o.shot = name; o.from = o.act ? o.act.at : performance.now(); } const n = Math.floor((performance.now() - o.from) / ms), i = loop ? n % 16 : Math.min(15, n);
      this.reel = this.reel && this.reel.isConnected ? this.reel : null; const root = el.getRootNode(); if (!this.reel) { this.reel = document.createElementNS(SVG, 'svg'); this.reel.setAttribute('width', 0); this.reel.setAttribute('height', 0); this.reel.setAttribute('aria-hidden', 'true'); this.reel.style.position = 'absolute'; (root.body || root).appendChild(this.reel); }
      let sym = [...this.reel.children].find((q) => q.id === id); if (!sym) { sym = document.createElementNS(SVG, 'symbol'); sym.id = id; sym.setAttribute('viewBox', '0 0 100 100'); this.reel.appendChild(sym); }
      const key = name + i; if (sym.dataset.at !== key) { sym.dataset.at = key; const f = frames[i]; let j = 1; sym.innerHTML = shapes[f[0]].map((w) => FILM[0][w]).join('').replace(/~/g, () => f[j++]); } href = '#' + id;
    } else o.shot = '';
    if (use.getAttribute('href') !== href) use.setAttribute('href', href);
    const turn = name === 'fly' ? (o.fx < 0 ? -1 : 1) : name === 'carry' && o.left ? -1 : 1, lean = name === 'fly' ? Math.max(-55, Math.min(55, (Math.atan2(o.fy, Math.abs(o.fx) + 0.01) * 57.3))) * turn : name === 'held' ? Math.max(-26, Math.min(26, -o.vx * 1.1)) : 0;
    o.lean = (o.lean || 0) + (lean - (o.lean || 0)) * 0.25; const play = ['held', 'fly', 'bump', 'dizzy', 'land'].includes(name); o.big = (o.big || 1) + ((play ? 1.35 : name ? 1.12 : 1) - (o.big || 1)) * 0.25; const z = o.big.toFixed(3); svg.style.scale = turn < 0 ? `-${z} ${z}` : z === '1.000' ? '' : z; el.style.zIndex = play ? 5 : ''; svg.style.rotate = Math.abs(o.lean) > 0.4 ? o.lean.toFixed(1) + 'deg' : ''; svg.style.transformOrigin = name === 'held' ? '50% 4%' : name === 'fly' ? '50% 50%' : '50% 92%'; svg.style.animationPlayState = name ? 'paused' : '';
  }
  // it leaves the member, takes its place, and those around it make room
  pop(d) { const m = d.c; d.hide = false; if (!this.state.moving) return; d.x = m.x; d.y = m.y; d.at = this.tick; for (const q of d.ln) this.kick(q, q.x - d.tx, q.y - d.ty, 7); }
  send(o) { if (this.state.moving && this.packs.length < 260) this.packs.push({ born: this.tick, wait: 0, ms: 900, r: 3.4, ...o }); }
  ring(o, c, wait, box) { if (this.state.moving) this.rings.push({ o, c, box, at: this.tick + (wait || 0) }); }
  // one turn of a member: asked, it reads what it needs, something new is there, and the answer comes back
  turn(k, d, quick) {
    const W = this.kept, m = W.M[k]; if (!m) return; this.busy = k; const ms = quick ? 420 : 950, many = W.ids.length > 1, L = this.look; if (!this.state.moving) { if (d) d.hide = false; return; }
    if (many) this.send({ seg: () => this.lane(k), c: 'hub', ms, end: () => { m.sv += 0.012; this.kick(m, m.x - HUB.x, m.y - HUB.y, 1.6); } });
    const pool = m.dots.filter((q) => !q.hide && L.alive(q)); let wait = ms * 0.8, edge = pool.length ? [pool[Math.floor(Math.random() * pool.length)]] : []; const seen = new Set(edge);
    for (let j = 0; j < 4 && edge.length; j++) {
      const next = [];
      for (const at of edge.slice(0, 4)) for (const to of at.ln.slice(0, 5)) { if (seen.has(to) || to.hide || !L.alive(to) || next.length > 5) continue; seen.add(to); next.push(to); this.send({ seg: () => [[at.x, at.y], [at.x, at.y], [to.x, to.y], [to.x, to.y]], c: k, ms: ms * 0.42, wait, r: 3.4, line: true, glow: 800, end: () => { this.kick(to, to.x - at.x, to.y - at.y, 5); this.kick(at, to.x - at.x, to.y - at.y, 2.5); if (to.icon) this.ring(to, k, 0, true); } }); }
      edge = next; wait += ms * 0.4;
    }
    m.does = { name: d && d.kind === 'check' ? 'search' : 'read', from: this.tick + ms * 0.8, till: this.tick + wait + 500 };
    if (d) { this.send({ seg: () => [[m.x, m.y], [m.x, m.y], [d.tx, d.ty], [d.tx, d.ty]], c: k, ms: 1, wait, r: 0, end: () => { this.pop(d); this.ring(d, k, 260); } }); wait += ms * 0.7; }
    if (many) this.send({ seg: () => this.lane(k, true), c: k, ms, wait, end: () => { this.beat = 1; } });
  }
  fly(v) {
    this.busy = v.to; if (!this.state.moving) return; const n = this.kept.at[v.node], m = this.kept.M[v.to]; this.ring(n, v.from, 0, true);
    this.send({ seg: () => this.route(v)[0], c: v.from, ms: 1500, name: v.name, end: () => { this.beat = 1; } });
    this.send({ seg: () => this.route(v)[1], c: v.to, ms: 1300, wait: 1500, name: v.name, end: () => { m.sv += 0.03; this.kick(m, m.x - HUB.x, m.y - HUB.y, 5); for (const d of m.dots) if (Math.random() < 0.3) this.kick(d, d.x - m.x, d.y - m.y, 6); } });
  }
  animate() {
    this.packs = []; this.rings = []; this.sparks = []; this.tick = 0; this.clockMs = 0; this.beat = 0; this.dimv = 0; this.due = {}; let last = 0, second = 0, moveAt = 5000, moveNo = 0;
    const MOVES = [['orders', 'claude', 'chatgpt'], ['theme', 'gemini', 'claude'], ['auth', 'chatgpt', 'claude'], ['server', 'claude', 'gemini'], ['checkout', 'chatgpt', 'gemini']];
    const step = (now) => {
      this.frame = requestAnimationFrame(step); const dt = Math.min(60, now - last); last = now; const S = this.state, W = this.kept;
      if (!W || !this.sky || !this.net || !S.w || !this.look) return;
      const goes = S.live || S.play, scene = this.props.scene ?? 'normal';
      if (goes) this.tick += dt; if (goes || !S.moving) this.clockMs += dt;
      // the work goes on by itself, whether it is looked at or not
      if (W.ids.length && scene !== 'offline') {
        second += dt; if (second > 1000) { second -= 1000; this.now += 1; if (S.live) this.setState({ T: this.now }); else this.forceUpdate(); }
        for (const k of W.ids) {
          if (k === 'gemini' && scene === 'normal' && !S.fixed) continue;
          this.due[k] = (this.due[k] ?? Math.random() * 900) - dt; if (this.due[k] > 0) continue;
          this.due[k] = 1300 + Math.random() * 1200; const r = Math.random(), d = W.M[k].dots.length < 420 ? this.born(W.M[k], this.now, r < 0.5 ? 'msg' : r < 0.72 ? 'turn' : r < 0.88 ? 'check' : 'file') : null; if (S.live) this.turn(k, d); else if (d) d.hide = false;
        }
        moveAt -= dt; if (moveAt < 0 && scene === 'normal') {
          moveAt = 8500; const [node, from, to] = MOVES[moveNo++ % MOVES.length], n = W.at[node], id = 'mv' + (10 + moveNo), nm = { claude: 'Claude', chatgpt: 'ChatGPT', gemini: 'Gemini' };
          W.V[id] = { t: this.now, from, to, node, name: n.name, size: n.size, ver: n.ver }; W.E.push({ t: this.now, m: from, kind: 'move', id, text: this.L(`انتقل ${n.name} من ${nm[from]} إلى ${nm[to]}`, `${n.name} went from ${nm[from]} to ${nm[to]}`) }); if (S.live) this.fly(W.V[id]);
        }
      }
      // what has just been proven takes its colour, and is seen to
      if (goes && this.was !== undefined && S.T > this.was && S.T - this.was < 30) { let left = 5; for (const m of Object.values(W.M)) for (const d of m.dots) if (left && d.kind !== 'msg' && d.ok > this.was && d.ok <= S.T) { left--; this.ring(d, m.id); this.kick(d, d.x - m.x, d.y - m.y, 5); } }
      // the recording: each thing comes to its place at its own time
      if (S.play && this.was !== undefined && S.T > this.was) {
        let left = S.speed > 5 ? 2 : 4;
        for (const m of Object.values(W.M)) for (const d of m.dots) if (left && d.t > this.was && d.t <= S.T) { left--; this.pop(d); this.turn(m.id, null, S.speed > 1); }
        for (const v of Object.values(W.V)) if (v.t > this.was && v.t <= S.T) this.fly(v);
      }
      this.was = S.T;
      if (this.showing !== this.shownV) { this.shownV = this.showing; if (this.showing) this.fly(this.showing); }
      this.beat *= Math.pow(0.94, dt / 16.7); if (this.next && this.next !== this.hot && now - this.nextAt > (this.next.rx ? 420 : 110)) this.hot = this.next;
      const pushers = []; if (this.mouse && S.moving && !(this.drag && this.drag.o)) pushers.push({ ...this.mouse, r: 70, f: 0.55 });
      for (const p of this.packs) if (p.name && p.spot) pushers.push({ x: p.spot[0], y: p.spot[1], r: 95, f: 1.5 });
      const e = this.eye, q = this.goal, f = !S.moving || (this.drag && this.drag.moved && !this.drag.o) ? 1 : 1 - Math.pow(S.look && !S.cam ? 0.955 : 0.8, dt / 16.7); this.eye = Math.abs(q.k - e.k) + Math.abs(q.x - e.x) * 0.01 + Math.abs(q.y - e.y) * 0.01 < 0.002 ? q : { k: e.k + (q.k - e.k) * f, x: e.x + (q.x - e.x) * f, y: e.y + (q.y - e.y) * f };
      if (S.look && S.live) { this.stay = (this.stay || 0) + dt; if (this.stay > 5200 && this.busy && this.busy !== S.look) { this.stay = 0; this.setState({ look: this.busy }); } }
      this.settle(dt, pushers); this.follow(); this.paintNet(dt); this.paintSky();
    };
    this.frame = requestAnimationFrame(step);
  }
  componentDidUpdate() { this.follow(); }
  // names and members go where their thing went
  follow() {
    if (!this.map || !this.kept || !this.kept.hub || !this.placed || !this.map.querySelectorAll) return; const c = this.eye, hot = this.hot, near = hot && this.nearOf(hot);
    for (const el of this.map.querySelectorAll('[data-id]')) {
      const id = el.dataset.id, o = id[0] === '@' ? this.kept.M[id.slice(1)] : this.kept.at[id], was = this.placed[id]; if (!o || !was) continue;
      el.style.translate = `${(o.x * c.k + c.x - was[0]).toFixed(1)}px ${(o.y * c.k + c.y - was[1]).toFixed(1)}px`;
      if (o.rx) this.show(el, id.slice(1), o); else o.wide = el.offsetWidth; el.style.opacity = near && !near.has(o) && !(o.rx && hot.c === o) ? (1 - this.dimv * (this.deep || 0.84)).toFixed(2) : '';
    }
    const hub = this.map.querySelector('[data-hub]'); if (hub) this.show(hub, 'hub', this.kept.hub);
  }
  nearOf(o) { if (o.rx) return new Set([o, ...o.own]); return new Set([o, ...o.ln]); }

  sized(cv) { const { w, h } = this.state, z = Math.min(2, window.devicePixelRatio || 1); if (cv.width !== Math.round(w * z)) cv.width = Math.round(w * z); if (cv.height !== Math.round(h * z)) cv.height = Math.round(h * z); const g = cv.getContext('2d'); g.setTransform(z, 0, 0, z, 0, 0); g.clearRect(0, 0, w, h); g.globalAlpha = 1; g.lineCap = 'round'; g.lineJoin = 'round'; return g; }
  ink(c) { const key = this.dark + (c.length < 3 ? 'team' : c); this.inks = this.inks || {}; if (!this.inks[key]) { const v = getComputedStyle(this.sky).getPropertyValue('--' + (c.length < 3 ? 'team' : c)).trim(); if (!v) return '#999'; this.inks[key] = v; } return this.inks[key]; }
  hatch(g, m, cam) {
    const key = this.dark + m.id; this.hatches = this.hatches || {};
    if (!this.hatches[key]) { const c = document.createElement('canvas'); c.width = c.height = 18; const q = c.getContext('2d'); q.strokeStyle = this.ink(m.id); q.lineWidth = 3.2; q.beginPath(); q.moveTo(9, -1); q.lineTo(9, 19); q.stroke(); this.hatches[key] = g.createPattern(c, 'repeat'); }
    const p = this.hatches[key]; p.setTransform(new DOMMatrix().translate(m.x * cam.k + cam.x, m.y * cam.k + cam.y).rotate(Number(m.turn.match(/-?\d+/)[0])).scale(cam.k / 2)); return p;
  }
  paintNet(dt) {
    const g = this.sized(this.net), W = this.kept, cam = this.eye, k = cam.k, L = this.look, S = this.state, X = (x) => x * k + cam.x, Y = (y) => y * k + cam.y, hot = this.hot && (this.hot.rx || (L.alive(this.hot) && !this.hot.hide)) ? this.hot : null;
    this.dimv += ((hot ? 1 : 0) - this.dimv) * Math.min(1, dt / 90); if (hot) this.deep = hot.rx ? 0.62 : 0.84; const dim = 1 - this.dimv * (this.deep || 0.84), big = Math.max(0.75, Math.min(1.7, k / 0.62)), seen = (o) => o.rx || (!o.hide && L.alive(o) && L.shown(o.kind));
    const bez = (s) => { g.moveTo(X(s[0][0]), Y(s[0][1])); g.bezierCurveTo(X(s[1][0]), Y(s[1][1]), X(s[2][0]), Y(s[2][1]), X(s[3][0]), Y(s[3][1])); };
    for (const m of Object.values(W.M)) {
      const mine = hot === m, a = L.op(m.id) * (mine ? 1 : dim), col = this.ink(m.id), t = this.clockMs;
      // its shape, never quite still
      const pts = SHAPE[m.id] || SHAPE.team; g.beginPath(); pts.forEach(([x, y], j) => { const f = 1 + m.sw * 2 + (S.moving ? Math.sin(t / 1400 + j * 1.7 + m.ph) * 0.022 : 0), q = [X(m.x + x * m.rx * f), Y(m.y + y * m.ry * f)]; j ? g.lineTo(q[0], q[1]) : g.moveTo(q[0], q[1]); }); g.closePath(); g.globalAlpha = a * 0.36; g.fillStyle = this.hatch(g, m, cam); g.fill();
      // the threads; one that is pulled shows it
      g.strokeStyle = col; const tight = new Path2D(), calm = new Path2D(); for (const l of m.lines) { if (!seen(l.a) || !seen(l.b)) continue; const len = Math.hypot(l.a.x - l.b.x, l.a.y - l.b.y), p = !l.root && len > l.r * 1.3 + 9 ? tight : calm; p.moveTo(X(l.a.x), Y(l.a.y)); p.lineTo(X(l.b.x), Y(l.b.y)); }
      g.globalAlpha = a * (this.dark ? 0.42 : 0.38); g.lineWidth = 0.75 * big; g.stroke(calm); g.globalAlpha = a * 0.95; g.lineWidth = 1.5 * big; g.stroke(tight);
      // the things: grey until it is proven
      const P = {}; const put = (key) => (P[key] = P[key] || new Path2D()); const r = 1.55 * big, R = 2.4 * big, fw = 4.6 * big, fh = 2.2 * big, b = 3 * big;
      for (const d of m.dots) { if (!seen(d)) continue; const x = X(d.x), y = Y(d.y), raw = d.ok > S.T; if (x < -20 || y < -20 || x > S.w + 20 || y > S.h + 20) continue; const p = put(d.kind + (raw ? '!' : d.used && d.kind === 'file' ? '+' : '')); if (d.kind === 'msg') { p.moveTo(x + r, y); p.arc(x, y, r, 0, 7); } else if (d.kind === 'turn') { p.moveTo(x + R, y); p.arc(x, y, R, 0, 7); } else if (d.kind === 'file') p.rect(x - fw, y - fh, fw * 2, fh * 2); else p.rect(x - b, y - b, b * 2, b * 2); }
      for (const key in P) { const kind = key.replace(/[!+]/, ''), raw = key.endsWith('!'); g.globalAlpha = a * L.o[kind] * (raw ? 0.75 : 1); const c = raw ? this.ink('soft') : key.endsWith('+') ? this.ink('hub') : col; if (kind === 'check') { g.fillStyle = this.ink('map'); g.fill(P[key]); g.strokeStyle = c; g.lineWidth = 1.4 * big; g.stroke(P[key]); } else { g.fillStyle = c; g.fill(P[key]); } }
      if (W.ids.length > 1) { g.globalAlpha = L.op(m.id) * (mine ? 0.8 : dim * 0.34); g.strokeStyle = this.ink('hub'); g.lineWidth = mine ? 2 : 1; g.beginPath(); bez(this.lane(m.id)); bez(this.lane(m.id, true)); g.stroke(); }
    }
    // Batriq in the middle: one ray for each part that is done
    if (L.rays) { const turn = this.tick * 0.00016; g.strokeStyle = this.ink('hub'); g.fillStyle = this.ink('hub'); for (let j = 0; j < L.rays; j++) { const a = (j / 40) * 6.2832 - 1.57 + turn, q = 78 + (j % 3) * 9 + this.beat * (10 + (j % 4) * 7), x = X(HUB.x + Math.cos(a) * q), y = Y(HUB.y + Math.sin(a) * q); g.globalAlpha = dim * 0.4; g.lineWidth = 0.8; g.beginPath(); g.moveTo(X(HUB.x), Y(HUB.y)); g.lineTo(x, y); g.stroke(); g.globalAlpha = dim; g.beginPath(); g.arc(x, y, 1.7 * big, 0, 7); g.fill(); } }
    // who waits, and for what
    if (L.stuck) { const c = W.at.card, w = W.at.contract, p = this.hot === c || this.hot === w ? 1 : dim; g.globalAlpha = p; g.strokeStyle = this.ink('bad'); g.lineWidth = 2; g.setLineDash([7, 7]); g.lineDashOffset = -(this.tick / 34) % 14; g.beginPath(); bez([[c.x, c.y - 15], [c.x - 5, c.y - 90], [HUB.x + 140, HUB.y + 25], [HUB.x + 48, HUB.y + 7]]); bez([[HUB.x - 48, HUB.y - 15], [HUB.x - 110, HUB.y - 75], [w.x + 25, w.y + 155], [w.x, w.y + 17]]); g.stroke(); g.setLineDash([]); }
    if (L.showV) { const s = this.route(L.showV); [[s[0], L.showV.from], [s[1], L.showV.to]].forEach(([q, who]) => { g.strokeStyle = g.fillStyle = this.ink(who); g.globalAlpha = dim * 0.2; g.lineWidth = 9; g.beginPath(); bez(q); g.stroke(); g.globalAlpha = dim; g.lineWidth = 2.4; g.beginPath(); bez(q); g.stroke(); g.setLineDash([0, 26]); g.lineDashOffset = -(this.tick / 22) % 26; g.lineWidth = 7; g.beginPath(); bez(q); g.stroke(); g.setLineDash([]); }); }
    this.flow(g, X, Y, dim);
    // the one looked at, with its own threads only
    for (const o of new Set([hot, W.at[S.sel]])) { if (!o || o.rx || !seen(o)) continue; const c = this.ink(o.kind === 'skill' ? 'skill' : o.kind === 'gold' ? 'gold' : o.m); g.strokeStyle = g.fillStyle = c; g.globalAlpha = o === hot ? this.dimv : 0.9 * dim; g.lineWidth = 1.9; g.beginPath(); for (const q of o.ln) if (seen(q)) { g.moveTo(X(o.x), Y(o.y)); g.lineTo(X(q.x), Y(q.y)); } if (o.icon && o.c.rx) { g.moveTo(X(o.x), Y(o.y)); g.lineTo(X(o.c.x), Y(o.c.y)); } g.stroke(); for (const q of [o, ...o.ln]) if (seen(q)) { g.beginPath(); g.arc(X(q.x), Y(q.y), q === o ? 5.5 : 3.6, 0, 7); g.fill(); } }
    g.globalAlpha = 1;
  }
  flow(g, X, Y, dim) {
    const S = this.state, W = this.kept, L = this.look, on = BEND;
    for (const p of this.packs) if (!p.hit && this.tick >= p.born + p.wait + p.ms) { p.hit = true; if (p.end) p.end(); }
    this.packs = this.packs.filter((p) => this.tick < p.born + p.wait + p.ms + (p.glow || 0));
    for (const p of this.packs) {
      const gone = (this.tick - p.born - p.wait) / p.ms, raw = Math.min(1, gone); if (raw < 0 || !p.r) continue; const t = raw < 0.5 ? 2 * raw * raw : 1 - 2 * (1 - raw) * (1 - raw), s = p.seg(), tip = on(s, t); p.spot = gone < 1 ? tip : null; g.fillStyle = this.ink(p.c);
      if (p.line) { g.globalAlpha = dim * (gone > 1 ? Math.max(0, 0.95 * (1 - ((gone - 1) * p.ms) / p.glow)) : 0.95); g.strokeStyle = g.fillStyle; g.lineWidth = 2.2; g.beginPath(); g.moveTo(X(s[0][0]), Y(s[0][1])); g.lineTo(X(tip[0]), Y(tip[1])); g.stroke(); }
      if (gone <= 1) for (let j = 8; j >= 0; j--) { const q = t - j * 0.022; if (q < 0) continue; const [x, y] = on(s, q); g.globalAlpha = dim * (j ? 0.5 * (1 - j / 9) : 1); g.beginPath(); g.arc(X(x), Y(y), p.r * (j ? 1 - j / 12 : 1.25), 0, 7); g.fill(); }
    }
    // words coming in from whoever is writing now; who waits sends nothing
    if (S.moving && S.live && W.ids.length > 1 && (this.props.scene ?? 'normal') !== 'offline') for (const k of W.ids) { if (k === 'gemini' && L.stuck) continue; const s = this.lane(k, true); g.fillStyle = this.ink(k); for (let j = 0; j < 9; j++) { const t = (this.tick / 2100 + j / 9) % 1, [x, y] = on(s, t); g.globalAlpha = dim * Math.min(1, 5 * t, 5 * (1 - t)) * 0.9; g.beginPath(); g.arc(X(x), Y(y), j % 3 ? 2.4 : 3.8, 0, 7); g.fill(); } }
    g.globalAlpha = 1;
  }
  paintSky() {
    const g = this.sized(this.sky), cam = this.eye, S = this.state, W = this.kept, L = this.look, X = (x) => x * cam.k + cam.x, Y = (y) => y * cam.k + cam.y, dim = 1 - this.dimv * (this.deep || 0.84);
    const card = (x, y, lines, back, front, line) => { g.font = '700 13px "IBM Plex Sans Arabic", sans-serif'; g.direction = (this.props.lang ?? 'ar') === 'en' ? 'ltr' : 'rtl'; const wide = Math.max(...lines.map((t) => g.measureText(t).width)) + 24, tall = lines.length * 19 + 10; x = Math.max(wide / 2 + 6, Math.min(S.w - wide / 2 - 6, x)); g.beginPath(); g.roundRect(x - wide / 2, y - tall / 2, wide, tall, 8); g.fillStyle = back; g.fill(); if (line) { g.strokeStyle = line; g.lineWidth = 1.5; g.stroke(); } g.fillStyle = front; g.textAlign = 'center'; g.textBaseline = 'middle'; lines.forEach((t, j) => { if (j) g.font = '400 12px "IBM Plex Sans Arabic", sans-serif'; g.fillText(t, x, y - tall / 2 + 15 + j * 19); }); };
    this.rings = this.rings.filter((p) => this.tick < p.at + 900);
    for (const p of this.packs) if (p.name && p.spot) card(X(p.spot[0]), Y(p.spot[1]), [p.name], this.ink(p.c), this.dark ? '#0b0b0c' : '#fff');
    for (const p of this.rings) { const t = (this.tick - p.at) / 900; if (t < 0) continue; g.globalAlpha = dim * (1 - t); g.lineWidth = 1.8; g.strokeStyle = p.box ? this.ink('hub') : this.ink(p.c); g.beginPath(); if (p.box && this.placed[p.o.id]) { const w = (p.o.wide || 40) / 2 + 4 + t * 8; const f = p.o.off || [0, 0]; g.roundRect(X(p.o.x) + f[0] - w, Y(p.o.y) + f[1] - 18 - t * 8, w * 2, 36 + t * 16, 9); } else g.arc(X(p.o.x), Y(p.o.y), 4 + t * 20, 0, 7); g.stroke(); }
    // two of them met
    const now = this.tick; this.sparks = this.sparks.filter((p) => now - p.at < p.life); for (const p of this.sparks) { p.x += p.vx; p.y += p.vy; p.vx *= 0.93; p.vy *= 0.93; g.globalAlpha = 1 - (now - p.at) / p.life; g.fillStyle = this.ink(p.c); g.beginPath(); g.arc(X(p.x), Y(p.y), p.r, 0, 7); g.fill(); }
    const bl = this.blast; if (bl && now - bl.at < 650) { const t = (now - bl.at) / 650, q = 1 - (1 - t) * (1 - t); g.strokeStyle = this.ink('hub'); for (const f of [1, 0.62]) { g.globalAlpha = (1 - t) * 0.9 * f; g.lineWidth = 1 + (1 - t) * 5 * f; g.beginPath(); g.arc(X(bl.x), Y(bl.y), q * (50 + bl.hard * 3.2) * f, 0, 7); g.stroke(); } }
    // what is under the pointer says what it is
    const o = this.hot; if (o && !o.rx && !(this.drag && this.drag.moved) && L.alive(o)) { g.globalAlpha = this.dimv; card(X(o.x), Y(o.y) + (Y(o.y) > S.h - 110 ? -50 : 52), L.tell(o), this.ink('raised'), this.ink('ink'), this.ink(o.kind === 'skill' ? 'skill' : o.kind === 'gold' ? 'gold' : o.m)); }
    g.globalAlpha = 1;
  }

  // the hand: a member is moved with all that is his, a thing is pulled and springs back, the empty part moves the view
  spot(e) { const r = this.map.getBoundingClientRect(), z = r.width / this.map.clientWidth || 1, c = this.eye || this.cam(); return { x: ((e.clientX - r.left) / z - c.x) / c.k, y: ((e.clientY - r.top) / z - c.y) / c.k, z }; }
  under(e) {
    const el = e.target.closest && e.target.closest('[data-id]'), W = this.kept, L = this.look; if (el) return el.dataset.id[0] === '@' ? W.M[el.dataset.id.slice(1)] : W.at[el.dataset.id]; if (e.target.closest && e.target.closest('button')) return null;
    const p = this.spot(e); let best = null, near = 13 / (this.eye || this.cam()).k; for (const m of Object.values(W.M)) for (const d of m.dots) { const q = Math.hypot(d.x - p.x, d.y - p.y); if (q < near && !d.hide && L.alive(d) && L.shown(d.kind)) { near = q; best = d; } } return best;
  }
  down(e) { if (e.button) return; const p = this.spot(e), o = this.under(e); if (!o && e.target.closest('button')) return; this.drag = { x: e.clientX, y: e.clientY, z: p.z, o, dx: o ? o.x - p.x : 0, dy: o ? o.y - p.y : 0, cam: this.eye || this.cam(), chip: !!e.target.closest('button') }; if (this.state.menu) this.setState({ menu: null }); }
  move(e) {
    const d = this.drag; if (!d) { const p = this.spot(e); this.mouse = { x: p.x, y: p.y }; if (e.pointerType !== 'touch') { const o = this.under(e); if (o !== this.next) { this.next = o; this.nextAt = performance.now(); if (!o) this.hot = null; } } return; }
    const a = (e.clientX - d.x) / d.z, b = (e.clientY - d.y) / d.z; if (!d.moved) { if (Math.hypot(a, b) < 4) return; d.moved = true; try { this.map.setPointerCapture(e.pointerId); } catch (_) {} }
    if (!d.o) return this.setState({ look: null, cam: { k: d.cam.k, x: d.cam.x + a, y: d.cam.y + b } });
    const p = this.spot(e), c = this.eye, { w, h } = this.state, room = d.o.rx ? 70 : 40; d.o.grab = { x: Math.max((room - c.x) / c.k, Math.min((w - room - c.x) / c.k, p.x + d.dx)), y: Math.max((95 - c.y) / c.k, Math.min((h - 75 - c.y) / c.k, p.y + d.dy)) }; if (d.o.rx) { d.o.px = d.o.grab.x; d.o.py = d.o.grab.y; d.o.heldAt = performance.now(); d.o.fx = d.o.fy = 0; this.arranged = true; }
  }
  up() { const d = this.drag; this.drag = null; if (!d) return; if (d.o) d.o.grab = null; if (d.moved) { if (d.o && d.o.rx && this.state.moving) { const f = Math.min(1, 45 / (Math.hypot(d.o.vx, d.o.vy) || 1)), old = performance.now() - (d.o.heldAt || 0) > 90 ? 0 : 1; d.o.fx = d.o.vx * f * 0.8 * old; d.o.fy = d.o.vy * f * 0.8 * old; } if (d.o && d.o.icon) { d.o.ox = d.o.x - d.o.c.x; d.o.oy = d.o.y - d.o.c.y; this.arranged = true; } if (d.o) this.setState({ menu: null }); } else if (d.o && !d.chip) this.open(d.o.id); }
  leave() { if (!this.drag) { this.hot = null; this.next = null; this.mouse = null; } }
  tidy() { for (const m of Object.values(this.kept.M)) { m.fx = m.fy = 0; m.px = m.x0; m.py = m.y0; } for (const n of this.kept.N) { n.ox = n.ox0; n.oy = n.oy0; } this.arranged = false; this.setState({ menu: null }); }

  fitCam(w, h) { const s = this.props.scene; const pad = 54, k = Math.min((w - 20) / 1560, (h - pad - 14) / 925); return { k, x: (w - 1600 * k) / 2, y: pad + (h - pad -  14 - 925 * k) / 2 - 28 * k }; }
  cam() {
    const { cam, w, h } = this.state;
    if (cam) return cam; if (this.state.look && this.kept && this.kept.M[this.state.look]) { const m = this.kept.M[this.state.look]; return this.nearCam(m.px, m.py, 1.55); }
    const W = this.world(), f = this.props.focus;
    if (f && W.M[f]) return this.nearCam(W.M[f].x, W.M[f].y, 1.75);
    return this.fitCam(w || 1000, h || 700);
  }
  nearCam(x, y, by) { const w = this.state.w || 1000, h = this.state.h || 700, k = this.fitCam(w, h).k * by; return { k, x: w / 2 - x * k, y: h / 2 + 12 - y * k }; }
  zoom(by, px, py) { const c = this.cam(), f = this.fitCam(this.state.w, this.state.h).k, k = Math.max(f * 0.5, Math.min(f * 5, c.k * by)), x = px ?? this.state.w / 2, y = py ?? this.state.h / 2; this.setState({ cam: { k, x: x - (x - c.x) * (k / c.k), y: y - (y - c.y) * (k / c.k) }, look: null, menu: null }); }
  open(id) { this.setState((s) => (s.sel === id ? { menu: null } : { sel: id, back: s.sel ? [...s.back, s.sel].slice(-9) : s.back, menu: null, query: '', src: false, note: '' })); }
  begin(speed) { clearInterval(this.timer); this.timer = setInterval(() => this.setState((s) => { const T = Math.min(this.now, s.T + 0.2 * s.speed); if (T >= this.now) clearInterval(this.timer); return { T, live: T >= this.now, play: T < this.now }; }), 200); }
  jump(t, id) { clearInterval(this.timer); this.setState((s) => ({ T: t, live: t >= this.now, play: false, ...(id ? { sel: id, back: s.sel && s.sel !== id ? [...s.back, s.sel] : s.back } : {}) })); }

  renderVals() {
    const END = this.now, S = this.state, L = (a, e) => this.L(a, e), lang = this.props.lang ?? 'ar', ar = lang !== 'en', W = this.world(), T = S.T, scene = this.props.scene ?? 'normal';
    const set = (o) => () => this.setState(o), color = (m) => (W.M[m] ? W.M[m].c : m === 'app' ? 'var(--gold)' : 'var(--ink)'), who = (m) => (W.M[m] ? W.M[m].name : L('بطريق', 'Batriq'));
    const get = (id) => W.N.find((n) => n.id === id) || Object.values(W.M).flatMap((m) => m.dots).find((d) => d.id === id);
    const cam = this.cam(), scr = (x, y) => [x * cam.k + cam.x, y * cam.k + cam.y], ratio = cam.k / this.fitCam(S.w || 1000, S.h || 700).k;
    const stand = (n) => { if (n.id === 'card') return T >= 310 && !(S.fixed && T >= S.fixed) ? 'stuck' : 'work'; if (n.id === 'ptest') return T >= 262 ? 'bad' : 'wait'; if (n.id === 'pay') return S.useful ? 'ok' : 'ask'; return n.s; };
    const words = { ok: L('تم وتحقق', 'Done and checked'), work: L('يشتغلون عليه', 'Being worked on'), stuck: L('متعثر', 'Stuck'), bad: L('فشل', 'Failed'), wait: L('ينتظر دوره', 'Waiting its turn'), ask: L('ينتظر قرارك', 'Waits for you') };
    const sign = { ok: I.ok, work: I.clock, stuck: I.bang, bad: I.x, wait: I.clock, ask: I.bang }, signC = { ok: 'var(--good)', work: 'var(--soft)', stuck: 'var(--bad)', bad: 'var(--bad)', wait: 'var(--soft)', ask: 'var(--warn)' };
    const kindName = { file: L('ملف', 'File'), skill: L('مهارة', 'Skill'), check: L('اختبار', 'Test'), gold: L('قرار', 'Decision'), msg: L('رسالة', 'Message'), turn: L('محاولة', 'Try'), group: L('مجموعة مهام', 'Task group') };
    const only = { skills: ['skill'], files: ['file'], memory: ['gold'], models: [], performance: ['turn', 'file'] }[S.mode];
    const shown = (k) => !S.off[k], lit = (k) => !only || only.includes(k) || k === 'group';

    // the camera, and what is drawn
    const alive = (n) => n.t <= T;
    const o = {}; for (const k of ['msg', 'turn', 'file', 'check']) o[k] = lit(k) ? 0.95 : 0.22;
    const seen = scene === 'empty' ? 0 : Math.min(40, Math.round((T / END) * 40));

    // what truly went from one to another
    const ghost = !S.live && Object.entries(W.V).find(([, v]) => T >= v.t && T - v.t < 12), pickV = W.V[S.sel], showV = pickV && pickV.t <= T ? pickV : ghost ? ghost[1] : S.sel === 'schema' && W.V.mv1 && T >= 161 ? W.V.mv1 : null;
    this.showing = showV; this.goal = cam; if (!this.eye || !this.state.moving || this.props.still === true) this.eye = cam; this.dark = (this.props.theme ?? 'dark') === 'dark'; this.placed = {};
    const stuck = !!W.V.mv1 && T >= 310 && !(S.fixed && T >= S.fixed), lone = S.lone && this.lone(W, S.sel);
    this.look = { alive, shown, o, showV, stuck, rays: scene === 'one' || scene === 'empty' ? 0 : seen, op: (k) => (lone && !lone.includes(k) ? 0.18 : 1), tell: (n) => [n.name, `${who(n.m)} · ${clock(n.t)}`, n.icon ? words[stand(n)] : n.ok > T ? L('لسه ما تحقق', 'Not proven yet') : L('مرتبط بـ ' + n.ln.length, n.ln.length + ' links')] };

    // how a member stands says what it is at
    const pose = (k) => (scene === 'offline' ? 'sleep' : showV && showV.from === k ? 'give' : showV && showV.to === k ? 'take' : k === 'gemini' && stuck ? 'wait' : k === 'chatgpt' && S.sel === 'ptest' ? 'worry' : 'work');

    // names never lie over each other: the picked one first, then what needs him, then the rest
    const boxes = []; const free = (x, y, w, h) => !boxes.some((b) => Math.abs(b[0] - x) < (b[2] + w) / 2 && Math.abs(b[1] - y) < (b[3] + h) / 2);
    const plates = W.ids.map((k) => { const m = W.M[k], [x, y] = scr(m.px, m.py), size = Math.round(Math.max(48, Math.min(96, 78 * Math.sqrt(ratio * Math.min(1, cam.k / 0.55))))); this.placed['@' + k] = [x, y]; boxes.push([x, y, Math.max(m.name.length * 11, m.doing.length * 6.6) + 26, size + 68]); return { name: m.name, doing: m.doing, id: '@' + k, x, y, size, pose: '#' + (m.team ? 'batriq-idle' : k + '-' + pose(k)), sway: S.moving && S.live && scene !== 'offline' && !(k === 'gemini' && stuck) ? 'sway' : '', go: () => this.open('@' + k), near: () => this.setState({ cam: this.nearCam(m.x, m.y, 1.75) }), menu: (e) => this.showMenu(e, '@' + k) }; });
    const [hx, hy] = scr(HUB.x, HUB.y + 18); if (scene !== 'one') boxes.push([hx, hy, 104, 124]);
    const hub = { pose: '#batriq-' + (showV ? 'give' : scene === 'offline' ? 'wait' : 'idle'), x: scene === 'one' || scene === 'empty' ? -900 : hx, y: hy, go: () => this.setState({ sel: '', mode: 'overview' }) };
    const rank = (n) => (n.id === S.sel || (showV && showV.node === n.id) ? 9 : ['stuck', 'ask', 'bad'].includes(stand(n)) ? 7 : lit(n.kind) ? 5 : 2);
    const chips = [], add = (n, small) => {
      const [x0, y0] = scr(n.c.px + n.ox, n.c.py + n.oy); let x = x0, y = y0; const must = rank(n) >= 7; if (!must && cam.k < 0.52) small = true; if (x < 30 || y < 62 || x > (S.w || 1000) - 30 || y > (S.h || 700) - 50) return;
      const s = stand(n), text = n.name.length > 26 ? n.name.slice(0, 11) + '…' + n.name.slice(-12) : n.name, w = text.length * (small ? 6.6 : 7.1) + (small ? 34 : 58); if (!free(x, y, w, small ? 26 : 34)) {
        if (!must) return; let near = 1e9; for (let a = 0; a < 16; a++) for (const q of [30, 46, 64, 86, 112]) { const u = x0 + Math.cos(a * 0.3927) * q * 1.6, v = y0 + Math.sin(a * 0.3927) * q; if (q < near && u > w / 2 + 6 && u < (S.w || 1000) - w / 2 - 6 && v > 66 && v < (S.h || 700) - 60 && free(u, v, w, 34)) { near = q; x = u; y = v; } }
      }
      boxes.push([x, y, w, small ? 26 : 34]);
      const c = n.kind === 'skill' ? 'var(--skill)' : n.kind === 'gold' ? 'var(--gold)' : color(n.m);
      this.placed[n.id] = [x0, y0]; n.off = [x - x0, y - y0]; chips.push({ id: n.id, x, y, c, text, tip: n.name + ' · ' + words[s], icon: I[n.icon || n.kind], mark: small ? '' : sign[s], mc: signC[s], state: words[s], cls: 'n' + (n.id === S.sel ? ' pick' : '') + (rank(n) < 3 ? ' dim' : '') + (small ? ' small' : '') + (['stuck', 'bad'].includes(s) ? ' bad' : ''), go: () => this.open(n.id), near: () => this.setState({ cam: this.nearCam(n.x, n.y, 2.4) }), menu: (e) => this.showMenu(e, n.id) });
    };
    if (ratio > 0.72) for (const n of W.N.filter((n) => alive(n) && shown(n.kind)).sort((a, b) => rank(b) - rank(a))) add(n);
    if (ratio > 1.5) { let left = 46; for (const m of Object.values(W.M)) for (const d of m.dots) { if (left && alive(d) && shown(d.kind) && (d.kind === 'file' || ratio > 2.2)) { const was = chips.length; add(d, true); left -= chips.length - was; } } }
    const pickDot = S.sel && !W.N.some((n) => n.id === S.sel) && get(S.sel); if (pickDot && !chips.some((c) => c.id === S.sel)) add(pickDot, true);

    const fresh = Object.values(W.M).reduce((a, m) => a + m.dots.filter((d) => d.t > Math.max(T, 380)).length, 0);
    const all = [...W.N, ...Object.values(W.M).flatMap((m) => m.dots)].filter(alive), many = scene === 'huge' ? '10,240' : String(all.length + (scene === 'empty' ? 0 : seen));
    const kinds = [['file', L('ملفات', 'Files')], ['skill', L('مهارات', 'Skills')], ['check', L('اختبارات', 'Tests')], ['gold', L('قرارات', 'Decisions')], ['msg', L('رسائل', 'Messages')], ['turn', L('محاولات', 'Tries')]].map(([k, text]) => ({ text, icon: I[k], c: k === 'skill' ? 'var(--skill)' : k === 'gold' ? 'var(--gold)' : 'var(--ink)', count: scene === 'huge' ? '' : all.filter((n) => n.kind === k).length, on: shown(k), cls: 'line' + (shown(k) ? '' : ' soft'), go: () => this.setState((s) => ({ off: { ...s.off, [k]: !s.off[k] } })) }));
    if (scene === 'empty') kinds.length = 0;
    const modes = [['overview', 'نظرة عامة', 'Overview'], ['live', 'مباشر', 'Live'], ['models', 'النماذج', 'Models'], ['skills', 'المهارات', 'Skills'], ['files', 'الملفات', 'Files'], ['memory', 'الذاكرة', 'Memory'], ['performance', 'الأداء', 'Performance']].map(([id, a, e]) => ({ text: L(a, e), on: S.mode === id, cls: S.mode === id ? 'on' : '', go: () => this.setState({ mode: id, sel: '', back: [], menu: null }) }));
    const found = S.query.trim() ? [...W.N, ...Object.values(W.M).flatMap((m) => m.dots.filter((d) => d.kind === 'file'))].filter((n) => alive(n) && n.name.toLowerCase().includes(S.query.trim().toLowerCase())).slice(0, 6).map((n) => ({ text: n.name, sub: who(n.m), go: () => { this.open(n.id); this.setState({ cam: this.nearCam(n.x, n.y, 1.9), list: false }); } })) : [];

    const narrow = S.ww < 1120, p = this.panel({ S, L, W, T, get, who, color, stand, words, sign, signC, kindName, scene, all, many });
    const caption = [...W.E].reverse().find((e) => e.t <= T);
    const talk = [
      ['user', '0:00', L('أبي متجر للنخلة فيه طلب واستلام من الفرع.', 'I want a shop for Al Nakhla with orders and branch pickup.'), ''],
      ['claude', '1:00', L('كتبت schema.sql. فيه المنتجات والطلبات والفروع.', 'I wrote schema.sql: products, orders and branches.'), 'schema'],
      ['app', '2:41', L('أرسلت schema.sql إلى ChatGPT، واستلمه.', 'I sent schema.sql to ChatGPT, and it was taken in.'), 'mv1'],
      ['user', '3:25', L('خل Gemini يستخدم التصميم العربي.', 'Have Gemini use Arabic design.'), 'arabic'],
      ['gemini', '5:10', L('متوقف على بطاقة المنتج. أحتاج عقد الطلبات.', 'I am stuck on the product card. I need the order contract.'), 'card'],
      ...S.said.map((t) => ['user', '6:20', t, 'card'])
    ].map(([m, at, text, id]) => ({ who: m === 'user' ? L('أنت', 'You') : who(m), at, text, c: m === 'user' ? 'var(--ink)' : m === 'app' ? 'var(--soft)' : color(m), cls: id && id === S.sel ? 'on' : '', go: () => id && this.open(id) }));

    const busy = scene === 'huge' || scene === 'empty' ? [] : W.ids.map((k, i) => { const n = 90, q = Array(n).fill(0); for (const d of W.M[k].dots) if (d.t <= END) q[Math.min(n - 1, Math.floor((d.t / END) * n))]++; const top = Math.max(4, ...q); return { c: color(k), top: i * 5.6 + 'px', name: who(k), d: q.map((v, j) => (v ? `M${j * 10} ${(10 - (v / top) * 9 - 1).toFixed(1)}h8V10h-8z` : '')).join('') || 'M0 0' }; });
    const x = {
      project: scene === 'long' ? L('متجر النخلة للقهوة المختصة والتمور والهدايا، فرع العليا', 'Al Nakhla speciality coffee, dates and gifts, Olaya branch') : scene === 'empty' ? L('مشروع جديد', 'New project') : L('متجر النخلة', 'Al Nakhla shop'),
      standing: scene === 'empty' ? L('ما بدأ شيء', 'Nothing has begun') : !S.live ? L('تشاهد التسجيل', 'Watching the recording') : scene === 'one' ? L('Claude يشتغل', 'Claude is working') : S.fixed ? L('يشتغلون', 'Working') : L('يشتغلون، وواحد متعثر', 'Working, one is stuck'),
      views: L('صفحات المشروع', 'Project pages'), chat: L('الشات', 'Chat'), modes: L('طريقة العرض', 'View'), find: L('ابحث في الشبكة', 'Search the network'), nothing: L('ما لقينا شيئاً بهذا الاسم.', 'Nothing by that name.'), map: L('خريطة', 'Map'), list: L('قائمة', 'List'), mapName: L('خريطة الشبكة. الأسهم تحرّك، وزائد وناقص للتكبير', 'Network map. Arrows move it, plus and minus zoom'), batriq: L('بطريق', 'Batriq'), kinds: L('الأنواع الظاهرة', 'Kinds shown'), fit: L('اعرض الكل', 'Show all'), tidy: L('رجّع الترتيب', 'Undo my layout'), follow: L('تابع الحدث', 'Follow the work'), in: L('كبّر', 'Zoom in'), out: L('صغّر', 'Zoom out'), back: L('رجوع', 'Back'), close: L('أغلق', 'Close'), to: L('إلى', 'to'), write: L('اكتب لهم وهم يشتغلون', 'Write to them while they work'), steer: L('وجّههم', 'Tell them'), speed: L('السرعة', 'Speed'), time: L('الوقت في التسجيل', 'Time in the recording'), firstStall: L('أول تعثر', 'First stall'),
      count: scene === 'empty' ? '' : scene === 'huge' ? L('10,240 شيئاً مسجلاً، مجمّعة حسب المهمة. قرّب لتشوف الأسماء', '10,240 recorded items, grouped by task. Zoom in for names') : L(`${many} شيئاً مسجلاً حتى ${clock(T)} · الرمادي لسه ما تحقق · بيانات تجريبية`, `${many} recorded items up to ${clock(T)} · grey is not proven yet · sample data`),
      emptyTitle: L('الشبكة تبدأ مع أول مهمة', 'The network starts with the first task'), emptyText: L('كل شيء يكتبونه أو يرسلونه لبعض يظهر هنا أول ما يصير.', 'Everything they write or send each other appears here as it happens.'), emptyDo: L('اكتب المهمة', 'Write the task'),
      cName: L('الاسم', 'Name'), cKind: L('النوع', 'Kind'), cWho: L('عند مين', 'Whose'), cState: L('الحالة', 'State'), cAt: L('الوقت', 'Time')
    };
    const m = S.menu, menuItems = m ? this.items(m.id, { L, W, S, get, stand }) : [];
    return {
      theme: this.props.theme ?? 'dark', dir: ar ? 'rtl' : 'ltr', lightsOrder: ar ? 0 : 9, x, p, o, hub, plates, skyRef: this.skyRef, netRef: this.netRef, moving: S.moving, motionName: S.moving ? L('أوقف الحركة', 'Stop motion') : L('شغّل الحركة', 'Start motion'), motionIcon: S.moving ? 'M4 8c3-4 5 4 8 0s5 4 8 0M4 16c3-4 5 4 8 0s5 4 8 0' : 'M4 8h16M4 16h16', flipMotion: () => { this.packs = []; this.rings = []; this.setState({ moving: !S.moving }); }, busy, names: chips, kinds, modes, talk, found,
      tabs: [['المجلس', 'Council'], ['المحرر', 'Editor'], ['الاستوديو', 'Studio'], ['الشبكة', 'Network']].map(([a, e], i) => ({ text: L(a, e), on: i === 3, cls: i === 3 ? 'on' : '' })),
      moved: !!S.cam || !!S.look, fit: set({ cam: null, look: null }), arranged: !!this.arranged, tidy: () => this.tidy(), isLive: S.mode === 'live' && W.ids.length > 1, follows: !!S.look, followCls: 'line' + (S.look ? ' on' : ''), follow: () => { this.stay = 0; this.setState((s) => ({ look: s.look ? null : this.busy || W.ids[0], cam: null })); }, zoomIn: () => this.zoom(1.35), zoomOut: () => this.zoom(1 / 1.35),
      wide: S.ww > 1150, chat: S.chat, chatCls: 'line' + (S.chat ? ' on' : ''), toggleChat: () => this.setState((s) => ({ chat: !s.chat })), draft: S.draft, onDraft: (e) => this.setState({ draft: e.target.value }), noDraft: !S.draft.trim(), say: () => this.setState((s) => ({ said: [...s.said, s.draft.trim()], draft: '' })),
      isMap: !S.list, isList: S.list, mapCls: S.list ? '' : 'on', listCls: S.list ? 'on' : '', toMap: set({ list: false }), toList: set({ list: true, menu: null }), empty: scene === 'empty',
      rows: W.N.filter((n) => alive(n) && shown(n.kind) && lit(n.kind)).sort((a, b) => rank(b) - rank(a) || a.t - b.t).map((n) => ({ name: n.name, kind: kindName[n.kind], who: who(n.m), c: color(n.m), state: words[stand(n)], at: clock(n.t), cls: n.id === S.sel ? 'on' : '', go: () => this.open(n.id) })),
      query: S.query, onFind: (e) => this.setState({ query: e.target.value }), onFindKey: (e) => { if (e.key === 'Enter' && found[0]) found[0].go(); if (e.key === 'Escape') this.setState({ query: '' }); }, hasFound: !!S.query.trim(), noFound: !found.length,
      banner: scene === 'offline' ? L('ما فيه اتصال. اللي تشوفه محفوظ على جهازك، وآخر خبر مؤكد وصل 6:20.', 'You are offline. This is what your computer has kept; the last confirmed news came at 6:20.') : '',
      mapRef: this.mapRef, down: (e) => this.down(e), move: (e) => this.move(e), up: (e) => this.up(e), leave: () => this.leave(),
      wheel: (e) => { const r = this.map.getBoundingClientRect(), z = r.width / this.map.clientWidth || 1; this.zoom(Math.exp(-e.deltaY * 0.0014), (e.clientX - r.left) / z, (e.clientY - r.top) / z); }, twice: (e) => { if (!e.target.closest('button')) this.zoom(1.6); },
      key: (e) => { const c = this.cam(), by = { ArrowLeft: [60, 0], ArrowRight: [-60, 0], ArrowUp: [0, 60], ArrowDown: [0, -60] }[e.key]; if (by) this.setState({ cam: { ...c, x: c.x + by[0], y: c.y + by[1] } }); else if (e.key === '+' || e.key === '=') this.zoom(1.3); else if (e.key === '-') this.zoom(1 / 1.3); else if (e.key === '0') this.setState({ cam: null }); else if (e.key === 'Escape') this.setState({ menu: null, sel: '' }); },
      menu: !!m, menuX: m ? m.x : 0, menuY: m ? m.y : 0, menuItems,
      hasPanel: !(narrow && !S.sel && S.shut !== false) && !S.closed || !!S.sel, panelPlace: narrow ? 'position: absolute; z-index: 7; top: 0; bottom: 0; inset-inline-end: 0; box-shadow: 0 0 40px #0008' : 'position: relative', shut: () => this.setState({ sel: '', back: [], closed: !S.sel }), canBack: S.back.length > 0, back: () => this.setState((s) => ({ sel: s.back[s.back.length - 1], back: s.back.slice(0, -1), src: false })), arrow: ar ? 'M20 12H5M11 6l-6 6 6 6' : I.move,
      note: S.note, onNote: (e) => this.setState({ note: e.target.value }),
      end: END, T: Math.round(T), done: (T / END) * 100 + '%', clock: `${clock(T)} / ${clock(END)}`, caption: caption ? `${clock(caption.t)} · ${caption.text}` : '', marks: W.E.map((e) => ({ at: (e.t / END) * 100 + '%', text: `${clock(e.t)} · ${e.text}`, c: e.kind === 'bad' ? 'var(--bad)' : e.kind === 'skill' ? 'var(--skill)' : color(e.m), icon: e.kind === 'bad' ? 'M12 3l10 18H2z' : e.kind === 'gold' ? I.gold : e.kind === 'move' ? 'M3 8h10V3l9 9-9 9v-5H3z' : I.turn, go: () => this.jump(e.t, e.id) })),
      scrub: (e) => this.jump(Number(e.target.value)), play: () => { if (S.play || S.live) { clearInterval(this.timer); this.setState({ play: false, live: false }); } else { this.setState({ play: true }); this.begin(); } }, playIcon: S.play || S.live ? I.pause : I.play, playName: S.play || S.live ? L('أوقف العرض', 'Pause the recording') : L('شغّل التسجيل', 'Play the recording'), faster: () => this.setState({ speed: { 1: 5, 5: 20, 20: 1 }[S.speed] }), speedText: S.speed + '×', toStall: () => W.V.mv1 && this.jump(310, 'card'), toLive: () => this.jump(this.now),
      liveCls: 'line' + (S.live ? ' on' : ''), liveC: scene === 'offline' ? 'var(--warn)' : S.live ? 'var(--good)' : 'var(--soft)', liveText: scene === 'offline' ? L('بدون اتصال', 'Offline') : S.live ? L('مباشر', 'Live') : L('ارجع للمباشر', 'Back to live') + (fresh ? ' · ' + L(fresh + ' جديد', fresh + ' new') : '')
    };
  }
  lone(W, sel) { const v = W.V[sel]; if (v) return [v.from, v.to]; const n = W.N.find((n) => n.id === sel); if (n) return n.id === 'card' ? ['gemini', 'chatgpt'] : n.id === 'schema' ? W.ids : [n.m]; return sel && sel[0] === '@' ? [sel.slice(1)] : null; }
  showMenu(e, id) { e.preventDefault(); e.stopPropagation(); const r = this.map.getBoundingClientRect(), z = r.width / this.map.clientWidth || 1; this.setState({ menu: { id, x: Math.min((e.clientX - r.left) / z, this.state.w - 225), y: Math.min((e.clientY - r.top) / z, this.state.h - 230) } }); }
  items(id, { L, W, S, get, stand }) {
    const n = get(id), hide = { menu: null }, row = (text, go, off, why) => ({ text, go: () => { this.setState(hide); if (go) go(); }, off: !!off, why: why || '' });
    const l = [row(L('التفاصيل', 'Details'), () => this.open(id))];
    if (id[0] === '@') l.push(row(L('وجّهه', 'Tell it something'), () => this.setState({ chat: true, draft: W.M[id.slice(1)].name + L('، ', ', ') })), row(L('صلاحياته', 'What it may do'), () => this.open(id)), row(L('أوقفه', 'Stop it'), null, false));
    if (n && n.kind === 'file') l.push(row(L('افتحه في المحرر', 'Open in the editor')), row(L('سجل انتقاله', 'Where it went'), () => this.open(id)), row(L('انسخ مساره', 'Copy its path')));
    if (n && n.kind === 'skill') l.push(row(L('بدّل المهارة', 'Use another skill')), row(L('أوقفها لهذه المهمة', 'Turn it off for this task')), row(L('أبقها لهذه المهمة', 'Keep it for this task')));
    if (n && stand(n) === 'stuck') l.push(row(L('جرّبوها مرة ثانية', 'Try again'), () => this.setState({ fixed: this.now })), row(L('سلّمها لـ Gemini', 'Give it to Gemini'), null, true, L('هي عنده الآن', 'It has it now')));
    l.push(row(S.lone ? L('أظهر البقية', 'Show the others') : L('اعزل مساره', 'Show only its path'), () => this.setState((s) => ({ lone: !s.lone, sel: id }))));
    return l;
  }

  panel({ S, L, W, T, get, who, color, stand, words, sign, signC, kindName, scene, all, many }) {
    const P = (o) => ({ kind: '', title: '', route: false, state: '', stateC: '', stateI: '', text: '', facts: [], parts: [], ask: '', hint: '', acts: [], foot: '', ...o });
    const act = (text, go, main, off, why) => ({ text, go: go || (() => {}), cls: main ? 'main' : 'line', off: !!off, why: why || '' });
    const it = (text, sub, icon, c, id, bar) => ({ text, sub: sub || '', icon: I[icon] || icon, c: c || 'var(--soft)', go: () => id && this.open(id), cls: id && id === S.sel ? 'on' : '', bar: bar || '' });
    const f = (k, v) => ({ k, v }), st = (s) => ({ state: words[s], stateC: signC[s], stateI: sign[s] }), unknown = L('غير معروف', 'Not known'), sel = S.sel;
    const replay = act(L('أعد مشاهدة اللحظة', 'Watch that moment'), () => this.jump(Math.max(0, 300), 'card'));
    if (scene === 'empty') return P({ kind: L('نظرة عامة', 'Overview'), title: L('ما فيه شيء بعد', 'Nothing yet'), text: L('الفريق جاهز: Claude وChatGPT وGemini. اكتب المهمة وتشوفهم يشتغلون هنا.', 'The team is ready: Claude, ChatGPT and Gemini. Write the task and watch them work here.') });
    const v = W.V[sel];
    if (v) return P({ kind: v.hand ? L('نقل مهمة', 'Handover') : L('نقل ملف', 'Transfer'), title: v.name, route: true, from: who(v.from), fromC: color(v.from), to: who(v.to), toC: color(v.to), state: v.hand ? L('استلمها وكمّل', 'Taken over, and it went on') : L('وصل واستلمه', 'Arrived and taken in'), stateC: signC.ok, stateI: I.ok,
      text: v.hand ? L('انتهت حصة ChatGPT في نص الشغل. Claude يقدر يكتب هنا، فأخذ المهمة.', 'ChatGPT ran out of usage midway. Claude may write here, so it took the task.') : sel === 'mv1' ? L('ChatGPT يحتاج الجداول عشان يكتب الدفع.', 'ChatGPT needs the tables to write the payment.') : L('Gemini يحتاج أسماء الحقول فقط، فما انرسل الملف كله.', 'Gemini only needs the field names, so the whole file was not sent.'),
      facts: [f(L('الإصدار', 'Version'), v.ver), f(L('الحجم', 'Size'), scene === 'long' ? unknown : v.size), f(L('الوقت', 'Time'), clock(v.t)), f(L('وش انرسل', 'What was sent'), v.hand ? L('الهدف والمنجز والاختبارات', 'Goal, work so far, tests') : sel === 'mv1' ? L('الملف كامل', 'The whole file') : L('ملخص الحقول', 'A summary of fields'))],
      parts: v.hand ? [{ title: L('خطوات النقل', 'Steps'), items: [it(L('تجهّزت', 'Prepared'), '4:48', 'ok', 'var(--good)'), it(L('انرسلت', 'Sent'), '4:49', 'ok', 'var(--good)'), it(L('قبلها Claude', 'Claude accepted'), '4:50', 'ok', 'var(--good)')] }] : [{ title: L('المهارات', 'Skills'), items: [it(L('قواعد البيانات', 'Databases'), L('استخدمها Claude', 'Used by Claude'), 'skill', 'var(--skill)', 'sql')] }],
      acts: [act(L('افتح الملف', 'Open the file'), null, true), act(L('شوف اللحظة', 'Watch it'), () => this.jump(v.t, sel))], foot: v.hand ? L('مفاتيح ChatGPT وجلسته ما انتقلت.', "ChatGPT's keys and session were not passed on.") : L('الاستلام مؤكد. ما نقدر نؤكد إنه قرأه كله.', 'It was received. We cannot confirm that all of it was read.') });
    if (sel && sel[0] === '@' && W.M[sel.slice(1)]) {
      const k = sel.slice(1), m = W.M[k];
      if (m.team) return P({ kind: L('فريق', 'Team'), title: m.name, text: m.doing, acts: [act(L('افتح الفريق', 'Open the team'), () => this.setState({ cam: this.nearCam(m.x, m.y, 1.75) }), true)] });
      const may = (a, e, how) => it(L(a, e), { y: L('مسموح في هذا المشروع', 'Allowed in this project'), a: L('يسألك كل مرة', 'Asks you each time'), n: L('برنامجه ما يدعمه', 'Its program cannot') }[how], { y: 'ok', a: 'bang', n: 'x' }[how], { y: 'var(--good)', a: 'var(--warn)', n: 'var(--soft)' }[how]);
      return P({ kind: L('عضو', 'Member'), title: m.name, state: scene === 'offline' ? L('ما نعرف حالته الآن', 'Its state is not known now') : m.doing, stateC: k === 'gemini' && !S.fixed && scene !== 'one' ? 'var(--bad)' : 'var(--soft)', stateI: I.clock, facts: [f(L('الشركة', 'Provider'), m.maker), f(L('النموذج', 'Model'), m.model), f(L('البرنامج', 'Program'), m.tool), f(L('الباقي من حصته', 'Usage left'), scene === 'offline' ? unknown : m.left)],
        parts: [{ title: L('وش عنده', 'What it has'), items: m.own.filter((n) => n.t <= T).slice(0, 4).map((n) => it(n.name, words[stand(n)], n.icon, n.kind === 'skill' ? 'var(--skill)' : m.c, n.id)) }, { title: L('وش يقدر يسوي', 'What it may do'), items: [may('يقرأ ويكتب ملفات المشروع', 'Read and write project files', 'y'), may('يشغّل الاختبارات', 'Run tests', 'y'), may('يتصل بالإنترنت', 'Use the internet', 'a'), may('يحذف ملفات', 'Delete files', 'a'), may('ينشر', 'Publish', k === 'gemini' ? 'n' : 'a')] }],
        acts: [act(L('وجّهه', 'Tell it something'), () => this.setState({ chat: true, draft: m.name + L('، ', ', ') }), true), act(L('أوقفه', 'Stop it'))] });
    }
    const n = sel && get(sel);
    if (n && n.kind === 'skill') { const ara = n.id === 'arabic'; return P({ kind: kindName.skill, title: n.name, state: L('شغّالة، والنتيجة مقبولة', 'In use, and the result was accepted'), stateC: signC.ok, stateI: I.ok, text: ara ? L('اتجاه الصفحة والخط والأرقام للمواقع العربية.', 'Direction, type and numbers for Arabic sites.') : n.id === 'sql' ? L('جداول وعلاقات وفهارس بدون تكرار.', 'Tables, relations and indexes without repetition.') : L('رحلة الشراء من أول ضغطة لين الدفع.', 'The buying journey, from first press to payment.'),
      facts: [f(L('مين يستخدمها', 'Used by'), who(n.m)), f(L('مين اختارها', 'Chosen by'), ara ? L('أنت، 3:25', 'You, 3:25') : who(n.m)), f(L('الإصدار', 'Version'), n.ver), f(L('الإذن', 'Permission'), L('ما تطلب شيئاً', 'Needs none'))],
      parts: [{ title: L('وش صار فيها', 'What happened'), items: [it(L('اقتُرحت', 'Suggested'), clock(Math.max(0, n.t - 8)), 'ok', 'var(--good)'), it(L('تحمّلت تعليماتها', 'Its instructions were loaded'), clock(n.t), 'ok', 'var(--good)'), it(L('طلع منها', 'What came of it'), ara ? 'theme.css، index.html' : n.id === 'sql' ? 'schema.sql' : 'checkout.mjs', 'file', color(n.m), ara ? 'theme' : n.id === 'sql' ? 'schema' : 'checkout')] }, ...(S.src ? [{ title: L('المصدر', 'Source'), items: [it(ara ? 'arabic-rtl-design' : n.id, L('مكتبة بطريق، رخصة MIT. فحصناها، وما فيها أوامر مخفية.', 'Batriq library, MIT licence. Checked: no hidden orders in it.'), 'out', 'var(--skill)')] }] : [])],
      acts: [act(S.src ? L('أخفِ المصدر', 'Hide the source') : L('المصدر', 'Source'), () => this.setState({ src: !S.src }), !S.src), act(L('بدّلها', 'Use another')), act(L('أوقفها', 'Turn it off'))], foot: L('لو بدّلتها يتأثر ملفان فقط، والباقي ما ينعاد.', 'Changing it touches two files. The rest is not done again.') }); }
    if (n && stand(n) === 'stuck' && n.kind !== 'group') return P({ kind: L('مهمة متعثرة', 'Stuck task'), title: n.name, ...st('stuck'), text: L('Gemini ينتظر عقد الطلبات من ChatGPT منذ ' + clock(T - 310) + '.', 'Gemini has waited ' + clock(T - 310) + ' for the order contract from ChatGPT.'), facts: [f(L('عند', 'With'), who(n.m)), f(L('المحاولات', 'Tries'), '1'), f(L('توقف بسببه', 'Also held up'), L('مهمتان', '2 tasks'))],
      parts: [{ title: L('ينتظر', 'Waits for'), items: [it(W.N.find((q) => q.id === 'contract').name, L('ChatGPT يكتب الإصدار v2', 'ChatGPT is writing v2'), 'file', 'var(--chatgpt)', 'contract')] }], ask: L('قل لهم وش يسوون', 'Tell them what to do'), hint: L('مثال: كمّل بالإصدار الأول وعدّل بعدين', 'Example: go on with v1 and adjust later'),
      acts: [act(S.note.trim() ? L('وجّههم وكمّلوا', 'Tell them and go on') : L('جرّبوها مرة ثانية', 'Try again'), () => this.setState((s) => ({ fixed: this.now, said: s.note.trim() ? [...s.said, s.note.trim()] : s.said, note: '' })), true), act(L('خلّ Claude يسويها', 'Give it to Claude'), () => this.setState({ fixed: this.now }))] });
    if (n && n.id === 'ptest') return P({ kind: kindName.check, title: n.name, ...st('bad'), text: L('المجموع ما يحسب التوصيل لما تختار الاستلام من الفرع.', 'The total still adds delivery when branch pickup is chosen.'), facts: [f(L('شغّله', 'Run by'), L('بطريق، على نسخة مؤقتة', 'Batriq, on a temporary copy')), f(L('الوقت', 'Time'), clock(n.t)), f(L('يصلحه', 'Being fixed by'), 'ChatGPT')], parts: [{ title: L('الملف المتأثر', 'File concerned'), items: [it('checkout.mjs', L('السطر 48', 'Line 48'), 'file', 'var(--chatgpt)', 'checkout')] }], acts: [act(L('افتح السطر', 'Open the line'), null, true), act(L('شوف اللحظة', 'Watch it'), () => this.jump(262, 'ptest'))] });
    if (n && n.id === 'pay') return P({ kind: kindName.gold, title: L('كيف يدفع العميل؟', 'How does the customer pay?'), ...(S.useful ? { state: L('اخترت الدفع عند الاستلام', 'You chose pay on pickup'), stateC: signC.ok, stateI: I.ok } : st('ask')), text: L('ChatGPT يكمل بقية الصفحة لين ترد. البوابة تحتاج حساباً باسمك.', 'ChatGPT goes on with the rest until you answer. A gateway needs an account in your name.'), acts: [act(L('عند الاستلام', 'On pickup'), () => this.setState({ useful: true }), true, S.useful), act(L('بوابة دفع', 'A gateway'), null, false, S.useful)], foot: L('اختيارك ما يعطيهم إذن يدفعون أو يفتحون حساباً.', 'Your choice does not let them pay or open an account.') });
    if (n && n.kind === 'gold') return P({ kind: kindName.gold, title: n.name.replace(/^[^:]+: /, ''), state: L('معتمد', 'Approved'), stateC: signC.ok, stateI: I.ok, text: L('الطلب ينستلم من الفرع، وما فيه توصيل.', 'Orders are picked up at the branch. There is no delivery.'), facts: [f(L('مين قرره', 'Decided by'), L('أنت', 'You')), f(L('الوقت', 'Time'), clock(n.t)), f(L('يسري على', 'Applies to'), L('هذا المشروع', 'This project'))], parts: [{ title: L('مرتبط به', 'Tied to it'), items: [it('schema.sql', L('جدول الفروع', 'Branches table'), 'db', 'var(--claude)', 'schema'), it('checkout.mjs', L('خيار الاستلام', 'Pickup choice'), 'file', 'var(--chatgpt)', 'checkout')] }, { title: L('ممكن يتأثر', 'May be affected'), items: [it('orders.mjs', L('احتمال من تشابه الأسماء، مو مؤكد', 'A guess from like names, not confirmed'), 'file', 'var(--claude)', 'orders')] }], acts: [act(L('غيّر القرار', 'Change it'), null, true)] });
    if (n && n.kind === 'file' && W.N.includes(n)) {
      const went = n.id === 'schema' ? [it(L('كتبه Claude', 'Claude wrote it'), '1:00 · v1', 'file', 'var(--claude)'), it(L('راجعه ChatGPT', 'ChatGPT reviewed it'), '1:48 · v2', 'ok', 'var(--chatgpt)'), it(L('وصل ChatGPT', 'Reached ChatGPT'), '2:41 · v3', 'move', 'var(--chatgpt)', 'mv1'), it(L('وصلت حقوله Gemini', 'Its fields reached Gemini'), '2:52 · v3', 'move', 'var(--gemini)', 'mv2')] : n.id === 'auth' ? [it(L('كتبه ChatGPT', 'ChatGPT wrote it'), clock(n.t), 'file', 'var(--chatgpt)'), it(L('انتقل إلى Claude', 'Handed to Claude'), '4:50', 'move', 'var(--claude)', 'hand')] : [it(L('كتبه ', 'Written by ') + who(n.m), clock(n.t) + ' · ' + n.ver, 'file', color(n.m))];
      const need = { server: ['schema', 'orders'], orders: ['schema'], checkout: ['schema', 'contract'], card: ['contract'], index: ['theme'], contract: ['schema'] }[n.id] || [];
      return P({ kind: kindName.file, title: n.name, ...st(stand(n)), facts: [f(L('كتبه', 'Written by'), who(n.m)), f(L('الإصدار', 'Version'), n.ver), f(L('الحجم', 'Size'), scene === 'long' ? unknown : n.size)], parts: [{ title: L('سجل انتقاله', 'Where it went'), items: went }, ...(need.length ? [{ title: L('يعتمد على', 'Depends on'), items: need.map((id) => get(id)).filter(Boolean).map((q) => it(q.name, who(q.m), q.icon, color(q.m), q.id)) }] : []), ...(['schema', 'contract', 'server'].includes(n.id) && W.V.mv1 ? [{ title: L('أقرب خطأ له', 'Nearest fault'), items: [it('product-card.mjs', L('متعثر 5:10', 'Stuck at 5:10'), 'bang', 'var(--bad)', 'card')] }] : [])], acts: [act(L('افتحه في المحرر', 'Open in the editor'), null, true), ...(n.id === 'schema' || n.id === 'contract' ? [replay] : [])] });
    }
    if (n) return P({ kind: kindName[n.kind], title: n.name, ...(n.kind === 'msg' ? {} : st(stand(n))), text: n.kind === 'group' ? L('قرّب عليها تشوف عناصرها بالاسم.', 'Zoom in to see its items by name.') : '', facts: [f(L('عند', 'With'), who(n.m)), ...(n.kind === 'group' ? [] : [f(L('الوقت', 'Time'), clock(n.t)), f(L('الحجم', 'Size'), unknown)])], parts: n.to && n.to.name ? [{ title: L('مرتبط بـ', 'Tied to'), items: [it(n.to.name, kindName[n.to.kind], n.to.icon || n.to.kind, color(n.m), n.to.id)] }] : [], acts: [act(n.kind === 'group' ? L('قرّب', 'Zoom in') : L('شوفه في الشات', 'Show in the chat'), () => (n.kind === 'group' ? this.setState({ cam: this.nearCam(n.x, n.y, 2.4) }) : this.setState({ chat: true })), true)] });

    // nothing is picked: the view speaks
    const stuck = T >= 310 && !S.fixed && W.V.mv1, one = scene === 'one';
    const team = W.ids.filter((k) => !W.M[k].team);
    if (scene === 'huge') return P({ kind: L('نظرة عامة', 'Overview'), title: L('10 أعضاء، ومهمة واحدة متعثرة', '10 members, one task stuck'), facts: [f(L('العناصر', 'Items'), '10,240'), f(L('المتطلبات المؤكدة', 'Proved requirements'), L('212 من 340', '212 of 340'))], parts: [{ title: L('يحتاج نظرك', 'Needs you'), items: [it(L('الدفع', 'Payment'), L('متعثر عند ChatGPT', 'Stuck with ChatGPT'), 'bang', 'var(--bad)', 'g4')] }] });
    if (S.mode === 'live') return P({ kind: L('مباشر', 'Live'), title: stuck ? L('Gemini ينتظر ChatGPT', 'Gemini waits for ChatGPT') : L('كلهم يشتغلون', 'All of them are working'), text: stuck ? L('منذ ' + clock(T - 310) + '، على عقد الطلبات.', 'For ' + clock(T - 310) + ', for the order contract.') : '', parts: [{ title: L('آخر ما صار', 'Latest'), items: [...W.E].reverse().filter((e) => e.t <= T).slice(0, 7).map((e) => it(e.text, clock(e.t), e.kind === 'bad' ? 'bang' : e.kind, e.kind === 'bad' ? 'var(--bad)' : e.kind === 'skill' ? 'var(--skill)' : color(e.m), e.id)) }], foot: L('الخريطة ما تتحرك من نفسها إلا إذا ضغطت «تابع الحدث». إيقاف العرض ما يوقف شغلهم.', 'The map never moves by itself unless you press “Follow the work”. Pausing the view does not stop their work.') });
    if (S.mode === 'models') return P({ kind: L('النماذج', 'Models'), title: one ? L('عضو واحد', 'One member') : L('ثلاثة أعضاء', 'Three members'), parts: team.map((k) => { const m = W.M[k]; return { title: m.name, items: [it(m.maker + ' · ' + m.model, m.tool, 'people', m.c, '@' + k), it(L('الباقي من حصته ', 'Usage left ') + m.left, m.doing, 'clock', m.c, '@' + k, m.left)] }; }), foot: L('لو تغيّر النموذج، القديم يبقى باسمه في السجل.', 'If a model changes, what came before keeps its name in the record.') });
    if (S.mode === 'skills') return P({ kind: L('المهارات', 'Skills'), title: L('3 مهارات تشتغل', '3 skills in use'), parts: [{ title: L('مستخدمة', 'In use'), items: ['sql', 'ux', 'arabic'].map(get).filter(Boolean).map((q) => it(q.name, who(q.m), 'skill', 'var(--skill)', q.id)) }, { title: L('مقترحة', 'Suggested'), items: [it(L('بوابات الدفع', 'Payment gateways'), L('لـ ChatGPT، تنتظر قرار الدفع', 'For ChatGPT, after your payment choice'), 'skill', 'var(--soft)')] }, { title: L('ناقصة', 'Missing'), items: [it(L('طباعة الفاتورة', 'Receipt printing'), L('ما هي في مكتبتك. ما نركّبها إلا بموافقتك.', 'Not in your library. Nothing is installed without your yes.'), 'bang', 'var(--warn)')] }], acts: [act(L('ابحث في المكتبة', 'Search the library'), null, true)], foot: L('في مكتبتك 10,412 مهارة. نعرض هنا اللي يخص هذا المشروع فقط.', 'Your library has 10,412 skills. Only those for this project are shown.') });
    if (S.mode === 'files') return P({ kind: L('الملفات', 'Files'), title: L('9 ملفات أساسية', '9 main files'), text: L('الأبيض منها مرتبط بغيره. ابحث باسم الملف تشوف وين راح ومين يعتمد عليه.', 'Those in plain white are tied to others. Search a name to see where it went and what depends on it.'), parts: [{ title: L('آخر ما تغيّر', 'Changed last'), items: ['card', 'orders', 'theme', 'auth', 'checkout', 'server'].map(get).filter((q) => q && q.t <= T).map((q) => it(q.name, who(q.m) + ' · ' + q.ver, 'file', color(q.m), q.id)) }] });
    if (S.mode === 'memory') return P({ kind: L('الذاكرة', 'Memory'), title: L('قراران و3 معلومات', '2 decisions, 3 facts'), parts: [{ title: L('قرارات', 'Decisions'), items: ['pickup', 'pay'].map(get).filter((q) => q && q.t <= T).map((q) => it(q.name.replace(/^[^:]+: /, ''), words[stand(q)], 'gold', 'var(--gold)', q.id)) }, { title: L('معلومات', 'Facts'), items: [it(L('الأسعار بالريال وتشمل الضريبة', 'Prices are in riyals, tax included'), L('منك، 0:20', 'From you, 0:20'), 'gold', 'var(--gold)'), it(L('للمتجر فرعان', 'The shop has two branches'), 'schema.sql', 'gold', 'var(--gold)', 'schema')] }, { title: L('تتعارض', 'In conflict'), items: [it(L('الدوام إلى 11 أو إلى 12', 'Open until 11, or until 12'), L('رسالتان منك. نسألك قبل ما نعتمد.', 'Two messages of yours. We ask before using either.'), 'bang', 'var(--warn)')] }], foot: L('الذاكرة مفتوحة لهذا المشروع. تقدر تطفيها من الإعدادات.', 'Memory is on for this project. You can turn it off in the settings.') });
    if (S.mode === 'performance') return P({ kind: L('الأداء', 'Performance'), title: L('3 مهام تنتظر عقد الطلبات', '3 tasks wait for the order contract'), text: L('هذا أطول انتظار في المشروع.', 'This is the longest wait in the project.'), parts: [{ title: L('وين راح الوقت (6:20)', 'Where the time went (6:20)'), items: [it(L('الكتابة 2:50', 'Writing 2:50'), '', 'clock', 'var(--good)', '', '45%'), it(L('الخطة والنقاش 1:20', 'Plan and talk 1:20'), '', 'clock', 'var(--gemini)', '', '21%'), it(L('الانتظار 1:10', 'Waiting 1:10'), '', 'clock', 'var(--bad)', 'card', '18%'), it(L('المراجعة والتجربة 1:00', 'Review and trial 1:00'), '', 'clock', 'var(--skill)', '', '16%')] }], facts: [f(L('يشتغلون معاً', 'Working at once'), L('62% من الوقت', '62% of the time')), f(L('طلبات متكررة', 'Repeated requests'), '1'), f(L('المرسل', 'Sent'), L('86,400 حرف', '86,400 letters')), f(L('التوكنات', 'Tokens'), L('Claude فقط: 41,200', 'Claude only: 41,200')), f(L('التكلفة', 'Cost'), L('غير متاحة', 'Not available'))], acts: [act(L('افتح العقد', 'Open the contract'), () => this.open('contract'), true), act(L('شوف المتعثر', 'See what is stuck'), () => this.open('card'))] });
    return P({ kind: L('نظرة عامة', 'Overview'), title: one ? L('Claude يشتغل وحده', 'Claude works alone') : stuck ? L('يشتغلون، وواحد متعثر', 'Working, one is stuck') : L('يشتغلون بدون عوائق', 'Working, nothing in the way'), facts: [f(L('المتطلبات المؤكدة', 'Proved requirements'), L('7 من 12', '7 of 12')), f(L('العناصر المسجلة', 'Recorded items'), many)],
      parts: [...(stuck || !one ? [{ title: L('يحتاج نظرك', 'Needs you'), items: [...(stuck ? [it('product-card.mjs', L('متعثر: ينتظر عقد الطلبات', 'Stuck: waits for the order contract'), 'bang', 'var(--bad)', 'card')] : []), ...(S.useful || T < 352 ? [] : [it(L('كيف يدفع العميل؟', 'How does the customer pay?'), L('ينتظر قرارك', 'Waits for you'), 'gold', 'var(--gold)', 'pay')])] }] : []), { title: L('مين يسوي وش', 'Who does what'), items: team.map((k) => it(W.M[k].name, k === 'gemini' && S.fixed ? L('يكتب product-card.mjs', 'Writing product-card.mjs') : W.M[k].doing, 'people', W.M[k].c, '@' + k)) }], acts: stuck ? [act(L('حل التعثر', 'Clear what is stuck'), () => this.open('card'), true)] : [], foot: S.fixed ? L('رجع Gemini يشتغل على product-card.mjs.', 'Gemini is back at work on product-card.mjs.') : '' });
  }
}
