import { spawn, spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
if (args.length !== 3) {
  console.error('用法: node benchmarks/bench.mjs <rust页面URL> <c页面URL> <asm页面URL>');
  console.error('示例: node benchmarks/bench.mjs http://localhost:8080/rust/web-dist/index.html http://localhost:8080/c/web/index.html http://localhost:8080/assembly/web/index.html');
  process.exit(1);
}

function findEdge() {
  const candidates = [
    process.env.EDGE_PATH,
    'msedge',
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
  ].filter(Boolean);
  for (const candidate of candidates) {
    try {
      const r = spawnSync(candidate, ['--version'], { stdio: 'ignore' });
      if (!r.error && r.status === 0) return candidate;
    } catch {}
  }
  throw new Error('未找到 Edge；请设置环境变量 EDGE_PATH');
}

const EDGE = findEdge();
const PORT = 9400 + Math.floor(Math.random() * 400);
const PROFILE = path.join(os.tmpdir(), 'pano-bench-edge-' + Date.now());
const IMAGE = path.join(path.dirname(fileURLToPath(import.meta.url)), 'pano.jpg');
const B64 = readFileSync(IMAGE).toString('base64');
const DATA = "'data:image/jpeg;base64," + B64 + "'";

const VERSION = {
  rust: {
    url: args[0],
    ready: "!!document.querySelector('canvas')",
    load: `(async () => {
      window.__benchEval = true;
      const buf = await (await fetch(${DATA})).arrayBuffer();
      const t0 = performance.now();
      const m = await import('./panorama_viewer.js');
      m.load_from_url_bytes(new Uint8Array(buf), 'bench.jpg');
      const t1 = performance.now();
      await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
      window.__benchEval = false;
      const c = document.querySelector('canvas');
      const pixel = Array.from(c.getContext('2d').getImageData(c.width >> 1, c.height >> 1, 1, 1).data);
      return { loadMs: t1 - t0, firstFrameMs: performance.now() - t0, cw: c.width, ch: c.height, pixel };
    })()`,
  },
  c: {
    url: args[1],
    ready: "typeof ready !== 'undefined' && ready === true",
    load: `(async () => {
      const buf = await (await fetch(${DATA})).arrayBuffer();
      const t0 = performance.now();
      loadBytes(new Uint8Array(buf), 'bench.jpg');
      const t1 = performance.now();
      window.__benchEval = true;
      await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
      window.__benchEval = false;
      const c = document.getElementById('view');
      const pixel = Array.from(ctx.getImageData(c.width >> 1, c.height >> 1, 1, 1).data);
      return { loadMs: t1 - t0, firstFrameMs: performance.now() - t0, cw: c.width, ch: c.height, pixel, status: statusEl.textContent };
    })()`,
  },
  asm: {
    url: args[2],
    ready: "typeof renderFn !== 'undefined' && !!renderFn",
    load: `(async () => {
      const blob = await (await fetch(${DATA})).blob();
      const t0 = performance.now();
      await loadBlob(blob, 'bench.jpg');
      const t1 = performance.now();
      window.__benchEval = true;
      await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
      window.__benchEval = false;
      const c = document.getElementById('view');
      const pixel = Array.from(ctx.getImageData(c.width >> 1, c.height >> 1, 1, 1).data);
      return { loadMs: t1 - t0, firstFrameMs: performance.now() - t0, cw: c.width, ch: c.height, pixel, status: status.textContent };
    })()`,
  },
};

class CDP {
  constructor(ws, targetId) {
    this.ws = ws;
    this.targetId = targetId;
    this.id = 0;
    this.pending = new Map();
    this.handlers = new Map();
    ws.onmessage = (e) => {
      const msg = JSON.parse(e.data);
      if (msg.id) {
        const p = this.pending.get(msg.id);
        if (p) {
          this.pending.delete(msg.id);
          msg.error ? p.reject(new Error(JSON.stringify(msg.error))) : p.resolve(msg.result);
        }
      } else if (msg.method) {
        const hs = this.handlers.get(msg.method);
        if (hs) hs.forEach(h => h(msg.params));
      }
    };
  }
  on(method, fn) {
    if (!this.handlers.has(method)) this.handlers.set(method, []);
    this.handlers.get(method).push(fn);
  }
  send(method, params = {}) {
    return new Promise((resolve, reject) => {
      const id = ++this.id;
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async eval(expression, awaitPromise = false) {
    const r = await this.send('Runtime.evaluate', { expression, awaitPromise, returnByValue: true });
    if (r.exceptionDetails) throw new Error('JS: ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text));
    return r.result.value;
  }
  async close() {
    try { await fetch(`http://127.0.0.1:${PORT}/json/close/${this.targetId}`); } catch {}
    try { this.ws.close(); } catch {}
  }
}

const sleep = ms => new Promise(r => setTimeout(r, ms));

const edge = spawn(EDGE, [
  `--remote-debugging-port=${PORT}`, `--user-data-dir=${PROFILE}`,
  '--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-extensions',
  '--disable-background-networking', '--disable-background-timer-throttling',
  '--disable-renderer-backgrounding', '--disable-ipc-flooding-protection',
  '--window-size=2100,1300', 'about:blank',
], { stdio: 'ignore' });

async function waitEndpoint() {
  for (let i = 0; i < 100; i++) {
    try { const r = await fetch(`http://127.0.0.1:${PORT}/json/version`); if (r.ok) return; } catch {}
    await sleep(100);
  }
  throw new Error('Edge CDP 未就绪');
}

async function newPage(viewportWidth, canvasWidth) {
  const r = await fetch(`http://127.0.0.1:${PORT}/json/new?about:blank`, { method: 'PUT' });
  const t = await r.json();
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  const cdp = new CDP(ws, t.id);
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  await cdp.send('Emulation.setDeviceMetricsOverride', {
    width: viewportWidth, height: 1000, deviceScaleFactor: 1, mobile: false,
  });
  const script = `(() => {
    function inject() {
      const s = document.createElement('style');
      s.textContent = 'html,body{margin:0!important;padding:0!important;max-width:none!important}canvas{width:${canvasWidth}px!important;max-width:${canvasWidth}px!important}';
      (document.head || document.documentElement).appendChild(s);
      window.__rafData = [];
      const orig = window.requestAnimationFrame.bind(window);
      window.requestAnimationFrame = function (cb) {
        const skip = window.__benchEval === true;
        return orig(ts => {
          const t0 = performance.now();
          try { return cb(ts); }
          finally {
            if (!skip) window.__rafData.push({ n: cb.name || 'anon', ms: performance.now() - t0 });
          }
        });
      };
    }
    if (document.documentElement) inject();
    else document.addEventListener('DOMContentLoaded', inject, { once: true });
  })();`;
  await cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: script });
  return cdp;
}

function quantile(arr, q) {
  const a = [...arr].sort((x, y) => x - y);
  return a[Math.min(a.length - 1, Math.floor((a.length - 1) * q))];
}
function stats(arr) {
  if (!arr.length) return null;
  const mean = arr.reduce((s, x) => s + x, 0) / arr.length;
  return { n: arr.length, mean: +mean.toFixed(3), p50: +quantile(arr, 0.5).toFixed(3), p95: +quantile(arr, 0.95).toFixed(3) };
}

async function runOnce(name, width) {
  const cfg = VERSION[name];
  const cdp = await newPage(width + 40, width);
  const errors = [];
  cdp.on('Runtime.exceptionThrown', p => errors.push(p.exceptionDetails.text));
  cdp.on('Runtime.consoleAPICalled', p => {
    if (p.type === 'error') errors.push(p.args.map(a => a.value || a.description).join(' '));
  });
  try {
    await cdp.send('Page.navigate', { url: cfg.url });
    let ready = false;
    for (let i = 0; i < 150; i++) {
      try { ready = await cdp.eval(cfg.ready); } catch {}
      if (ready) break;
      await sleep(100);
    }
    if (!ready) throw new Error('页面未就绪: ' + errors.slice(0, 3).join(' | '));
    const load = await cdp.eval(cfg.load, true);
    if (!load) throw new Error('加载未返回结果');
    await sleep(1000);
    await cdp.eval('window.__rafData.length = 0');
    await sleep(Number(process.env.DUR || 6000));
    const raw = await cdp.eval('window.__rafData') || [];
    const groups = new Map();
    for (const x of raw) {
      if (!groups.has(x.n)) groups.set(x.n, []);
      groups.get(x.n).push(x.ms);
    }
    let best = null;
    for (const [n, rawArr] of groups) {
      const arr = rawArr.filter(x => x > 0.5);
      const s = stats(arr);
      const total = arr.reduce((a, b) => a + b, 0);
      if (s && s.n >= 3 && (!best || total > best.total)) best = { name: n, total, ...s };
    }
    return { load, frame: best, errors: errors.slice(0, 3) };
  } finally {
    await cdp.close();
  }
}

const summary = new Map();
try {
  await waitEndpoint();
  for (const width of (process.env.WIDTHS || '1280,1600').split(',').map(Number)) {
    console.log(`\n===== ${width}x${Math.round(width / 1.6)} =====`);
    for (let rep = 1; rep <= Number(process.env.REPS || 3); rep++) {
      for (const name of ['rust', 'c', 'asm']) {
        try {
          const r = await runOnce(name, width);
          const key = width + ':' + name;
          if (!summary.has(key)) summary.set(key, []);
          if (r.frame) summary.get(key).push(r.frame.p50);
          console.log(JSON.stringify({ version: name, rep, load: r.load, frame: r.frame, errors: r.errors }));
        } catch (e) {
          console.log(JSON.stringify({ version: name, rep, error: String(e).slice(0, 500) }));
        }
      }
    }
  }
  console.log('\n===== 汇总（每轮 p50 的中位数，ms/帧） =====');
  for (const [key, arr] of summary) {
    console.log(key + ': ' + JSON.stringify({ median: +quantile(arr, 0.5).toFixed(1), samples: arr }));
  }
} finally {
  if (process.platform === 'win32') {
    try { spawnSync('taskkill', ['/PID', String(edge.pid), '/T', '/F'], { stdio: 'ignore' }); }
    catch { try { process.kill(edge.pid); } catch {} }
  } else {
    try { process.kill(edge.pid); } catch {}
  }
}
