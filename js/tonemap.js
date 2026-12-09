const SRGB_THRESHOLD = 0.0031308;

export function aces(x) {
  if (!Number.isFinite(x) || x <= 0) return 0;
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0, 1);
}

export function srgb(x) {
  if (!Number.isFinite(x) || x <= 0) return 0;
  return x <= SRGB_THRESHOLD ? 12.92 * x : 1.055 * Math.pow(x, 1 / 2.4) - 0.055;
}

export function toneMapToRGBA8(image, options = {}) {
  const { width, height, data } = image || {};
  if (!width || !height || !data || data.length < width * height * 4) {
    throw new Error('色调映射输入尺寸不匹配');
  }

  const target = options.targetLuminance ?? 0.25;
  const minExposure = options.minExposure ?? 0.02;
  const maxExposure = options.maxExposure ?? 200;

  let logSum = 0;
  let samples = 0;
  for (let i = 0; i < width * height; i++) {
    const offset = i * 4;
    const luminance = 0.2126 * data[offset] + 0.7152 * data[offset + 1] + 0.0722 * data[offset + 2];
    if (luminance > 0 && Number.isFinite(luminance)) {
      logSum += Math.log(luminance);
      samples++;
    }
  }

  const average = samples ? Math.exp(logSum / samples) : 1;
  const exposure = options.exposure ?? clamp(target / average, minExposure, maxExposure);

  const out = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < width * height; i++) {
    const offset = i * 4;
    out[offset] = Math.round(srgb(aces(data[offset] * exposure)) * 255);
    out[offset + 1] = Math.round(srgb(aces(data[offset + 1] * exposure)) * 255);
    out[offset + 2] = Math.round(srgb(aces(data[offset + 2] * exposure)) * 255);
    out[offset + 3] = 255;
  }
  return out;
}

function clamp(value, min, max) {
  return value < min ? min : (value > max ? max : value);
}
