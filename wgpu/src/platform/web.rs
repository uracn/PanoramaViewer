use std::cell::RefCell;

use wasm_bindgen::{prelude::*, JsCast};
use web_sys::HtmlCanvasElement;

use crate::core::{
    decode::decode_rgba,
    state::{ViewMode, ViewerState},
};
use crate::renderer::{create_instance, create_surface, CompareMode, Renderer};

thread_local! {
    static STATE: RefCell<ViewerState> = RefCell::new(ViewerState::default());
    static RENDERER: RefCell<Option<Renderer<'static>>> = const { RefCell::new(None) };
}

fn js_error(message: impl AsRef<str>) -> JsValue {
    JsValue::from_str(message.as_ref())
}

#[wasm_bindgen]
pub async fn init_viewer(canvas_id: &str) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| js_error("无法访问 window"))?;
    let document = window.document().ok_or_else(|| js_error("无法访问 document"))?;
    let element = document
        .get_element_by_id(canvas_id)
        .ok_or_else(|| js_error(format!("找不到画布元素：{canvas_id}")))?;
    let canvas: &'static HtmlCanvasElement = Box::leak(Box::new(
        element
            .dyn_into::<HtmlCanvasElement>()
            .map_err(|_| js_error("元素不是 canvas"))?,
    ));

    let instance = create_instance();
    let surface = create_surface(&instance, canvas)?;
    let renderer = Renderer::new(
        &instance,
        surface,
        canvas.client_width().max(1) as u32,
        canvas.client_height().max(1) as u32,
    )
    .await
    .map_err(js_error)?;

    RENDERER.with(|slot| *slot.borrow_mut() = Some(renderer));
    Ok(())
}

#[wasm_bindgen]
pub fn resize_viewer(width: u32, height: u32) {
    RENDERER.with(|slot| {
        if let Some(renderer) = slot.borrow_mut().as_mut() {
            renderer.resize(width, height);
        }
    });
    STATE.with(|slot| slot.borrow_mut().dirty = true);
}

#[wasm_bindgen]
pub fn load_bytes(data: &[u8], name: &str) -> Result<(), JsValue> {
    let image = decode_rgba(data, name).map_err(js_error)?;
    upload(image.pixels, image.width, image.height)
}

#[wasm_bindgen]
pub fn load_rgba(data: &[u8], width: u32, height: u32) -> Result<(), JsValue> {
    upload(data.to_vec(), width, height)
}

fn upload(pixels: Vec<u8>, width: u32, height: u32) -> Result<(), JsValue> {
    RENDERER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let renderer = slot
            .as_mut()
            .ok_or_else(|| js_error("渲染器尚未初始化"))?;
        renderer
            .upload_rgba(&pixels, width, height)
            .map_err(js_error)
    })?;
    STATE.with(|slot| {
        let mut state = slot.borrow_mut();
        state.set_mode(ViewMode::for_aspect(width, height));
        state.dirty = true;
    });
    Ok(())
}

#[wasm_bindgen]
pub fn upload_compare_rgba(data: &[u8], width: u32, height: u32) -> Result<(), JsValue> {
    RENDERER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let renderer = slot
            .as_mut()
            .ok_or_else(|| js_error("渲染器尚未初始化"))?;
        renderer
            .upload_compare_rgba(data, width, height)
            .map_err(js_error)
    })?;
    STATE.with(|slot| slot.borrow_mut().dirty = true);
    Ok(())
}

#[wasm_bindgen]
pub fn set_compare_mode(mode: u32) {
    let mode = match mode {
        1 => CompareMode::Split,
        2 => CompareMode::Overlay,
        _ => CompareMode::Off,
    };
    RENDERER.with(|slot| {
        if let Some(renderer) = slot.borrow_mut().as_mut() {
            renderer.set_compare_mode(mode);
        }
    });
    STATE.with(|slot| slot.borrow_mut().dirty = true);
}

#[wasm_bindgen]
pub fn compare_mode() -> u32 {
    RENDERER.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|renderer| match renderer.compare_mode() {
                CompareMode::Off => 0,
                CompareMode::Split => 1,
                CompareMode::Overlay => 2,
            })
            .unwrap_or(0)
    })
}

#[wasm_bindgen]
pub fn clear_compare() {
    RENDERER.with(|slot| {
        if let Some(renderer) = slot.borrow_mut().as_mut() {
            renderer.clear_compare();
        }
    });
    STATE.with(|slot| slot.borrow_mut().dirty = true);
}

#[wasm_bindgen]
pub fn set_view_mode(mode: u32) {
    STATE.with(|slot| slot.borrow_mut().set_mode(ViewMode::from_u32(mode)));
}

#[wasm_bindgen]
pub fn view_mode() -> u32 {
    STATE.with(|slot| slot.borrow().mode.as_u32())
}

#[wasm_bindgen]
pub fn current_aspect() -> f32 {
    RENDERER.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|renderer| renderer.image_aspect())
            .unwrap_or(1.0)
    })
}

#[wasm_bindgen]
pub fn drag_by(dx: f32, dy: f32) {
    STATE.with(|slot| slot.borrow_mut().drag_by(dx, dy));
}

#[wasm_bindgen]
pub fn zoom_steps(steps: f32) {
    STATE.with(|slot| slot.borrow_mut().zoom(steps));
}

#[wasm_bindgen]
pub fn zoom_by_ratio(ratio: f32) {
    STATE.with(|slot| slot.borrow_mut().zoom_by_ratio(ratio));
}

#[wasm_bindgen]
pub fn reset_view() {
    STATE.with(|slot| slot.borrow_mut().reset());
}

#[wasm_bindgen]
pub fn toggle_auto_rotate() {
    STATE.with(|slot| slot.borrow_mut().toggle_auto_rotate());
}

#[wasm_bindgen]
pub fn render_frame() -> Result<(), JsValue> {
    let mut state = STATE.with(|slot| slot.borrow_mut().clone());
    RENDERER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let renderer = slot
            .as_mut()
            .ok_or_else(|| js_error("渲染器尚未初始化"))?;
        renderer.render(&mut state).map_err(js_error)
    })?;
    STATE.with(|slot| *slot.borrow_mut() = state);
    Ok(())
}
