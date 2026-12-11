import init, {
  init_viewer,
  resize_viewer,
  load_bytes,
  load_rgba,
  drag_by,
  zoom_steps,
  zoom_by_ratio,
  reset_view,
  toggle_auto_rotate,
  render_frame,
  set_view_mode,
  view_mode,
  current_aspect,
  upload_compare_rgba,
  set_compare_mode,
  compare_mode,
  clear_compare,
} from './wgpu_panorama.js';

const canvas = document.getElementById('view');
const statusEl = document.getElementById('status');
const fileInput = document.getElementById('file');
const overlay = document.getElementById('overlay');
const overlayTitle = document.getElementById('overlay-title');
const overlayMessage = document.getElementById('overlay-message');
const overlayHint = document.getElementById('overlay-hint');
const fullscreenBtn = document.getElementById('fullscreen');
const openFolderBtn = document.getElementById('open-folder');
const folderInput = document.getElementById('folder');
const previewBar = document.getElementById('preview');
const previewToggle = document.getElementById('preview-toggle');
const previewList = document.getElementById('preview-list');
const sortToggle = document.getElementById('sort-toggle');
const modeToggle = document.getElementById('mode-toggle');
const compareToggle = document.getElementById('compare-toggle');
const galleryMenu = document.getElementById('gallery-menu');
const menuDelete = document.getElementById('menu-delete');
const menuCompare = document.getElementById('menu-compare');

const IMAGE_EXT = /\.(jpe?g|png|webp|hdr|exr)$/i;
const pointers = new Map();
let pinch = null;
let folderFiles = [];
let activePreviewIndex = -1;
let previewUrls = [];
let gallerySort = 'name';
const modeOverrides = new Map();
let currentKey = '';
let currentName = '';
let loadRequest = 0;
let menuTargetFile = null;

function setStatus(text) {
  if (statusEl) statusEl.textContent = text;
}

function fileKey(file) {
  return file ? `${file.name}::${file.lastModified}` : '';
}

function sortedFiles(files) {
  const copy = [...files];
  if (gallerySort === 'time') {
    copy.sort((a, b) => (b.lastModified - a.lastModified) || a.name.localeCompare(b.name, 'zh-CN'));
  } else {
    copy.sort((a, b) => a.name.localeCompare(b.name, 'zh-CN'));
  }
  return copy;
}

function isPanoramaAspect(aspect) {
  return aspect >= 1.99 && aspect <= 2.01;
}

function syncModeButton() {
  if (!modeToggle) return;
  const photo = view_mode() === 1;
  modeToggle.textContent = photo ? '照片' : '全景';
  modeToggle.classList.add('is-on');
  modeToggle.title = photo ? '当前：普通照片，点击切换全景' : '当前：全景，点击切换普通照片';
}

function applyModeFor(key) {
  const fallback = isPanoramaAspect(current_aspect()) ? 0 : 1;
  const mode = modeOverrides.has(key) ? modeOverrides.get(key) : fallback;
  set_view_mode(mode);
  syncModeButton();
}

