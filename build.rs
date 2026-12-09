//! Select the OxideRTOS architecture port from the Cargo target triple.
//!
//! This script only emits `oxide_port_*` cfgs. It does not generate product
//! source. Certified builds must treat target selection as a controlled input.

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let cortex_m7 = std::env::var("CARGO_FEATURE_CORTEX_M7").is_ok();

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=TARGET");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_x86_64)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_e200)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_cortex_m4f)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_cortex_m7)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_cortex_m33)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_cortex_m0plus)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_rv32imac)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_rv32imafc)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_rv32imafdc)");
    println!("cargo:rustc-check-cfg=cfg(oxide_port_rv64gc)");

    let cfg = if target.starts_with("x86_64") {
        "oxide_port_x86_64"
    } else if target.contains("powerpc") || target.contains("mpc5744") || target.contains("mpc5748")
    {
        "oxide_port_e200"
    } else if target.starts_with("thumbv7em") {
        if cortex_m7 {
            "oxide_port_cortex_m7"
        } else {
            "oxide_port_cortex_m4f"
        }
    } else if target.starts_with("thumbv8m.main") {
        "oxide_port_cortex_m33"
    } else if target.starts_with("thumbv6m") {
        "oxide_port_cortex_m0plus"
    } else if target.contains("riscv32imafdc") {
        "oxide_port_rv32imafdc"
    } else if target.contains("riscv32imafc") {
        "oxide_port_rv32imafc"
    } else if target.contains("riscv32imac") {
        "oxide_port_rv32imac"
    } else if target.starts_with("riscv64") {
        "oxide_port_rv64gc"
    } else {
        ""
    };

    if !cfg.is_empty() {
        println!("cargo:rustc-cfg={cfg}");
    }
}
