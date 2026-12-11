struct Uniforms {
    yaw: f32,
    pitch: f32,
    fov: f32,
    aspect: f32,
    mode: f32,
    photo_zoom: f32,
    pan_x: f32,
    pan_y: f32,
    image_aspect: f32,
    view_width: f32,
    view_height: f32,
    pad2: f32,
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

fn photo_uv(in_uv: vec2<f32>) -> vec2<f32> {
    let fit_x = min(u.image_aspect / u.aspect, 1.0);
    let fit_y = min(u.aspect / u.image_aspect, 1.0);
    let fitted = vec2<f32>(
        (in_uv.x - 0.5) / fit_x + 0.5,
        (0.5 - in_uv.y) / fit_y + 0.5,
    );
    // pan 以屏幕像素为单位；按适配比例换算到纹理 uv，使鼠标位移与图像位移 1:1。
    let pan_u = u.pan_x / max(fit_x * u.view_width, 1.0);
    let pan_v = u.pan_y / max(fit_y * u.view_height, 1.0);
    return (fitted - vec2<f32>(0.5 + pan_u, 0.5 + pan_v)) / u.photo_zoom + vec2<f32>(0.5, 0.5);
}

@fragment
fn fs(in: VertexOut) -> @location(0) vec4<f32> {
    if (u.mode > 0.5) {
        let uv = photo_uv(in.uv);
        let inside = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
        if (!inside) {
            return vec4<f32>(0.015, 0.027, 0.055, u.pad2);
        }
        let color = textureSampleLevel(tex, samp, uv, 0.0);
        return vec4<f32>(color.rgb, color.a * u.pad2);
    }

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
    let color = textureSample(tex, samp, coord);
    return vec4<f32>(color.rgb, color.a * u.pad2);
}
