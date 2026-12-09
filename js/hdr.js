export function decodeHDR(buffer) {
  const bytes = new Uint8Array(buffer);
  const decoder = new TextDecoder();
  let headEnd = 0;
  let width = 0;
  let height = 0;

  while (headEnd < bytes.length) {
    const newline = bytes.indexOf(10, headEnd);
    const end = newline === -1 ? bytes.length : newline;
    const line = decoder.decode(bytes.subarray(headEnd, end)).trim();
    headEnd = newline === -1 ? bytes.length : newline + 1;

    const match = line.match(/^([-+])Y\s+(\d+)\s+([-+])X\s+(\d+)/);
    if (match) {
      height = parseInt(match[2], 10);
      width = parseInt(match[4], 10);
      break;
    }
  }

  if (!width || !height) throw new Error('无效的 HDR 文件头');

  const out = new Float32Array(width * height * 4);
  let position = headEnd;

  for (let y = 0; y < height; y++) {
    const channels = [
      new Uint8Array(width),
      new Uint8Array(width),
      new Uint8Array(width),
      new Uint8Array(width),
    ];

    const rle = width >= 8 && width <= 32767 && position + 4 <= bytes.length &&
      bytes[position] === 2 && bytes[position + 1] === 2 &&
      ((bytes[position + 2] << 8) | bytes[position + 3]) === width;

    if (rle) {
      position += 4;
      for (let c = 0; c < 4; c++) {
        for (let x = 0; x < width;) {
          if (position >= bytes.length) throw new Error('HDR 数据不完整');
          const count = bytes[position++];
          if (count === 0) throw new Error('HDR 游程长度无效');
          if (count > 128) {
            if (position >= bytes.length) throw new Error('HDR 数据不完整');
            const value = bytes[position++];
            const stop = Math.min(x + count - 128, width);
            channels[c].fill(value, x, stop);
            x = stop;
          } else {
            for (let i = 0; i < count && x < width; i++) {
              channels[c][x++] = bytes[position++];
            }
          }
        }
      }
    } else {
      for (let x = 0; x < width; x++) {
        for (let c = 0; c < 4; c++) {
          if (position >= bytes.length) throw new Error('HDR 数据不完整');
          channels[c][x] = bytes[position++];
        }
      }
    }

    for (let x = 0; x < width; x++) {
      const scale = Math.pow(2, channels[3][x] - 128);
      const offset = (y * width + x) * 4;
      out[offset] = channels[0][x] * scale;
      out[offset + 1] = channels[1][x] * scale;
      out[offset + 2] = channels[2][x] * scale;
      out[offset + 3] = 1;
    }
  }

  return { width, height, data: out };
}
