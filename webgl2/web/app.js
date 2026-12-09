import init, { load_from_url } from './webgl2.js';

const statusEl = document.getElementById('status');
const fileInput = document.getElementById('file');

function setStatus(text) {
  statusEl.textContent = text;
}

async function load(url, label) {
  setStatus('加载中…');
  try {
    await load_from_url(url);
    setStatus(label || url);
  } catch (err) {
    setStatus(`加载失败：${err}`);
    console.error(err);
  }
}

await init();

const params = new URLSearchParams(location.search);
const url = params.get('pano') || params.get('url') || params.get('glb');
if (url) {
  await load(url, url);
} else {
  setStatus('请选择全景图');
}

fileInput.addEventListener('change', () => {
  const file = fileInput.files && fileInput.files[0];
  if (!file) return;
  const objectUrl = URL.createObjectURL(file);
  load(objectUrl, file.name).finally(() => URL.revokeObjectURL(objectUrl));
});
