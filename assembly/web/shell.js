const canvas = document.getElementById('view');
const ctx = canvas.getContext('2d');
const status = document.getElementById('status');
const input = document.getElementById('file');

let memory = null;
let renderFn = null;
let srcImg = null;
let srcW = 0, srcH = 0, srcPtr = 0, dstPtr = 0;
let yaw = 0, pitch = 0, fov = 70 * Math.PI / 180;
let dragging = false, lastX = 0, lastY = 0;
let dirty = false;
let interacting = false;
let idleTimer = 0;

function markInteract() {
  dirty = true;
  interacting = true;
  clearTimeout(idleTimer);
  idleTimer = setTimeout(() => { interacting = false; dirty = true; }, 180);
}

const env = {
  sin: Math.sin,
  cos: Math.cos,
  tan: Math.tan,
  atan2: Math.atan2,
  asin: Math.asin,
  present(ptr, w, h) {
    const heap = new Uint8ClampedArray(memory.buffer, ptr, w * h * 4);
    ctx.putImageData(new ImageData(heap, w, h), 0, 0);
  }
};

function clamp(v, a, b) { return v < a ? a : (v > b ? b : v); }
function aces(x) {
  x = Math.max(0, x);
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0, 1);
}
function srgb(x) { return x <= 0.0031308 ? 12.92 * x : 1.055 * Math.pow(x, 1 / 2.4) - 0.055; }

function decodeHDR(buf) {
  const bytes = new Uint8Array(buf);
  let headEnd = 0, newline = 0;
  while ((newline = bytes.indexOf(10, headEnd)) >= 0) {
    const line = new TextDecoder().decode(bytes.subarray(headEnd, newline)).trim();
    headEnd = newline + 1;
    if (/^[-+]Y\s+\d+\s+[-+]X\s+\d+/.test(line) || (/^\s*$/.test(line) && headEnd > 10)) {
      const m = line.match(/^([-+])Y\s+(\d+)\s+([-+])X\s+(\d+)/);
      if (!m) continue;
      const h = parseInt(m[2], 10), w = parseInt(m[4], 10);
      const out = new Uint8Array(w * h * 4);
      let p = headEnd;
      const rgbe = new Float32Array(w * 4);
      let sum = 0, count = 0;
      for (let y = 0; y < h; y++) {
        const chan = [new Uint8Array(w), new Uint8Array(w), new Uint8Array(w), new Uint8Array(w)];
        const rle = w >= 8 && w <= 32767 && bytes[p] === 2 && bytes[p + 1] === 2 &&
          ((bytes[p + 2] << 8) | bytes[p + 3]) === w;
        if (rle) {
          p += 4;
          for (let c = 0; c < 4; c++) {
            for (let x = 0; x < w;) {
              let n = bytes[p++];
              if (n > 128) {
                const v = bytes[p++];
                chan[c].fill(v, x, x + n - 128);
                x += n - 128;
              } else {
                for (let i = 0; i < n; i++) chan[c][x++] = bytes[p++];
              }
            }
          }
        } else {
          for (let x = 0; x < w; x++) {
            for (let c = 0; c < 4; c++) chan[c][x] = bytes[p++];
          }
        }
        for (let x = 0; x < w; x++) {
          const e = chan[3][x] - 128;
          const scale = Math.pow(2, e);
          const r = chan[0][x] * scale, g = chan[1][x] * scale, b = chan[2][x] * scale;
          rgbe[x * 4] = r; rgbe[x * 4 + 1] = g; rgbe[x * 4 + 2] = b;
          const l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
          if (l > 0 && isFinite(l)) { sum += Math.log(l); count++; }
        }
        for (let x = 0; x < w; x++) {
          const o = (y * w + x) * 4;
          out[o] = rgbe[x * 4]; out[o + 1] = rgbe[x * 4 + 1]; out[o + 2] = rgbe[x * 4 + 2];
        }
      }
      const exposure = count ? clamp(0.25 / Math.exp(sum / count), 0.02, 200) : 1;
      for (let i = 0; i < w * h; i++) {
        for (let c = 0; c < 3; c++) {
          const v = out[i * 4 + c] * exposure;
          out[i * 4 + c] = Math.round(srgb(aces(v)) * 255);
        }
        out[i * 4 + 3] = 255;
      }
      return { data: out, width: w, height: h };
    }
  }
  throw new Error('invalid HDR header');
}

async function decodeBlob(blob, name) {
  const head = new Uint8Array(await blob.slice(0, 16).arrayBuffer());
  const isHDR = /\.hdr$/i.test(name) || (head[0] === 35 && head[1] === 63);
  if (isHDR) return decodeHDR(await blob.arrayBuffer());
  if (/\.exr$/i.test(name)) throw new Error('EXR 在此纯汇编参考版中未实现');
  const bitmap = await createImageBitmap(blob);
  const c = new OffscreenCanvas(bitmap.width, bitmap.height);
  const g = c.getContext('2d');
  g.drawImage(bitmap, 0, 0);
  return { data: g.getImageData(0, 0, bitmap.width, bitmap.height).data, width: bitmap.width, height: bitmap.height };
}

