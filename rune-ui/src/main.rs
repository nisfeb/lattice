//! The native program. The app itself is the library, which the web build
//! also starts (`start`, in `lib.rs`).

fn main() {
    // answered before any window is asked for, so a build can be tried where there is no display
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("lattice-rune {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // Single-instance check: if another lattice-rune is already running for this
    // config directory, forward any `urb://` argument (or a focus signal) and exit.
    let _instance_guard = match lattice_rune::acquire_single_instance() {
        Some(lattice_rune::InstanceLock::Forwarded) => return,
        other => other,
    };
    lattice_rune::run();
}
