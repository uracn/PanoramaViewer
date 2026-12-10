struct Uniforms {
    yaw: f32,
    pitch: f32,
    fov: f32,
    aspect: f32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var tex: texture_2d<f32>;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) index: u32) -> VertexOut {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    let clip = p * 2.0 - vec2<f32>(1.0, 1.0);
    var out: VertexOut;
    out.position = vec4<f32>(clip, 0.0, 1.0);
    out.uv = p;
    return out;
}

@fragment
fn fs(in: VertexOut) -> @location(0) vec4<f32> {
    let ndc = in.uv * 2.0 - 1.0;
    let tan_half = tan(u.fov * 0.5);
    let rx = ndc.x * u.aspect * tan_half;
    let ry = ndc.y * tan_half;
    let inv_len = inverseSqrt(1.0 + rx * rx + ry * ry);

    let nx = rx * inv_len;
    let ny = ry * inv_len;
    let nz = -inv_len;

    let cp = cos(u.pitch);
    let sp = sin(u.pitch);
    let y1 = ny * cp - nz * sp;
    let z1 = ny * sp + nz * cp;

    let cy = cos(u.yaw);
    let sy = sin(u.yaw);
    let x2 = nx * cy + z1 * sy;
    let z2 = -nx * sy + z1 * cy;

    let lon = atan2(x2, -z2);
    let lat = asin(clamp(y1, -1.0, 1.0));
    let coord = vec2<f32>(
        fract(lon / 6.283185307179586 + 0.5),
        clamp(0.5 - lat / 3.141592653589793, 0.0, 0.999999),
    );
    return textureSample(tex, samp, coord);
}
