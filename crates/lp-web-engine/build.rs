include!("../lp-engine/src/worklet_memory.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../lp-engine/src/worklet_memory.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo::rustc-link-arg-cdylib=--initial-memory={WORKLET_MEMORY_BYTES}");
        println!("cargo::rustc-link-arg-cdylib=--max-memory={WORKLET_MEMORY_BYTES}");
    }
}
