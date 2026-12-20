//! Records the target triple (e.g. `x86_64-unknown-linux-gnu`) the binary is built for,
//! so `fak self-update` knows which release asset to download.
fn main() {
    let target = std::env::var("TARGET").expect("cargo sets TARGET for build scripts");
    println!("cargo:rustc-env=FAK_TARGET={target}");
    println!("cargo:rerun-if-changed=build.rs");
}
