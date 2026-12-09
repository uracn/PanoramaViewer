//! WebGL2 panorama viewer core.
//!
//! Rust owns decoding, texture upload, interaction state and the frame loop.
//! Per-pixel spherical sampling is performed by the GPU in WebGL2.

mod decode;
mod renderer;
mod state;

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent, WheelEvent};

use crate::state::App;

thread_local! {
    static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) };
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let document = web_sys::window()
        .ok_or_else(|| JsValue::from_str("no window"))?
        .document()
        .ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas = document
        .get_element_by_id("view")
        .ok_or_else(|| JsValue::from_str("canvas #view not found"))?
        .dyn_into::<HtmlCanvasElement>()?;

    let app = Rc::new(RefCell::new(renderer::create(&canvas)?));
    APP.with(|slot| *slot.borrow_mut() = Some(app.clone()));

    install_events(&canvas, &app)?;
    start_frame_loop(&canvas);
    Ok(())
}

#[wasm_bindgen]
pub async fn load_from_url(url: String) -> Result<(), JsValue> {
    let bitmap = decode::load_url(&url).await?;
    APP.with(|slot| match slot.borrow().as_ref() {
        Some(app) => renderer::upload_bitmap(&mut app.borrow_mut(), &bitmap),
        None => Err(JsValue::from_str("renderer not ready")),
    })
}

fn install_events(canvas: &HtmlCanvasElement, app: &Rc<RefCell<App>>) -> Result<(), JsValue> {
    let down_app = app.clone();
    let on_down = Closure::wrap(Box::new(move |e: MouseEvent| {
        let mut a = down_app.borrow_mut();
        a.dragging = true;
        a.last_mouse = Some((e.client_x() as f32, e.client_y() as f32));
    }) as Box<dyn FnMut(MouseEvent)>);
    canvas.add_event_listener_with_callback("mousedown", on_down.as_ref().unchecked_ref())?;
    on_down.forget();

    let move_app = app.clone();
    let on_move = Closure::wrap(Box::new(move |e: MouseEvent| {
        let mut a = move_app.borrow_mut();
        if !a.dragging {
            return;
        }
        let pos = (e.client_x() as f32, e.client_y() as f32);
        if let Some((lx, ly)) = a.last_mouse {
            a.drag_by(pos.0 - lx, pos.1 - ly);
        }
        a.last_mouse = Some(pos);
    }) as Box<dyn FnMut(MouseEvent)>);
    canvas.add_event_listener_with_callback("mousemove", on_move.as_ref().unchecked_ref())?;
    on_move.forget();

    let up_app = app.clone();
    let on_up = Closure::wrap(Box::new(move |_: MouseEvent| {
        let mut a = up_app.borrow_mut();
        a.dragging = false;
        a.last_mouse = None;
    }) as Box<dyn FnMut(MouseEvent)>);
    web_sys::window()
        .ok_or_else(|| JsValue::from_str("no window"))?
        .add_event_listener_with_callback("mouseup", on_up.as_ref().unchecked_ref())?;
    on_up.forget();

    let wheel_app = app.clone();
    let on_wheel = Closure::wrap(Box::new(move |e: WheelEvent| {
        e.prevent_default();
        wheel_app.borrow_mut().zoom((-e.delta_y() / 100.0) as f32);
    }) as Box<dyn FnMut(WheelEvent)>);
    canvas.add_event_listener_with_callback("wheel", on_wheel.as_ref().unchecked_ref())?;
    on_wheel.forget();

    let key_app = app.clone();
    let on_key = Closure::wrap(Box::new(move |e: KeyboardEvent| {
        let mut a = key_app.borrow_mut();
        match e.key().as_str() {
            "ArrowLeft" => a.yaw += 0.09,
            "ArrowRight" => a.yaw -= 0.09,
            "ArrowUp" => a.pitch = (a.pitch + 0.09).clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2),
            "ArrowDown" => a.pitch = (a.pitch - 0.09).clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2),
            "+" | "=" => a.zoom(1.0),
            "-" | "_" => a.zoom(-1.0),
            " " => {
                a.auto_rotate = !a.auto_rotate;
                a.dirty = true;
            }
            "r" | "R" => a.reset(),
            _ => return,
        }
        e.prevent_default();
    }) as Box<dyn FnMut(KeyboardEvent)>);
    web_sys::window()
        .ok_or_else(|| JsValue::from_str("no window"))?
        .add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref())?;
    on_key.forget();

    Ok(())
}

fn start_frame_loop(canvas: &HtmlCanvasElement) {
    let frame = Rc::new(RefCell::new(None::<Closure<dyn FnMut()>>));
    let holder = frame.clone();
    let target = canvas.clone();
    *holder.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        APP.with(|slot| {
            if let Some(app) = slot.borrow().as_ref() {
                renderer::draw(&mut app.borrow_mut(), &target);
            }
        });
        request_animation_frame(frame.borrow().as_ref().unwrap());
    }) as Box<dyn FnMut()>));
    request_animation_frame(holder.borrow().as_ref().unwrap());
}

fn request_animation_frame(callback: &Closure<dyn FnMut()>) {
    if let Some(window) = web_sys::window() {
        let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
    }
}
