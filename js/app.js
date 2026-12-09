import { WebGL2Renderer } from './renderer.js';
import { KEY_STEP, ViewerState } from './state.js';
import { decodePanorama } from './decode.js';

const canvas = document.getElementById('view');
const statusEl = document.getElementById('status');
const fileInput = document.getElementById('file');
const overlay = document.getElementById('overlay');
const overlayTitle = document.getElementById('overlay-title');
const overlayMessage = document.getElementById('overlay-message');
const overlayHint = document.getElementById('overlay-hint');
const fullscreenBtn = document.getElementById('fullscreen');

const state = new ViewerState();
const pointers = new Map();
let renderer;
let currentBitmap = null;
let pinch = null;
let worker = null;
let workerUnavailable = false;
let requestId = 0;
const pending = new Map();

function setStatus(text) {
  if (statusEl) statusEl.textContent = text;
}

function setOverlay(kind, title, message, hint = '') {
  if (!overlay) {
    setStatus(title + (message ? '：' + message : ''));
    return;
  }
  overlay.classList.toggle('is-hidden', kind === 'none');
  overlay.classList.toggle('is-error', kind === 'error');
  if (overlayTitle) overlayTitle.textContent = title || '';
  if (overlayMessage) overlayMessage.textContent = message || '';
  if (overlayHint) overlayHint.textContent = hint || '';
}

function friendlyError(err) {
  const message = err && err.message ? err.message : String(err);
  if (/HTTP 403|HTTP 404|CORS|Failed to fetch|NetworkError|加载失败/i.test(message)) {
    return {
      title: '图片加载失败',
      message,
      hint: '请确认图片地址可访问；跨域图片需要开启 CORS，博客建议把图片放在同一域名下。',
    };
  }
  if (/WebGL|shader|上下文|context/i.test(message)) {
    return {
      title: '无法启动渲染',
      message,
      hint: '请使用支持 WebGL2 的现代浏览器，并确认已开启硬件加速。',
    };
  }
  if (/EXR|HDR|不支持|unsupported|无效/i.test(message)) {
    return {
      title: '格式不受支持',
      message,
      hint: '支持 JPG/PNG/WebP、Radiance HDR，以及未压缩扫描线 EXR。',
    };
  }
  return { title: '加载失败', message, hint: '请检查图片地址或文件是否完整。' };
}

function showLoadError(err) {
  console.error('[pano] 加载失败', err);
  const info = friendlyError(err);
  setOverlay('error', info.title, info.message, info.hint);
  setStatus('加载失败：' + (err && err.message ? err.message : err));
}

function parsePanoUrl(value) {
  let url;
  try {
    url = new URL(value, location.href);
  } catch {
    throw new Error('全景地址无效');
  }
  if (!['http:', 'https:', 'blob:', 'data:'].includes(url.protocol)) {
    throw new Error('不允许的 URL 协议：' + url.protocol);
  }
  return url.toString();
}

function nameFromUrl(url) {
  try {
    const path = new URL(url, location.href).pathname;
    return decodeURIComponent(path.split('/').pop() || '');
  } catch {
    return '';
  }
}

function createWorker() {
  if (workerUnavailable) return null;
  if (worker) return worker;
  try {
    worker = new Worker('./decode.worker.js', { type: 'module' });
    worker.onmessage = (event) => {
      const { id, ok, result, error } = event.data || {};
      const entry = pending.get(id);
      if (!entry) return;
      pending.delete(id);
      if (ok) entry.resolve(result);
      else entry.reject(new Error(error || '解码失败'));
    };
    worker.onerror = (event) => {
      console.warn('[pano] 解码 Worker 不可用，回退主线程', event.message || event);
      for (const entry of pending.values()) {
        entry.reject(new Error(event.message || '解码 Worker 错误'));
      }
      pending.clear();
      if (worker) worker.terminate();
      worker = null;
      workerUnavailable = true;
    };
  } catch (err) {
    console.warn('[pano] 无法创建解码 Worker，回退主线程', err);
    worker = null;
    workerUnavailable = true;
  }
  return worker;
}

function workerRequest(activeWorker, blob, name) {
  return new Promise((resolve, reject) => {
    const id = ++requestId;
    pending.set(id, { resolve, reject });
    try {
      activeWorker.postMessage({ id, blob, name });
    } catch (err) {
      pending.delete(id);
      reject(err);
    }
  });
}

async function decodeBlobAsync(blob, name) {
  const activeWorker = createWorker();
  if (!activeWorker) return decodePanorama(blob, name);
  try {
    return await workerRequest(activeWorker, blob, name);
  } catch (err) {
    if (workerUnavailable) {
      console.warn('[pano] Worker 解码失败，已回退主线程', err);
      return decodePanorama(blob, name);
    }
    throw err;
  }
}

function applyDecoded(decoded, label) {
  if (currentBitmap && typeof currentBitmap.close === 'function') currentBitmap.close();
  currentBitmap = null;

  if (decoded.kind === 'bitmap') {
    renderer.loadBitmap(decoded.bitmap);
    currentBitmap = decoded.bitmap;
  } else {
    renderer.loadPixels(decoded.pixels, decoded.width, decoded.height);
  }

  state.dirty = true;
  setStatus(label);
  setOverlay('none', '', '');
}

