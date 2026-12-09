const MAGIC = [0x76, 0x2f, 0x31, 0x01];

export function decodeEXR(buffer) {
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer);

  if (bytes.length < 8 || MAGIC.some((byte, index) => bytes[index] !== byte)) {
    throw new Error('无效的 EXR 文件头');
  }
  const version = view.getUint32(4, true);
  if ((version & 0xff) !== 2) throw new Error('仅支持 EXR 版本 2');
  if (version & 0x200) throw new Error('暂不支持分块（Tiled）EXR');

  let position = 8;
  const attributes = {};
  while (position < bytes.length) {
    const name = readNullTerminated(bytes, position);
    if (!name.value) {
      position = name.next;
      break;
    }
    const type = readNullTerminated(bytes, name.next);
    position = type.next;
    if (position + 4 > bytes.length) throw new Error('EXR 头部不完整');
    const size = view.getUint32(position, true);
    position += 4;
    if (position + size > bytes.length) throw new Error('EXR 属性不完整');

    const dataPosition = position;
    position += size;

    if (name.value === 'dataWindow' && type.value === 'box2i' && size >= 16) {
      attributes.dataWindow = {
        xMin: view.getInt32(dataPosition, true),
        yMin: view.getInt32(dataPosition + 4, true),
        xMax: view.getInt32(dataPosition + 8, true),
        yMax: view.getInt32(dataPosition + 12, true),
      };
    } else if (name.value === 'channels' && type.value === 'chlist') {
      attributes.channels = parseChannels(bytes, view, dataPosition, dataPosition + size);
    } else if (name.value === 'compression' && type.value === 'compression' && size >= 1) {
      attributes.compression = bytes[dataPosition];
    }
  }

  if (!attributes.dataWindow) throw new Error('EXR 缺少 dataWindow 属性');
  if (!attributes.channels || !attributes.channels.length) throw new Error('EXR 缺少 channels 属性');
  if (attributes.compression !== 0) {
    throw new Error('当前仅支持未压缩扫描线 EXR，请使用压缩方式为 NONE 的文件');
  }

  const { xMin, yMin, xMax, yMax } = attributes.dataWindow;
  const width = xMax - xMin + 1;
  const height = yMax - yMin + 1;
  if (width <= 0 || height <= 0) throw new Error('EXR 图像尺寸无效');

  const offsets = [];
  for (let i = 0; i < height; i++) {
    const entry = position + i * 8;
    if (entry + 8 > bytes.length) throw new Error('EXR 偏移表不完整');
    const low = view.getUint32(entry, true);
    const high = view.getUint32(entry + 4, true);
    const offset = low + high * 0x100000000;
    if (!Number.isSafeInteger(offset)) throw new Error('EXR 偏移超出支持范围');
    offsets.push(offset);
  }

  const out = new Float32Array(width * height * 4);
  out.fill(1);

  for (let i = 0; i < height; i++) {
    const offset = offsets[i];
    if (offset + 8 > bytes.length) throw new Error('EXR 扫描线块不完整');
    const y = view.getInt32(offset, true);
    const dataSize = view.getUint32(offset + 4, true);
    const dataStart = offset + 8;
    if (dataStart + dataSize > bytes.length) throw new Error('EXR 扫描线数据不完整');

    const row = y - yMin;
    if (row < 0 || row >= height) throw new Error('EXR 扫描线行号无效');

    let channelPosition = dataStart;
    for (const channel of attributes.channels) {
      const bytesPerSample = channel.pixelType === 1 ? 2 : 4;
      const needed = width * bytesPerSample;
      if (channelPosition + needed > dataStart + dataSize) throw new Error('EXR 扫描线数据不完整');

      const target = channelIndex(channel.name);
      for (let x = 0; x < width; x++) {
        const value = channel.pixelType === 1
          ? halfToFloat(view.getUint16(channelPosition + x * 2, true))
          : view.getFloat32(channelPosition + x * 4, true);
        if (target >= 0) out[(row * width + x) * 4 + target] = value;
      }
      channelPosition += needed;
    }
  }

  return { width, height, data: out };
}

function readNullTerminated(bytes, start) {
  let end = start;
  while (end < bytes.length && bytes[end] !== 0) end++;
  if (end >= bytes.length) throw new Error('EXR 字符串未终止');
  return {
    value: new TextDecoder().decode(bytes.subarray(start, end)),
    next: end + 1,
  };
}

function parseChannels(bytes, view, start, end) {
  const channels = [];
  let position = start;
  while (position < end) {
    const name = readNullTerminated(bytes, position);
    if (!name.value) break;
    position = name.next + 16;

    if (position > end) throw new Error('EXR 通道属性不完整');
    const pixelType = view.getInt32(name.next, true);
    if (pixelType !== 1 && pixelType !== 2) {
      throw new Error('仅支持 HALF/FLOAT 类型的 EXR 通道');
    }
    channels.push({ name: name.value, pixelType });
  }

  if (!['R', 'G', 'B'].every((name) => channels.some((channel) => channel.name === name))) {
    throw new Error('EXR 缺少 RGB 通道');
  }
  return channels;
}

function channelIndex(name) {
  switch (name) {
    case 'R': return 0;
    case 'G': return 1;
    case 'B': return 2;
    case 'A': return 3;
    default: return -1;
  }
}

function halfToFloat(half) {
  const sign = half & 0x8000 ? -1 : 1;
  const exponent = (half >> 10) & 0x1f;
  const fraction = half & 0x3ff;
  if (exponent === 0) return sign * Math.pow(2, -14) * (fraction / 1024);
  if (exponent === 31) return fraction ? NaN : sign * Infinity;
  return sign * Math.pow(2, exponent - 15) * (1 + fraction / 1024);
}
