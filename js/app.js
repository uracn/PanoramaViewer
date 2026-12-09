import { WebGL2Renderer } from './renderer.js';
import { KEY_STEP, ViewerState } from './state.js';

const canvas = document.getElementById('view');
const statusEl = document.getElementById('status');
const fileInput = document.getElementById('file');

const state = new ViewerState();
let renderer;

function setStatus(text) {
  statusEl.textContent = text;
}

async function loadPanorama(url, label) {
  setStatus('加载中…');
  try {
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    const blob = await response.blob();
    const bitmap = await createImageBitmap(blob);
    renderer.loadBitmap(bitmap);
    bitmap.close();
    state.dirty = true;
    setStatus(label || url);
  } catch (err) {
    setStatus(`加载失败：${err}`);
    console.error(err);
  }
}

function installEvents() {
  canvas.addEventListener('mousedown', (e) => {
    state.dragging = true;
    state.lastMouse = [e.clientX, e.clientY];
  });

  canvas.addEventListener('mousemove', (e) => {
    if (!state.dragging || !state.lastMouse) return;
    state.dragBy(e.clientX - state.lastMouse[0], e.clientY - state.lastMouse[1]);
    state.lastMouse = [e.clientX, e.clientY];
  });

  window.addEventListener('mouseup', () => {
    state.dragging = false;
    state.lastMouse = null;
  });

  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    state.zoom(-e.deltaY / 100);
  }, { passive: false });

  window.addEventListener('keydown', (e) => {
    switch (e.key) {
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
    e.preventDefault();
  });

  fileInput.addEventListener('change', () => {
    const file = fileInput.files && fileInput.files[0];
    if (!file) return;
    const objectUrl = URL.createObjectURL(file);
    loadPanorama(objectUrl, file.name).finally(() => URL.revokeObjectURL(objectUrl));
  });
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
    setStatus(`初始化失败：${err}`);
    console.error(err);
    return;
  }

  installEvents();
  startFrameLoop();

  const params = new URLSearchParams(location.search);
  const url = params.get('pano') || params.get('url') || params.get('glb');
  if (url) {
    loadPanorama(url, url);
  } else {
    setStatus('请选择全景图');
  }
}

main();
