use js_sys::Float32Array;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{
    HtmlCanvasElement, ImageBitmap, WebGl2RenderingContext, WebGlProgram, WebGlShader,
};

use crate::state::App;

const VERTEX_SHADER: &str = r#"#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = a_pos * 0.5 + 0.5;
  gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 300 es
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
"#;

fn compile_shader(gl: &WebGl2RenderingContext, kind: u32, source: &str) -> Result<WebGlShader, JsValue> {
    let shader = gl
        .create_shader(kind)
        .ok_or_else(|| JsValue::from_str("create_shader failed"))?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    let ok = gl
        .get_shader_parameter(&shader, WebGl2RenderingContext::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false);
    if ok {
        Ok(shader)
    } else {
        let msg = gl
            .get_shader_info_log(&shader)
            .unwrap_or_else(|| "unknown shader compile error".to_string());
        Err(JsValue::from_str(&msg))
    }
}

fn link_program(gl: &WebGl2RenderingContext, vs: &WebGlShader, fs: &WebGlShader) -> Result<WebGlProgram, JsValue> {
    let program = gl
        .create_program()
        .ok_or_else(|| JsValue::from_str("create_program failed"))?;
    gl.attach_shader(&program, vs);
    gl.attach_shader(&program, fs);
    gl.link_program(&program);
    let ok = gl
        .get_program_parameter(&program, WebGl2RenderingContext::LINK_STATUS)
        .as_bool()
        .unwrap_or(false);
    if ok {
        Ok(program)
    } else {
        let msg = gl
            .get_program_info_log(&program)
            .unwrap_or_else(|| "unknown program link error".to_string());
        Err(JsValue::from_str(&msg))
    }
}

pub fn create(canvas: &HtmlCanvasElement) -> Result<App, JsValue> {
    let gl = canvas
        .get_context("webgl2")?
        .ok_or_else(|| JsValue::from_str("WebGL2 is not available"))?
        .dyn_into::<WebGl2RenderingContext>()?;

    let vs = compile_shader(&gl, WebGl2RenderingContext::VERTEX_SHADER, VERTEX_SHADER)?;
    let fs = compile_shader(&gl, WebGl2RenderingContext::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
    let program = link_program(&gl, &vs, &fs)?;
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));

    let buffer = gl
        .create_buffer()
        .ok_or_else(|| JsValue::from_str("create_buffer failed"))?;
    gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&buffer));
    let triangle = Float32Array::from(&[-1.0_f32, -1.0, 3.0, -1.0, -1.0, 3.0][..]);
    gl.buffer_data_with_array_buffer_view(
        WebGl2RenderingContext::ARRAY_BUFFER,
        triangle.unchecked_ref(),
        WebGl2RenderingContext::STATIC_DRAW,
    );

    let texture = gl
        .create_texture()
        .ok_or_else(|| JsValue::from_str("create_texture failed"))?;
    gl.bind_texture(WebGl2RenderingContext::TEXTURE_2D, Some(&texture));
    gl.pixel_storei(WebGl2RenderingContext::UNPACK_FLIP_Y_WEBGL, 0);
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_MIN_FILTER,
        WebGl2RenderingContext::LINEAR as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_MAG_FILTER,
        WebGl2RenderingContext::LINEAR as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_WRAP_S,
        WebGl2RenderingContext::REPEAT as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_WRAP_T,
        WebGl2RenderingContext::CLAMP_TO_EDGE as i32,
    );

    gl.use_program(Some(&program));
    let pos_loc = gl.get_attrib_location(&program, "a_pos");
    if pos_loc < 0 {
        return Err(JsValue::from_str("attribute a_pos not found"));
    }
    gl.enable_vertex_attrib_array(pos_loc as u32);
    gl.vertex_attrib_pointer_with_i32(pos_loc as u32, 2, WebGl2RenderingContext::FLOAT, false, 0, 0);

    let u_tex = gl.get_uniform_location(&program, "u_tex");
    let u_yaw = gl.get_uniform_location(&program, "u_yaw");
    let u_pitch = gl.get_uniform_location(&program, "u_pitch");
    let u_fov = gl.get_uniform_location(&program, "u_fov");
    let u_aspect = gl.get_uniform_location(&program, "u_aspect");

    Ok(App::new(
        gl, program, texture, buffer, u_tex, u_yaw, u_pitch, u_fov, u_aspect,
    ))
}

pub fn upload_bitmap(app: &mut App, bitmap: &ImageBitmap) -> Result<(), JsValue> {
    let gl = &app.gl;
    gl.bind_texture(WebGl2RenderingContext::TEXTURE_2D, Some(&app.texture));
    gl.tex_image_2d_with_u32_and_u32_and_image_bitmap(
        WebGl2RenderingContext::TEXTURE_2D,
        0,
        WebGl2RenderingContext::RGBA as i32,
        WebGl2RenderingContext::RGBA,
        WebGl2RenderingContext::UNSIGNED_BYTE,
        bitmap,
    )?;
    app.tex_w = bitmap.width();
    app.tex_h = bitmap.height();
    app.dirty = true;
    Ok(())
}

pub fn draw(app: &mut App, canvas: &HtmlCanvasElement) {
    let w = canvas.client_width().max(1) as u32;
    let h = canvas.client_height().max(1) as u32;
    if canvas.width() != w || canvas.height() != h {
        canvas.set_width(w);
        canvas.set_height(h);
        app.gl.viewport(0, 0, w as i32, h as i32);
        app.dirty = true;
    }

    if app.auto_rotate {
        app.yaw -= 0.0025;
        app.dirty = true;
    }
    if !app.dirty || app.tex_w == 0 {
        return;
    }

    let gl = &app.gl;
    gl.use_program(Some(&app.program));
    gl.active_texture(WebGl2RenderingContext::TEXTURE0);
    gl.bind_texture(WebGl2RenderingContext::TEXTURE_2D, Some(&app.texture));
    gl.uniform1i(app.u_tex.as_ref(), 0);
    gl.uniform1f(app.u_yaw.as_ref(), app.yaw);
    gl.uniform1f(app.u_pitch.as_ref(), app.pitch);
    gl.uniform1f(app.u_fov.as_ref(), app.fov);
    gl.uniform1f(app.u_aspect.as_ref(), w as f32 / h as f32);
    gl.draw_arrays(WebGl2RenderingContext::TRIANGLES, 0, 3);
    app.dirty = false;
}
