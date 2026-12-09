export const VERTEX_SHADER = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = a_pos * 0.5 + 0.5;
  gl_Position = vec4(a_pos, 0.0, 1.0);
}
`;

export const FRAGMENT_SHADER = `#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_tex;
uniform float u_yaw;
uniform float u_pitch;
uniform float u_fov;
uniform float u_aspect;
out vec4 out_color;

const float PI = 3.141592653589793;
const float TAU = 6.283185307179586;

void main() {
  vec2 ndc = v_uv * 2.0 - 1.0;
  float tan_half = tan(u_fov * 0.5);
  float rx = ndc.x * u_aspect * tan_half;
  float ry = ndc.y * tan_half;
  float inv_len = inversesqrt(1.0 + rx * rx + ry * ry);

  float nx = rx * inv_len;
  float ny = ry * inv_len;
  float nz = -inv_len;

  float cp = cos(u_pitch);
  float sp = sin(u_pitch);
  float y1 = ny * cp - nz * sp;
  float z1 = ny * sp + nz * cp;

  float cy = cos(u_yaw);
  float sy = sin(u_yaw);
  float x2 = nx * cy + z1 * sy;
  float z2 = -nx * sy + z1 * cy;

  float lon = atan(x2, -z2);
  float lat = asin(clamp(y1, -1.0, 1.0));
  float u = fract(lon / TAU + 0.5);
  float v = clamp(0.5 - lat / PI, 0.0, 0.999999);

  out_color = texture(u_tex, vec2(u, v));
}
`;
