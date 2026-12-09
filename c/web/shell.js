var CACHE_BUST = 'v=6';
var Module = {
  locateFile: function (path, prefix) {
    return prefix + path + (/\.wasm$/.test(path) ? '?' + CACHE_BUST : '');
  },
  _pano_present: function (ptr, w, h) {
    var view = new Uint8ClampedArray(HEAPU8.buffer, ptr, w * h * 4);
    ctx.putImageData(new ImageData(view, w, h), 0, 0);
  },
  onRuntimeInitialized: function () {
    ready = true;
    statusEl.textContent = '就绪 · 选择或拖入全景图';
    requestAnimationFrame(frame);
    loadFromQuery();
  }
};

var canvas = document.getElementById('view');
var ctx = canvas.getContext('2d');
var statusEl = document.getElementById('status');
var input = document.getElementById('file');
var ready = false;

var MAX_W = 2560, MAX_H = 1600;
var dirty = true;

function frame() {
  if (ready && Module._pano_web_has_image()) {
    var w = Math.max(2, Math.min(MAX_W, canvas.clientWidth | 0));
    var h = Math.max(2, Math.min(MAX_H, canvas.clientHeight | 0));
    var resized = canvas.width !== w || canvas.height !== h;
    if (resized) {
      canvas.width = w;
      canvas.height = h;
    }
    if (resized || dirty) {
      Module._pano_web_render(w, h);
      dirty = false;
    }
  }
  requestAnimationFrame(frame);
}

function loadBytes(bytes, name) {
  if (!ready) return;
  var ptr = Module._malloc(bytes.length);
  HEAPU8.set(bytes, ptr);
  var ok = Module._pano_web_load(ptr, bytes.length);
  Module._free(ptr);
  if (ok) dirty = true;
  statusEl.textContent = ok ? name : '解码失败：' + name;
}

function loadFile(file) {
  var reader = new FileReader();
  reader.onload = function () {
    loadBytes(new Uint8Array(reader.result), file.name);
  };
  reader.readAsArrayBuffer(file);
}

function loadFromQuery() {
  var params = new URLSearchParams(location.search);
  var url = params.get('pano') || params.get('url') || params.get('glb');
  if (!url) return;
  statusEl.textContent = '正在下载：' + url;
  fetch(url)
    .then(function (r) {
      if (!r.ok) throw new Error('HTTP ' + r.status);
      return r.arrayBuffer();
    })
    .then(function (buf) { loadBytes(new Uint8Array(buf), url); })
    .catch(function (e) { statusEl.textContent = 'URL 加载失败：' + e.message; });
}

input.addEventListener('change', function () {
  if (input.files && input.files[0]) loadFile(input.files[0]);
});

canvas.addEventListener('dragover', function (e) { e.preventDefault(); });
canvas.addEventListener('drop', function (e) {
  e.preventDefault();
  if (e.dataTransfer.files && e.dataTransfer.files[0]) loadFile(e.dataTransfer.files[0]);
});

var dragging = false;
var lastX = 0, lastY = 0;
canvas.addEventListener('mousedown', function (e) {
  if (!ready) return;
  dragging = true;
  lastX = e.clientX;
  lastY = e.clientY;
  Module._pano_web_drag(lastX, lastY, 0);
  dirty = true;
});
window.addEventListener('mouseup', function () {
  if (!ready) return;
  dragging = false;
  Module._pano_web_drag(lastX, lastY, 0);
});
canvas.addEventListener('mousemove', function (e) {
  if (!ready || !dragging) return;
  lastX = e.clientX;
  lastY = e.clientY;
  Module._pano_web_drag(lastX, lastY, 1);
  dirty = true;
});
canvas.addEventListener('wheel', function (e) {
  e.preventDefault();
  if (!ready) return;
  Module._pano_web_zoom(-e.deltaY / 100);
  dirty = true;
}, { passive: false });
window.addEventListener('keydown', function (e) {
  if (!ready) return;
  if (e.key === 'ArrowLeft') { lastX -= 9; Module._pano_web_drag(lastX, lastY, 1); }
  else if (e.key === 'ArrowRight') { lastX += 9; Module._pano_web_drag(lastX, lastY, 1); }
  else if (e.key === '+' || e.key === '=') Module._pano_web_zoom(1);
  else if (e.key === '-') Module._pano_web_zoom(-1);
  else if (e.key === '[') Module._pano_web_exposure(1 / 1.25);
  else if (e.key === ']') Module._pano_web_exposure(1.25);
  else if (e.key === 'r' || e.key === 'R') Module._pano_web_reset();
  else return;
  dirty = true;
});