async function loadPanorama(value, label) {
  setOverlay('loading', '正在加载全景', label || '准备图片…', '加载完成后即可拖拽查看');
  setStatus('加载中…');
  try {
    const url = parsePanoUrl(value);
    const response = await fetch(url);
    if (!response.ok) throw new Error('HTTP ' + response.status);
    const blob = await response.blob();
    const decoded = await decodeBlobAsync(blob, nameFromUrl(url) || label || 'panorama');
    applyDecoded(decoded, label || url);
  } catch (err) {
    showLoadError(err);
  }
}

async function loadFile(file) {
  setOverlay('loading', '正在读取图片', file.name, '大尺寸 HDR/EXR 可能需要几秒');
  setStatus('读取中…');
  try {
    const decoded = await decodeBlobAsync(file, file.name);
    applyDecoded(decoded, file.name);
  } catch (err) {
    showLoadError(err);
  }
}

function firstTwoPointers() {
  const iterator = pointers.values();
  return [iterator.next().value, iterator.next().value];
}

function pointerDistance(a, b) {
  if (!a || !b) return 0;
  return Math.hypot(a.x - b.x, a.y - b.y);
}

function installEvents() {
  canvas.addEventListener('pointerdown', (event) => {
    if (event.pointerType === 'mouse' && event.button !== 0) return;
    try {
      canvas.setPointerCapture(event.pointerId);
    } catch {
    }
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (pointers.size >= 2) {
      const [a, b] = firstTwoPointers();
      pinch = { distance: pointerDistance(a, b), fov: state.fov };
    }
  });

  canvas.addEventListener('pointermove', (event) => {
    const previous = pointers.get(event.pointerId);
    if (!previous) return;
    const dx = event.clientX - previous.x;
    const dy = event.clientY - previous.y;
    previous.x = event.clientX;
    previous.y = event.clientY;

    if (pointers.size === 1) {
      state.dragBy(dx, dy);
    } else if (pointers.size >= 2 && pinch) {
      const [a, b] = firstTwoPointers();
      const distance = pointerDistance(a, b);
      if (distance > 0 && pinch.distance > 0) {
        state.zoomByRatio(pinch.distance / distance);
      }
    }
  });

  const endPointer = (event) => {
    if (!pointers.has(event.pointerId)) return;
    pointers.delete(event.pointerId);
    if (canvas.hasPointerCapture(event.pointerId)) {
      canvas.releasePointerCapture(event.pointerId);
    }
    pinch = null;
    if (pointers.size >= 2) {
      const [a, b] = firstTwoPointers();
      pinch = { distance: pointerDistance(a, b), fov: state.fov };
    }
  };
  canvas.addEventListener('pointerup', endPointer);
  canvas.addEventListener('pointercancel', endPointer);
  canvas.addEventListener('lostpointercapture', endPointer);

  canvas.addEventListener('wheel', (event) => {
    event.preventDefault();
    state.zoom(-event.deltaY / 100);
  }, { passive: false });

  window.addEventListener('keydown', (event) => {
    switch (event.key) {
      case 'ArrowLeft':
        state.rotateBy(KEY_STEP, 0);
        break;
      case 'ArrowRight':
        state.rotateBy(-KEY_STEP, 0);
        break;
      case 'ArrowUp':
        state.rotateBy(0, KEY_STEP);
        break;
      case 'ArrowDown':
        state.rotateBy(0, -KEY_STEP);
        break;
      case '+':
      case '=':
        state.zoom(1);
        break;
      case '-':
      case '_':
        state.zoom(-1);
        break;
      case ' ':
        state.toggleAutoRotate();
        break;
      case 'r':
      case 'R':
        state.reset();
        break;
      default:
        return;
    }
    event.preventDefault();
  });

  canvas.addEventListener('webglcontextlost', (event) => {
    event.preventDefault();
    setOverlay('error', '渲染上下文丢失', 'WebGL 上下文已丢失，画面暂时无法显示。', '请刷新页面重试；如频繁发生，请关闭其他占用显存的标签页。');
    setStatus('渲染上下文丢失');
  });

  if (fileInput) {
    fileInput.addEventListener('change', () => {
      const file = fileInput.files && fileInput.files[0];
      if (file) loadFile(file);
    });
  }

  if (fullscreenBtn) {
    fullscreenBtn.addEventListener('click', async () => {
      try {
        if (document.fullscreenElement) {
          await document.exitFullscreen();
        } else {
          await canvas.requestFullscreen();
        }
      } catch (err) {
        setStatus('全屏失败：' + (err && err.message ? err.message : err));
      }
    });
    document.addEventListener('fullscreenchange', () => {
      fullscreenBtn.textContent = document.fullscreenElement ? '退出全屏' : '全屏';
    });
  }
}

function startFrameLoop() {
  function frame() {
    renderer.render(state);
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

function main() {
  try {
    renderer = new WebGL2Renderer(canvas);
  } catch (err) {
    console.error('[pano] WebGL2 初始化失败', err);
    setOverlay('error', '无法启动全景', err.message || String(err), '请使用支持 WebGL2 的现代浏览器，并确认已开启硬件加速。');
    setStatus('初始化失败');
    return;
  }

  installEvents();
  startFrameLoop();

  const params = new URLSearchParams(location.search);
  const url = params.get('pano') || params.get('url') || params.get('glb');
  if (url) {
    loadPanorama(url, url);
  } else {
    const hint = fileInput
      ? '可选择本地 JPG/PNG/WebP/HDR/EXR 文件，或使用 ?pano=<图片URL>'
      : '请在地址中添加 ?pano=<图片URL>';
    setOverlay('info', '等待全景图', '尚未指定全景图片', hint);
    setStatus('等待全景图');
  }
}

main();
