import { FRAGMENT_SHADER, VERTEX_SHADER } from './shaders.js';
import { AUTO_ROTATE_STEP } from './state.js';

const MAX_PIXEL_RATIO = 2;
const MAX_RENDER_PIXELS = 4 * 1024 * 1024;
const MAX_RENDER_DIMENSION = 4096;

export class WebGL2Renderer {
  constructor(canvas) {
    const gl = canvas.getContext('webgl2', { alpha: false, antialias: false });
    if (!gl) {
      throw new Error('WebGL2 is not available');
    }

    this.canvas = canvas;
    this.gl = gl;
    this.texW = 0;
    this.texH = 0;

    const vs = compileShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAGMENT_SHADER);
    const program = linkProgram(gl, vs, fs);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    this.program = program;

    this.buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 3, -1, -1, 3]),
      gl.STATIC_DRAW,
    );

    this.texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    gl.useProgram(program);
    const posLoc = gl.getAttribLocation(program, 'a_pos');
    if (posLoc < 0) {
      throw new Error('attribute a_pos not found');
    }
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);

    this.uniforms = {
      tex: gl.getUniformLocation(program, 'u_tex'),
      yaw: gl.getUniformLocation(program, 'u_yaw'),
      pitch: gl.getUniformLocation(program, 'u_pitch'),
      fov: gl.getUniformLocation(program, 'u_fov'),
      aspect: gl.getUniformLocation(program, 'u_aspect'),
    };
  }

  loadBitmap(bitmap) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
    this.texW = bitmap.width;
    this.texH = bitmap.height;
    return { width: this.texW, height: this.texH };
  }

  loadPixels(pixels, width, height) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    this.texW = width;
    this.texH = height;
    return { width, height };
  }

  render(state) {
    const gl = this.gl;
    const canvas = this.canvas;
    const { width: w, height: h } = renderSize(canvas);

    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      gl.viewport(0, 0, w, h);
      state.dirty = true;
    }

    if (state.autoRotate) {
      state.yaw -= AUTO_ROTATE_STEP;
      state.dirty = true;
    }
    if (!state.dirty || this.texW === 0) {
      return;
    }

    gl.useProgram(this.program);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.uniform1i(this.uniforms.tex, 0);
    gl.uniform1f(this.uniforms.yaw, state.yaw);
    gl.uniform1f(this.uniforms.pitch, state.pitch);
    gl.uniform1f(this.uniforms.fov, state.fov);
    gl.uniform1f(this.uniforms.aspect, w / h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    state.dirty = false;
  }
}

function renderSize(canvas) {
  const ratio = Math.min(window.devicePixelRatio || 1, MAX_PIXEL_RATIO);
  let width = Math.max(1, Math.round(canvas.clientWidth * ratio));
  let height = Math.max(1, Math.round(canvas.clientHeight * ratio));

  const scale = Math.min(
    1,
    MAX_RENDER_DIMENSION / Math.max(width, height),
    Math.sqrt(MAX_RENDER_PIXELS / (width * height)),
  );
  if (scale < 1) {
    width = Math.max(1, Math.floor(width * scale));
    height = Math.max(1, Math.floor(height * scale));
  }
  return { width, height };
}

function compileShader(gl, type, source) {
  const shader = gl.createShader(type);
  if (!shader) {
    throw new Error('createShader failed');
  }
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const info = gl.getShaderInfoLog(shader) || 'unknown shader compile error';
    gl.deleteShader(shader);
    throw new Error(info);
  }
  return shader;
}

function linkProgram(gl, vs, fs) {
  const program = gl.createProgram();
  if (!program) {
    throw new Error('createProgram failed');
  }
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const info = gl.getProgramInfoLog(program) || 'unknown program link error';
    gl.deleteProgram(program);
    throw new Error(info);
  }
  return program;
}
