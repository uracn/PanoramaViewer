import { decodeHDR } from './hdr.js';
import { decodeEXR } from './exr.js';
import { toneMapToRGBA8 } from './tonemap.js';

export async function decodePanorama(blob, name = '') {
  const head = new Uint8Array(await blob.slice(0, 16).arrayBuffer());
  const isEXR = head[0] === 0x76 && head[1] === 0x2f && head[2] === 0x31 && head[3] === 0x01;
  const isHDR = /\.hdr$/i.test(name) || (head[0] === 0x23 && head[1] === 0x3f);

  if (isHDR) {
    const linear = decodeHDR(await blob.arrayBuffer());
    return {
      kind: 'pixels',
      pixels: toneMapToRGBA8(linear),
      width: linear.width,
      height: linear.height,
    };
  }

  if (isEXR) {
    const linear = decodeEXR(await blob.arrayBuffer());
    return {
      kind: 'pixels',
      pixels: toneMapToRGBA8(linear),
      width: linear.width,
      height: linear.height,
    };
  }

  const bitmap = await createImageBitmap(blob);
  if (!bitmap.width || !bitmap.height) throw new Error('图片尺寸无效');
  return { kind: 'bitmap', bitmap, width: bitmap.width, height: bitmap.height };
}
