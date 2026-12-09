use std::fs::File;
use std::path::PathBuf;
use std::thread;

use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use tiny_http::{Header, Response, Server};
use wry::WebViewBuilder;

fn find_web_dist() -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(|p| p.to_path_buf());
        while let Some(d) = dir {
            candidates.push(d.join("web-dist"));
            dir = d.parent().map(|p| p.to_path_buf());
        }
    }
    candidates.push(PathBuf::from("web-dist"));
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("web-dist"))
}

fn content_type(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if path.ends_with(".wasm") {
        "application/wasm"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".webmanifest") || path.ends_with(".json") {
        "application/manifest+json"
    } else if path.ends_with(".png") {
        "image/png"
    } else {
        "application/octet-stream"
    }
}

fn serve(web_dist: PathBuf) -> Result<u16, String> {
    let server = Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = server
        .server_addr()
        .to_ip()
        .ok_or_else(|| "no ip addr".to_string())?
        .port();
    let root = web_dist.canonicalize().unwrap_or(web_dist);

    thread::spawn(move || {
        for request in server.incoming_requests() {
            let raw = request.url().split('?').next().unwrap_or("/");
            let rel = raw.trim_start_matches('/');
            if rel.contains("..") {
                let _ = request.respond(Response::from_string("forbidden").with_status_code(403));
                continue;
            }
            let rel = if rel.is_empty() { "index.html" } else { rel };
            let file = root.join(rel);
            match File::open(&file) {
                Ok(f) => {
                    let header = Header::from_bytes(
                        b"Content-Type",
                        content_type(rel).as_bytes(),
                    )
                    .unwrap();
                    let _ = request.respond(Response::from_file(f).with_header(header));
                }
                Err(_) => {
                    let _ = request.respond(Response::from_string("not found").with_status_code(404));
                }
            }
        }
    });

    Ok(port)
}

pub fn run() -> Result<(), String> {
    let web_dist = find_web_dist();
    if !web_dist.is_dir() {
        return Err(format!("web-dist not found: {}", web_dist.display()));
    }
    let port = serve(web_dist)?;
    let url = format!("http://127.0.0.1:{port}/");

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("WebGL2")
        .with_inner_size(tao::dpi::LogicalSize::new(1280u32, 800u32))
        .build(&event_loop)
        .map_err(|e| e.to_string())?;

    let _webview = WebViewBuilder::new()
        .with_url(&url)
        .build(&window)
        .map_err(|e| e.to_string())?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
