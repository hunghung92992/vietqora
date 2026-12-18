#![forbid(unsafe_code)]

fn main() {
    tracing_subscriber::fmt::init();
    let check_config = std::env::args().any(|arg| arg == "--check-config");
    if check_config {
        println!("vietqora-worker configuration: OK (dry check; database loop not enabled)");
    } else {
        tracing::info!("vietqora-worker ready; background integrations are disabled in core phase");
    }
}
