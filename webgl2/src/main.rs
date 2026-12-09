mod desktop;

fn main() {
    if let Err(err) = desktop::run() {
        eprintln!("[webgl2] desktop host failed: {err}");
        std::process::exit(1);
    }
}
