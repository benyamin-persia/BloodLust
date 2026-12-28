//! How fast the veins are, and what they cost: `cargo bench -p bloodlust-host`.
//!
//! The server is this program once more, in a process of its own, so that only the veins are
//! measured. `curl` runs against the same server, where there is one.
#![expect(clippy::print_stdout, reason = "a bench tells what it finds")]

#[cfg(target_os = "linux")]
mod linux;

fn main() {
    #[cfg(target_os = "linux")]
    linux::main();
    #[cfg(not(target_os = "linux"))]
    println!("Memory and processor time are only read on Linux.");
}
