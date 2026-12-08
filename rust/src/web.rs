//! Web front end: a web-sys canvas plus file input / drag-and-drop loading.
//! The browser drives rendering through requestAnimationFrame; all image and
//! spherical math is reused from `core`.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    CanvasRenderingContext2d, Document, Event, File, HtmlCanvasElement,
    HtmlInputElement, ImageData, MouseEvent, WheelEvent,
};

use crate::core::{self, Panorama, Viewer};

struct State {
    panorama: Option<Panorama>,
    viewer: Viewer,
    buffer: Vec<u32>,
}

thread_local! {
    static STATE: RefCell<Option<Rc<RefCell<State>>>> = const { RefCell::new(None) };
}

#[wasm_bindgen]
pub fn load_from_url_bytes(bytes: &[u8], name: &str) {
    let state = STATE.with(|s| s.borrow().clone());
    match state {
        Some(state) => load_bytes(bytes, name, state),
        None => web_sys::console::error_1(&"state not ready".into()),
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    web_sys::console::log_1(&"[panorama-viewer] wasm front end starting".into());

    let document = web_sys::window().unwrap().document().unwrap();
    let state = Rc::new(RefCell::new(State {
        panorama: None,
        viewer: Viewer::new(),
        buffer: Vec::new(),
    }));
    STATE.with(|s| *s.borrow_mut() = Some(state.clone()));

    build_ui(&document, &state);
}

fn build_ui(document: &Document, state: &Rc<RefCell<State>>) {
    let body = document.body().unwrap();

    let info = document.create_element("div").unwrap();
    info.set_inner_html(
        "<b style=\"font:14px system-ui\">全景浏览器 (WASM)</b><br>\
         <span style=\"font:12px system-ui;color:#555\">\
         选择/拖入/URL 参数加载 2:1 等距柱状 JPG/PNG/HDR/EXR · 拖拽旋转 · 滚轮缩放 · 方向键旋转 · [ ] 曝光 · 空格自动旋转 · R 重置\
         </span>",
    );
    body.append_child(&info).unwrap();

    let input: HtmlInputElement = document
        .create_element("input")
        .unwrap()
        .dyn_into()
        .unwrap();
    input.set_type("file");
    input.set_accept(".jpg,.jpeg,.png,.hdr,.exr");
    body.append_child(&input).unwrap();

    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .unwrap()
        .dyn_into()
        .unwrap();
    canvas
        .set_attribute(
            "style",
            "width:100%;max-width:1280px;display:block;cursor:grab;",
        )
        .unwrap();
    body.append_child(&canvas).unwrap();

    let ctx: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();

    // ---- file loading -----------------------------------------------------
    let state_input = state.clone();
    let input_for_cb = input.clone();
    let on_file = Closure::wrap(Box::new(move |_: Event| {
        if let Some(file) = input_for_cb.files().and_then(|f| f.get(0)) {
            load_file(file, state_input.clone());
        }
    }) as Box<dyn FnMut(Event)>);
    input.add_event_listener_with_callback("change", on_file.as_ref().unchecked_ref()).unwrap();
    on_file.forget();

    let state_drop = state.clone();
    let on_drop = Closure::wrap(Box::new(move |e: Event| {
        e.prevent_default();
        let drag: web_sys::DragEvent = e.unchecked_into();
        if let Some(file) = drag.data_transfer().and_then(|d| d.files()).and_then(|f| f.get(0)) {
            load_file(file, state_drop.clone());
        }
    }) as Box<dyn FnMut(Event)>);
    canvas
        .add_event_listener_with_callback("drop", on_drop.as_ref().unchecked_ref())
        .unwrap();
    on_drop.forget();

    let on_dragover = Closure::wrap(Box::new(|e: Event| e.prevent_default()) as Box<dyn FnMut(Event)>);
    canvas
        .add_event_listener_with_callback("dragover", on_dragover.as_ref().unchecked_ref())
        .unwrap();
    on_dragover.forget();

    // ---- pointer interaction ----------------------------------------------
    let state_drag = state.clone();
    let on_down = Closure::wrap(Box::new(move |e: MouseEvent| {
        let mut s = state_drag.borrow_mut();
        s.viewer.dragging = true;
        s.viewer.last_mouse = Some((e.client_x() as f32, e.client_y() as f32));
    }) as Box<dyn FnMut(MouseEvent)>);
    canvas
        .add_event_listener_with_callback("mousedown", on_down.as_ref().unchecked_ref())
        .unwrap();
    on_down.forget();

    let state_move = state.clone();
    let on_move = Closure::wrap(Box::new(move |e: MouseEvent| {
        let mut s = state_move.borrow_mut();
        if !s.viewer.dragging {
            return;
        }
        let pos = (e.client_x() as f32, e.client_y() as f32);
        if let Some((lx, ly)) = s.viewer.last_mouse {
            s.viewer.drag_by(pos.0 - lx, pos.1 - ly);
        }
        s.viewer.last_mouse = Some(pos);
    }) as Box<dyn FnMut(MouseEvent)>);
    canvas
        .add_event_listener_with_callback("mousemove", on_move.as_ref().unchecked_ref())
        .unwrap();
    on_move.forget();

    let state_up = state.clone();
    let on_up = Closure::wrap(Box::new(move |_: MouseEvent| {
        let mut s = state_up.borrow_mut();
        s.viewer.dragging = false;
        s.viewer.last_mouse = None;
    }) as Box<dyn FnMut(MouseEvent)>);
    web_sys::window()
        .unwrap()
        .add_event_listener_with_callback("mouseup", on_up.as_ref().unchecked_ref())
        .unwrap();
    on_up.forget();

    let state_wheel = state.clone();
    let on_wheel = Closure::wrap(Box::new(move |e: WheelEvent| {
        e.prevent_default();
        state_wheel.borrow_mut().viewer.zoom((-e.delta_y() / 100.0) as f32);
    }) as Box<dyn FnMut(WheelEvent)>);
    canvas
        .add_event_listener_with_callback("wheel", on_wheel.as_ref().unchecked_ref())
        .unwrap();
    on_wheel.forget();

    let state_key = state.clone();
    let on_key = Closure::wrap(Box::new(move |e: web_sys::KeyboardEvent| {
        let mut s = state_key.borrow_mut();
        match e.key().as_str() {
            "ArrowLeft" => s.viewer.yaw += 0.09,
            "ArrowRight" => s.viewer.yaw -= 0.09,
            "ArrowUp" => {
                s.viewer.pitch = (s.viewer.pitch + 0.09)
                    .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
            }
            "ArrowDown" => {
                s.viewer.pitch = (s.viewer.pitch - 0.09)
                    .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
            }
            "+" | "=" => s.viewer.zoom(1.0),
            "-" | "_" => s.viewer.zoom(-1.0),
            "[" => {
                if let Some(p) = s.panorama.as_mut() {
                    p.adjust_exposure(1.0 / 1.25);
                }
            }
            "]" => {
                if let Some(p) = s.panorama.as_mut() {
                    p.adjust_exposure(1.25);
                }
            }
            " " => s.viewer.auto_rotate = !s.viewer.auto_rotate,
            "r" | "R" => s.viewer.reset(),
            _ => return,
        }
        e.prevent_default();
    }) as Box<dyn FnMut(web_sys::KeyboardEvent)>);
    web_sys::window()
        .unwrap()
        .add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref())
        .unwrap();
    on_key.forget();

    // ---- animation loop ----------------------------------------------------
    let raf_state = state.clone();
    let f = Rc::new(RefCell::new(None::<Closure<dyn FnMut()>>));
    let g = f.clone();
    *g.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        {
            let mut s = raf_state.borrow_mut();
            render_frame(&canvas, &ctx, &mut s);
        }
        request_animation_frame(f.borrow().as_ref().unwrap());
    }) as Box<dyn FnMut()>));
    request_animation_frame(g.borrow().as_ref().unwrap());
}