const MAX_OUTPUT_W = 4096;
const MAX_OUTPUT_H = 2560;
const AA = 2;
const LIVE_SCALE = 0.5;
const LIVE_PIXELS = 300000;

function ensureMemory(srcLen) {
  srcPtr = 8;
  dstPtr = srcPtr + srcLen;
  const needBytes = dstPtr + MAX_OUTPUT_W * MAX_OUTPUT_H * 4;
  const needPages = Math.ceil(needBytes / 65536);
  const curPages = Math.ceil(memory.buffer.byteLength / 65536);
  if (needPages > curPages && memory.grow(needPages - curPages) === -1) {
    throw new Error('WebAssembly 内存不足');
  }
}

function loadImage(img, name) {
  ensureMemory(img.data.length);
  new Uint8Array(memory.buffer, srcPtr, img.data.length).set(img.data);
  srcImg = img;
  srcW = img.width;
  srcH = img.height;
  dirty = true;
  status.textContent = `${name}  ${srcW}x${srcH}`;
}

function frame() {
  if (renderFn && srcImg && memory) {
    const cw = canvas.clientWidth || 800;
    const ch = canvas.clientHeight || 500;
    const scale = interacting
      ? Math.min(LIVE_SCALE, Math.sqrt(LIVE_PIXELS / (cw * ch)))
      : Math.min(AA, MAX_OUTPUT_W / cw, MAX_OUTPUT_H / ch);
    const w = clamp(Math.round(cw * scale), 2, MAX_OUTPUT_W);
    const h = clamp(Math.round(ch * scale), 2, MAX_OUTPUT_H);
    const resized = canvas.width !== w || canvas.height !== h;
    if (resized) { canvas.width = w; canvas.height = h; }
    if (resized || dirty) {
      renderFn(srcPtr, dstPtr, srcW, srcH, w, h, yaw, pitch, fov);
      dirty = false;
    }
  }
  requestAnimationFrame(frame);
}

async function loadBlob(blob, name) {
  srcImg = null;
  try { loadImage(await decodeBlob(blob, name), name); }
  catch (e) { status.textContent = '加载失败：' + e.message; }
}

input.addEventListener('change', () => input.files[0] && loadBlob(input.files[0], input.files[0].name));
canvas.addEventListener('dragover', e => e.preventDefault());
canvas.addEventListener('drop', e => {
  e.preventDefault();
  if (e.dataTransfer.files[0]) loadBlob(e.dataTransfer.files[0], e.dataTransfer.files[0].name);
});

canvas.addEventListener('mousedown', e => { dragging = true; lastX = e.clientX; lastY = e.clientY; });
window.addEventListener('mouseup', () => { dragging = false; });
canvas.addEventListener('mousemove', e => {
  if (!dragging) return;
  yaw += (e.clientX - lastX) * 0.0045;
  pitch = clamp(pitch + (e.clientY - lastY) * 0.0045, -Math.PI / 2, Math.PI / 2);
  lastX = e.clientX; lastY = e.clientY;
  markInteract();
});
canvas.addEventListener('wheel', e => { e.preventDefault(); fov = clamp(fov * Math.pow(0.9, -e.deltaY / 100), 12 * Math.PI / 180, 110 * Math.PI / 180); markInteract(); }, { passive: false });
window.addEventListener('keydown', e => {
  if (e.key === 'ArrowLeft') yaw -= 0.08;
  else if (e.key === 'ArrowRight') yaw += 0.08;
  else if (e.key === '+' || e.key === '=') fov = clamp(fov * 0.9, 12 * Math.PI / 180, 110 * Math.PI / 180);
  else if (e.key === '-') fov = clamp(fov / 0.9, 12 * Math.PI / 180, 110 * Math.PI / 180);
  else if (e.key === 'r' || e.key === 'R') { yaw = 0; pitch = 0; fov = 70 * Math.PI / 180; }
  else return;
  markInteract();
});

WebAssembly.instantiateStreaming(fetch('pano.wasm'), { env }).then(({ instance }) => {
  memory = instance.exports.memory;
  renderFn = instance.exports.render;
  status.textContent = '就绪 · 选择或拖入全景图';
  requestAnimationFrame(frame);
  const params = new URLSearchParams(location.search);
  const url = params.get('pano') || params.get('url') || params.get('glb');
  if (url) {
    status.textContent = '正在下载：' + url;
    fetch(url).then(r => { if (!r.ok) throw new Error('HTTP ' + r.status); return r.blob(); })
      .then(b => loadBlob(b, url)).catch(e => { status.textContent = 'URL 加载失败：' + e.message; });
  }
}).catch(e => { status.textContent = 'wasm 加载失败：' + e.message; });
