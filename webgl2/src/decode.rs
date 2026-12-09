use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, ImageBitmap, Response};
use wasm_bindgen::JsCast;

/// Browser-native decode path. JPEG/PNG decoding happens off the WASM main
/// thread and the decoded result goes straight into a WebGL texture.
pub async fn load_url(url: &str) -> Result<ImageBitmap, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;

    let response = JsFuture::from(window.fetch_with_str(url))
        .await?
        .dyn_into::<Response>()?;
    if !response.ok() {
        return Err(JsValue::from_str(&format!("HTTP {}", response.status())));
    }

    let blob = JsFuture::from(response.blob()?)
        .await?
        .dyn_into::<Blob>()?;
    let bitmap = JsFuture::from(window.create_image_bitmap_with_blob(&blob)?)
        .await?
        .dyn_into::<ImageBitmap>()?;

    Ok(bitmap)
}
