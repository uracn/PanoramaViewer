import { decodePanorama } from './decode.js';

self.addEventListener('message', async (event) => {
  const { id, blob, name } = event.data || {};
  try {
    const result = await decodePanorama(blob, name);
    const transfer = result.kind === 'bitmap'
      ? [result.bitmap]
      : [result.pixels.buffer];
    self.postMessage({ id, ok: true, result }, transfer);
  } catch (err) {
    self.postMessage({
      id,
      ok: false,
      error: err && err.message ? err.message : String(err),
    });
  }
});