fn load_bytes(bytes: &[u8], name: &str, state: Rc<RefCell<State>>) {
    match core::load_from_bytes(bytes, name) {
        Ok(pano) => {
            let (w, h) = pano.dimensions();
            web_sys::console::log_1(
                &format!("[panorama-viewer] {}x{}, exposure {:.2}", w, h, pano.exposure()).into(),
            );
            state.borrow_mut().panorama = Some(pano);
        }
        Err(err) => {
            web_sys::console::error_1(&format!("decode failed: {err}").into());
        }
    }
}

fn load_file(file: File, state: Rc<RefCell<State>>) {
    let reader = web_sys::FileReader::new().unwrap();
    let reader_for_cb = reader.clone();
    let reader_onload = {
        let state = state.clone();
        let name = file.name();
        Closure::once(Box::new(move || {
            let result = reader_for_cb.result().unwrap();
            let bytes = Uint8Array::new(&result).to_vec();
            load_bytes(&bytes, &name, state);
        }) as Box<dyn FnOnce()>)
    };
    reader.set_onload(Some(reader_onload.as_ref().unchecked_ref()));
    reader.read_as_array_buffer(&file).unwrap();
    reader_onload.forget();
}

fn render_frame(canvas: &HtmlCanvasElement, ctx: &CanvasRenderingContext2d, state: &mut State) {
    let Some(pano) = state.panorama.as_ref() else {
        return;
    };
    let viewer = &mut state.viewer;
    let buffer = &mut state.buffer;
    let css_w = canvas.client_width().max(1) as u32;
    let css_h = ((css_w as f32) / 1.6).round().max(1.0) as u32;
    let (bw, bh) = core::buffer_size(css_w, css_h);
    if canvas.width() != bw {
        canvas.set_width(bw);
    }
    if canvas.height() != bh {
        canvas.set_height(bh);
    }
    viewer.set_buffer_size(bw, bh);
    if viewer.auto_rotate {
        viewer.yaw -= 0.0025;
    }

    buffer.resize((bw as usize) * (bh as usize), 0);
    core::render_panorama(&pano.display, buffer, bw, bh, viewer.yaw, viewer.pitch, viewer.fov);

    // softbuffer layout is 0x00RRGGBB -> convert to RGBA bytes for ImageData.
    let mut rgba = vec![0u8; buffer.len() * 4];
    for (dst, src) in rgba.chunks_exact_mut(4).zip(buffer.iter()) {
        dst[0] = (src >> 16) as u8;
        dst[1] = (src >> 8) as u8;
        dst[2] = *src as u8;
        dst[3] = 255;
    }
    let image = ImageData::new_with_u8_clamped_array_and_sh(
        wasm_bindgen::Clamped(&rgba),
        bw,
        bh,
    )
    .unwrap();
    ctx.put_image_data(&image, 0.0, 0.0).unwrap();
}

fn request_animation_frame(f: &Closure<dyn FnMut()>) {
    web_sys::window()
        .unwrap()
        .request_animation_frame(f.as_ref().unchecked_ref())
        .unwrap();
}

