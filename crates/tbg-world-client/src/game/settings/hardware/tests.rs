//! Regression coverage for the automatic graphics profile on representative machines.

use super::*;

fn machine(name: &str, kind: AdapterKind) -> Machine {
    Machine {
        name: name.into(),
        kind,
        temporal: true,
        max_texture: 16384,
        threads: Some(16),
        memory_bytes: Some(32 * GIB),
        viewport: UVec2::new(1920, 1080),
    }
}

#[test]
fn weak_machines_start_low_and_strong_ones_get_the_strongest_profile() {
    let software = machine("llvmpipe (LLVM 19.1.7, 256 bits)", AdapterKind::Software);
    assert_eq!(software.recommend(), Detail::Low);
    // Mesa names this laptop's 48-EU UHD iGPU without a marketing name: it starts Low.
    let uhd = machine("Intel(R) Graphics (RPL-P)", AdapterKind::Integrated);
    assert_eq!(uhd.recommend(), Detail::Low);
    let iris = machine("Intel(R) Iris(R) Xe Graphics", AdapterKind::Integrated);
    assert_eq!(iris.recommend(), Detail::Medium);
    let radeon = machine("AMD Radeon 780M (RADV GFX1103_R1)", AdapterKind::Integrated);
    assert_eq!(radeon.recommend(), Detail::Medium);

    let mut discrete = machine("NVIDIA GeForce RTX 4060 Laptop GPU", AdapterKind::Discrete);
    assert_eq!(discrete.recommend(), Detail::Ultra);
    discrete.viewport = UVec2::new(3840, 2160);
    assert_eq!(discrete.recommend(), Detail::High);
    discrete.threads = Some(6);
    assert_eq!(discrete.recommend(), Detail::Medium);
    discrete.threads = Some(4);
    assert_eq!(discrete.recommend(), Detail::Low);
}

#[test]
fn constrained_renderers_start_low_whatever_their_kind() {
    let mut cheap = machine("Intel(R) Iris(R) Xe Graphics", AdapterKind::Integrated);
    cheap.memory_bytes = Some(4 * GIB);
    assert_eq!(cheap.recommend(), Detail::Low);
    let mut downlevel = machine("Radeon RX 6600", AdapterKind::Discrete);
    downlevel.temporal = false;
    assert_eq!(downlevel.recommend(), Detail::Low);
    let mut unknown = machine("Unnamed adapter", AdapterKind::Unknown);
    assert_eq!(unknown.recommend(), Detail::Medium);
    unknown.max_texture = 2048;
    assert_eq!(unknown.recommend(), Detail::Low);
}
