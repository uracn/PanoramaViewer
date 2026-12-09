//! Web front end: a web-sys canvas plus file input / drag-and-drop loading.
//! The browser drives rendering through requestAnimationFrame; all image and
//! spherical math is reused from `core`.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Uint8Array, Uint8ClampedArray};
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
    rgba: Vec<u8>,
    /// JS typed array shared with `image`; refilled in place each frame so
    /// no ImageData object is allocated during interaction.
    pixels: Uint8ClampedArray,
    image: ImageData,
    /// Offscreen canvas: render completes here, then a single atomic
    /// drawImage blits to the visible canvas. Prevents tearing when a
    /// full-frame CPU raytrace takes longer than one display frame.
    back: HtmlCanvasElement,
    back_ctx: CanvasRenderingContext2d,
    /// Only re-render when something visible changed. Idle frames must not
    /// burn CPU on a full-screen CPU raytrace.
    dirty: bool,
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
    let back: HtmlCanvasElement = document
        .create_element("canvas")
        .unwrap()
        .dyn_into()
        .unwrap();
    let back_ctx: CanvasRenderingContext2d = back
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    let pixels = Uint8ClampedArray::new_with_length(2 * 2 * 4);
    let image = ImageData::new_with_js_u8_clamped_array_and_sh(&pixels, 2, 2).unwrap();
    let state = Rc::new(RefCell::new(State {
        panorama: None,
        viewer: Viewer::new(),
        rgba: vec![0; 2 * 2 * 4],
        pixels,
        image,
        back,
        back_ctx,
        dirty: true,
    }));
    STATE.with(|s| *s.borrow_mut() = Some(state.clone()));

    build_ui(&document, &state);
}

fn build_ui(document: &Document, state: &Rc<RefCell<State>>) {
    let body = document.body().unwrap();

    let toolbar = document.create_element("header").unwrap();
    toolbar.set_attribute("class", "toolbar").unwrap();

    let brand = document.create_element("div").unwrap();
    brand.set_attribute("class", "brand").unwrap();
    brand.set_inner_html("全景浏览器 <span class=\"tag\">Rust / WASM</span>");
    toolbar.append_child(&brand).unwrap();

    let input: HtmlInputElement = document
        .create_element("input")
        .unwrap()
        .dyn_into()
        .unwrap();
    input.set_type("file");
    input.set_attribute("accept", ".jpg,.jpeg,.png,.hdr,.exr").unwrap();
    toolbar.append_child(&input).unwrap();

    let hint = document.create_element("span").unwrap();
    hint.set_attribute("class", "hint").unwrap();
    hint.set_text_content(Some(
        "拖拽旋转 · 滚轮缩放 · 方向键旋转 · [ ] 曝光 · 空格自动旋转 · R 重置",
    ));
    toolbar.append_child(&hint).unwrap();

    let status = document.create_element("span").unwrap();
    status.set_attribute("id", "status").unwrap();
    status.set_attribute("class", "status").unwrap();
    status.set_text_content(Some("加载中…"));
    toolbar.append_child(&status).unwrap();

    body.append_child(&toolbar).unwrap();

    let stage = document.create_element("main").unwrap();
    stage.set_attribute("class", "stage").unwrap();

    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .unwrap()
        .dyn_into()
        .unwrap();
    canvas
        .set_attribute(
            "style",
            "display:block;width:100%;height:100%;cursor:grab;touch-action:none;",
        )
        .unwrap();
    stage.append_child(&canvas).unwrap();

    let empty = document.create_element("div").unwrap();
    empty.set_attribute("id", "empty-state").unwrap();
    empty.set_attribute("class", "empty-state").unwrap();
    empty.set_inner_html(
        "<div class=\"empty-icon\">◉</div>\
         <div class=\"empty-title\">尚未加载全景图</div>\
         <div class=\"empty-sub\">点击“选择文件”，或将 2:1 等距柱状图片拖到这里<br>\
         也可在网址后添加 <code>?pano=图片地址</code></div>",
    );
    stage.append_child(&empty).unwrap();

    let badge = document.create_element("div").unwrap();
    badge.set_attribute("class", "badge").unwrap();
    badge.set_text_content(Some("等距柱状全景 · 纯 CPU 渲染"));
    stage.append_child(&badge).unwrap();

    body.append_child(&stage).unwrap();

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
        s.dirty = true;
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
            s.dirty = true;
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
        s.dirty = true;
    }) as Box<dyn FnMut(MouseEvent)>);
    web_sys::window()
        .unwrap()
        .add_event_listener_with_callback("mouseup", on_up.as_ref().unchecked_ref())
        .unwrap();
    on_up.forget();

    let state_wheel = state.clone();
    let on_wheel = Closure::wrap(Box::new(move |e: WheelEvent| {
        e.prevent_default();
        let mut s = state_wheel.borrow_mut();
        s.viewer.zoom((-e.delta_y() / 100.0) as f32);
        s.dirty = true;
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
                let changed = s.panorama.as_mut().map_or(false, |p| p.adjust_exposure(1.0 / 1.25));
                s.dirty |= changed;
            }
            "]" => {
                let changed = s.panorama.as_mut().map_or(false, |p| p.adjust_exposure(1.25));
                s.dirty |= changed;
            }
            " " => {
                s.viewer.auto_rotate = !s.viewer.auto_rotate;
                s.dirty = true;
            }
            "r" | "R" => {
                s.viewer.reset();
                s.dirty = true;
            }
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

fn set_status(text: &str) {
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        if let Some(el) = document.get_element_by_id("status") {
            el.set_text_content(Some(text));
        }
    }
}

fn hide_empty_state() {
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        if let Some(el) = document.get_element_by_id("empty-state") {
            let _ = el.set_attribute("style", "display:none");
        }
    }
}