function describeCurrent() {
  const sortText = folderFiles.length ? (gallerySort === 'name' ? '按名称' : '按时间') : '';
  const modeText = view_mode() === 1 ? '普通照片' : '全景';
  return [sortText, modeText].filter(Boolean).join(' · ');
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

function friendlyError(error) {
  const message = error && error.message ? error.message : String(error);
  if (/WebGPU|adapter|surface|shader|wasm/i.test(message)) {
    return {
      title: 'WebGPU 不可用',
      message,
      hint: '请使用支持 WebGPU 的现代浏览器，并确认已开启硬件加速。',
    };
  }
  if (/CORS|HTTP 4|Failed to fetch|NetworkError/i.test(message)) {
    return {
      title: '图片加载失败',
      message,
      hint: '请确认图片地址可访问；跨域图片需要开启 CORS。',
    };
  }
  if (/EXR|HDR|解码|decode/i.test(message)) {
    return {
      title: '格式不受支持',
      message,
      hint: '支持 JPG/PNG/WebP、Radiance HDR 与未压缩扫描线 EXR。',
    };
  }
  return { title: '加载失败', message, hint: '请检查图片地址或文件是否完整。' };
}

function showLoadError(error) {
  console.error('[wgpu] 加载失败', error);
  const info = friendlyError(error);
  setOverlay('error', info.title, info.message, info.hint);
  setStatus('加载失败：' + (error && error.message ? error.message : error));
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

async function decodeBlobRgba(blob) {
  const bitmap = await createImageBitmap(blob);
  const surface = new OffscreenCanvas(bitmap.width, bitmap.height);
  const context = surface.getContext('2d');
  context.drawImage(bitmap, 0, 0);
  const imageData = context.getImageData(0, 0, bitmap.width, bitmap.height);
  const pixels = new Uint8Array(imageData.data.buffer);
  bitmap.close();
  return { pixels, width: surface.width, height: surface.height };
}

async function loadCompareFile(file) {
  try {
    const decoded = await decodeBlobRgba(file);
    upload_compare_rgba(decoded.pixels, decoded.width, decoded.height);
    setStatus(`对比：${file.name} · ${compareLabel()}`);
  } catch (error) {
    setStatus('对比加载失败：' + (error && error.message ? error.message : String(error)));
  }
}

function compareLabel() {
  const mode = compare_mode();
  return mode === 1 ? '分屏' : mode === 2 ? '叠加' : '关闭';
}

function syncCompareButton() {
  if (!compareToggle) return;
  const mode = compare_mode();
  compareToggle.textContent = mode === 0 ? 'CMP' : mode === 1 ? '分屏' : '叠加';
  compareToggle.classList.toggle('is-on', mode !== 0);
  compareToggle.title = `对比：${compareLabel()}（点击切换）`;
}

async function loadBlob(blob, name, requestId) {
  const head = new Uint8Array(await blob.slice(0, 16).arrayBuffer());
  const isEXR = head[0] === 0x76 && head[1] === 0x2f && head[2] === 0x31 && head[3] === 0x01;
  const isHDR = /\.hdr$/i.test(name) || (head[0] === 0x23 && head[1] === 0x3f);

  if (isHDR || isEXR) {
    const bytes = new Uint8Array(await blob.arrayBuffer());
    if (requestId === undefined || requestId === loadRequest) load_bytes(bytes, name);
    return;
  }

  const bitmap = await createImageBitmap(blob);
  if (requestId !== undefined && requestId !== loadRequest) {
    bitmap.close();
    return;
  }

  // 先用低分辨率位图快速呈现，避免大图 getImageData 期间主视图停留旧画面。
  if (bitmap.width > 1600 || bitmap.height > 1600) {
    const previewWidth = 1024;
    const previewHeight = Math.round(bitmap.height * previewWidth / bitmap.width);
    const quick = new OffscreenCanvas(previewWidth, previewHeight);
    const quickContext = quick.getContext('2d');
    quickContext.drawImage(bitmap, 0, 0, previewWidth, previewHeight);
    const quickData = quickContext.getImageData(0, 0, previewWidth, previewHeight);
    load_rgba(new Uint8Array(quickData.data.buffer), previewWidth, previewHeight);
  }

  const surface = new OffscreenCanvas(bitmap.width, bitmap.height);
  const context = surface.getContext('2d');
  context.drawImage(bitmap, 0, 0);
  const imageData = context.getImageData(0, 0, bitmap.width, bitmap.height);
  if (requestId !== undefined && requestId !== loadRequest) {
    bitmap.close();
    return;
  }
  load_rgba(new Uint8Array(imageData.data.buffer), bitmap.width, bitmap.height);
  bitmap.close();
}

async function loadPanorama(value, label) {
  setOverlay('loading', '正在加载全景', label || '准备图片…', '加载完成后即可拖拽查看');
  setStatus('加载中…');
  const requestId = ++loadRequest;
  try {
    const url = parsePanoUrl(value);
    const response = await fetch(url);
    if (!response.ok) throw new Error('HTTP ' + response.status);
    const blob = await response.blob();
    const name = url.split('/').pop() || label || 'panorama';
    await loadBlob(blob, name, requestId);
    if (requestId !== loadRequest) return;
    currentKey = url;
    currentName = label || name;
    applyModeFor(currentKey);
    setStatus(`${currentName} · ${describeCurrent()}`);
    setOverlay('none', '', '');
  } catch (error) {
    showLoadError(error);
  }
}

async function loadFile(file) {
  setOverlay('loading', '正在读取图片', file.name, 'HDR/EXR 可能需要几秒');
  setStatus('读取中…');
  const requestId = ++loadRequest;
  try {
    await loadBlob(file, file.name, requestId);
    if (requestId !== loadRequest) return;
    currentKey = fileKey(file);
    currentName = file.name;
    applyModeFor(currentKey);
    setStatus(`${currentName} · ${describeCurrent()}`);
    setOverlay('none', '', '');
  } catch (error) {
    showLoadError(error);
  }
}

function clearPreviews() {
  for (const url of previewUrls) URL.revokeObjectURL(url);
  previewUrls = [];
  if (previewList) previewList.replaceChildren();
  folderFiles = [];
  activePreviewIndex = -1;
}

function setActivePreview(index) {
  activePreviewIndex = index;
  if (!previewList) return;
  Array.from(previewList.children).forEach((node, i) => {
    node.classList.toggle('is-active', i === index);
    if (i === index) node.scrollIntoView({ behavior: 'smooth', block: 'nearest', inline: 'nearest' });
  });
}

function setPreviewCollapsed(collapsed) {
  if (!previewBar) return;
  previewBar.classList.toggle('is-collapsed', collapsed);
  if (previewToggle) {
    previewToggle.textContent = collapsed ? '展开' : '收起';
    previewToggle.setAttribute('aria-label', collapsed ? '展开预览' : '收起预览');
  }
}

function openGalleryMenu(x, y, file) {
  if (!galleryMenu) return;
  menuTargetFile = file;
  galleryMenu.hidden = false;
  const rect = galleryMenu.getBoundingClientRect();
  const left = Math.min(x, window.innerWidth - rect.width - 8);
  const top = Math.min(y, window.innerHeight - rect.height - 8);
  galleryMenu.style.left = `${Math.max(8, left)}px`;
  galleryMenu.style.top = `${Math.max(8, top)}px`;
}

function closeGalleryMenu() {
  if (galleryMenu) galleryMenu.hidden = true;
  menuTargetFile = null;
}

function removeGalleryFile(file) {
  if (!file) return;
  const index = folderFiles.findIndex((item) => fileKey(item) === fileKey(file));
  if (index < 0) return;
  folderFiles.splice(index, 1);
  if (index === activePreviewIndex) {
    activePreviewIndex = -1;
    clear_compare();
  } else if (activePreviewIndex > index) {
    activePreviewIndex -= 1;
  }
  renderPreviews(folderFiles);
  if (folderFiles.length) {
    const next = Math.min(index, folderFiles.length - 1);
    setActivePreview(next);
    loadFile(folderFiles[next]);
  } else {
    setOverlay('none', '', '');
  }
  setStatus(`${file.name} 已从图库移除（浏览器无法删除磁盘文件）`);
}

function renderPreviews(files) {
  if (!previewList) return;
  clearPreviews();
  folderFiles = sortedFiles(files);
  folderFiles.forEach((file, index) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'preview-item';
    button.title = file.name;
    button.addEventListener('click', () => {
      setActivePreview(index);
      loadFile(file);
    });
    button.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      openGalleryMenu(event.clientX, event.clientY, file);
    });
    if (/\.(hdr|exr)$/i.test(file.name)) {
      const label = document.createElement('span');
      label.className = 'preview-name';
      label.textContent = file.name;
      button.appendChild(label);
    } else {
      const url = URL.createObjectURL(file);
      previewUrls.push(url);
      const img = document.createElement('img');
      img.src = url;
      img.alt = file.name;
      img.addEventListener('error', () => {
        img.remove();
        const label = document.createElement('span');
        label.className = 'preview-name';
        label.textContent = file.name;
        button.appendChild(label);
      });
      button.appendChild(img);
    }
    previewList.appendChild(button);
  });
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
      pinch = { distance: pointerDistance(a, b) };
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
      drag_by(dx, dy);
    } else if (pointers.size >= 2 && pinch) {
      const [a, b] = firstTwoPointers();
      const distance = pointerDistance(a, b);
      if (distance > 0 && pinch.distance > 0) zoom_by_ratio(pinch.distance / distance);
    }
  });

  const endPointer = (event) => {
    if (!pointers.has(event.pointerId)) return;
    pointers.delete(event.pointerId);
    if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
    pinch = null;
    if (pointers.size >= 2) {
      const [a, b] = firstTwoPointers();
      pinch = { distance: pointerDistance(a, b) };
    }
  };
  canvas.addEventListener('pointerup', endPointer);
  canvas.addEventListener('pointercancel', endPointer);
  canvas.addEventListener('lostpointercapture', endPointer);

  canvas.addEventListener('wheel', (event) => {
    event.preventDefault();
    zoom_steps(-event.deltaY / 100);
  }, { passive: false });

  window.addEventListener('keydown', (event) => {
    switch (event.key) {
      case 'ArrowLeft': drag_by(-12, 0); break;
      case 'ArrowRight': drag_by(12, 0); break;
      case 'ArrowUp': drag_by(0, -12); break;
      case 'ArrowDown': drag_by(0, 12); break;
      case '+': case '=': zoom_steps(1); break;
      case '-': case '_': zoom_steps(-1); break;
      case ' ': toggle_auto_rotate(); break;
      case 'r': case 'R': reset_view(); break;
      case 'p': case 'P':
        if (previewBar) setPreviewCollapsed(!previewBar.classList.contains('is-collapsed'));
        break;
      default: return;
    }
    event.preventDefault();
  });

  if (fileInput) {
    fileInput.addEventListener('change', () => {
      const file = fileInput.files && fileInput.files[0];
      if (file) loadFile(file);
    });
  }

  if (openFolderBtn && folderInput) {
    openFolderBtn.addEventListener('click', () => folderInput.click());
    folderInput.addEventListener('change', async () => {
      const files = sortedFiles(
        Array.from(folderInput.files || []).filter((file) => IMAGE_EXT.test(file.name))
      );
      if (!files.length) {
        setStatus('文件夹中没有支持的图片');
        return;
      }
      renderPreviews(files);
      setPreviewCollapsed(false);
      setActivePreview(0);
      await loadFile(files[0]);
      setStatus(`${files.length} 张图片：${files[0].name} · ${describeCurrent()}`);
      folderInput.value = '';
    });
  }

  if (previewToggle && previewBar) {
    previewToggle.addEventListener('click', () => {
      setPreviewCollapsed(!previewBar.classList.contains('is-collapsed'));
    });
  }

  if (sortToggle) {
    sortToggle.addEventListener('click', () => {
      gallerySort = gallerySort === 'name' ? 'time' : 'name';
      sortToggle.textContent = gallerySort === 'name' ? '名称' : '时间';
      const activeFile = folderFiles[activePreviewIndex];
      renderPreviews(folderFiles);
      if (activeFile) {
        const index = folderFiles.findIndex((file) => fileKey(file) === fileKey(activeFile));
        if (index >= 0) setActivePreview(index);
      }
      setStatus(`${folderFiles.length} 张图片 · ${describeCurrent()}`);
    });
  }

  if (modeToggle) {
    modeToggle.addEventListener('click', () => {
      const next = view_mode() === 1 ? 0 : 1;
      if (currentKey) modeOverrides.set(currentKey, next);
      set_view_mode(next);
      syncModeButton();
      setStatus(`${currentName} · ${describeCurrent()}`);
    });
  }

  if (compareToggle) {
    compareToggle.addEventListener('click', () => {
      const next = (compare_mode() + 1) % 3;
      set_compare_mode(next);
      syncCompareButton();
      setStatus(`对比：${compareLabel()}`);
    });
  }

  if (menuDelete) {
    menuDelete.addEventListener('click', () => {
      const file = menuTargetFile;
      closeGalleryMenu();
      removeGalleryFile(file);
    });
  }
  if (menuCompare) {
    menuCompare.addEventListener('click', async () => {
      const file = menuTargetFile;
      closeGalleryMenu();
      if (!file) return;
      if (compare_mode() === 0) set_compare_mode(1);
      await loadCompareFile(file);
      syncCompareButton();
    });
  }
  document.addEventListener('click', (event) => {
    if (galleryMenu && !galleryMenu.hidden && !galleryMenu.contains(event.target)) {
      closeGalleryMenu();
    }
  });
  document.addEventListener('contextmenu', (event) => {
    if (!event.target.closest?.('.preview-item')) closeGalleryMenu();
  });

  if (previewList) {
    previewList.addEventListener('wheel', (event) => {
      if (Math.abs(event.deltaY) <= Math.abs(event.deltaX)) return;
      previewList.scrollLeft += event.deltaY;
      event.preventDefault();
    }, { passive: false });
  }

  if (fullscreenBtn) {
    fullscreenBtn.addEventListener('click', async () => {
      try {
        if (document.fullscreenElement) await document.exitFullscreen();
        else await canvas.requestFullscreen();
      } catch (error) {
        setStatus('全屏失败：' + error.message);
      }
    });
    document.addEventListener('fullscreenchange', () => {
      fullscreenBtn.textContent = document.fullscreenElement ? '退出全屏' : '全屏';
    });
  }

  if ('ResizeObserver' in window) {
    const observer = new ResizeObserver(() => resize_viewer(canvas.clientWidth, canvas.clientHeight));
    observer.observe(canvas);
  }
}

function startFrameLoop() {
  function frame() {
    render_frame();
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

async function main() {
  if (!navigator.gpu) {
    setOverlay('error', 'WebGPU 不可用', '当前浏览器未提供 WebGPU。', '请使用新版 Chrome/Edge/Safari，或启用硬件加速。');
    setStatus('WebGPU 不可用');
    return;
  }
  try {
    await init();
    await init_viewer('view');
  } catch (error) {
    showLoadError(error);
    return;
  }

  installEvents();
  syncCompareButton();
  resize_viewer(canvas.clientWidth, canvas.clientHeight);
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