fn load_bytes(bytes: &[u8], name: &str, state: Rc<RefCell<State>>) {
    match core::load_from_bytes(bytes, name) {
        Ok(pano) => {
            let (w, h) = pano.dimensions();
            hide_empty_state();
            set_status(&format!("{}  {}×{}", name, w, h));
            web_sys::console::log_1(
                &format!("[panorama-viewer] {}x{}, exposure {:.2}", w, h, pano.exposure()).into(),
            );
            {
                let mut s = state.borrow_mut();
                s.panorama = Some(pano);
                s.dirty = true;
            }
        }
        Err(err) => {
            set_status(&format!("解码失败：{}", err));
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
    let css_w = (canvas.client_width().max(1) as u32).clamp(2, 2560);
    let css_h = (canvas.client_height().max(1) as u32).clamp(2, 1600);
    let interactive = state.viewer.dragging || state.viewer.auto_rotate;
    let (bw, bh) = if interactive {
        core::buffer_size_interactive(css_w, css_h)
    } else {
        core::buffer_size_exact(css_w, css_h)
    };

    let size_changed = state.image.width() != bw || state.image.height() != bh;
    if !state.dirty && !size_changed && !interactive {
        return;
    }

    let Some(pano) = state.panorama.as_ref() else {
        state.dirty = false;
        return;
    };

    if size_changed {
        let len = (bw as usize) * (bh as usize) * 4;
        state.rgba.resize(len, 0);
        state.pixels = Uint8ClampedArray::new_with_length(len as u32);
        state.image =
            ImageData::new_with_js_u8_clamped_array_and_sh(&state.pixels, bw, bh).unwrap();
        state.back.set_width(bw);
        state.back.set_height(bh);
        canvas.set_width(bw);
        canvas.set_height(bh);
        state.back_ctx.set_image_smoothing_enabled(false);
        ctx.set_image_smoothing_enabled(false);
    }

    let viewer = &mut state.viewer;
    viewer.set_buffer_size(bw, bh);
    if viewer.auto_rotate {
        viewer.yaw -= 0.0025;
    }

    core::render_panorama_rgba(
        &pano.display,
        &mut state.rgba,
        bw,
        bh,
        viewer.yaw,
        viewer.pitch,
        viewer.fov,
    );

    // ImageData shares this typed array, so one copy fills the offscreen canvas.
    state.pixels.copy_from(&state.rgba);
    state.back_ctx.put_image_data(&state.image, 0.0, 0.0).unwrap();
    ctx.draw_image_with_html_canvas_element(&state.back, 0.0, 0.0)
        .unwrap();
    state.dirty = false;
}

fn request_animation_frame(f: &Closure<dyn FnMut()>) {
    web_sys::window()
        .unwrap()
        .request_animation_frame(f.as_ref().unchecked_ref())
        .unwrap();
}

