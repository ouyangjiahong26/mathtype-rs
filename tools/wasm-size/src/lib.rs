//! cdylib probes that measure what each crate adds to a wasm32 build.
//!
//! Building with no probe feature gives an empty cdylib, the baseline the size table subtracts.
//! `ci/wasm-size.sh` builds every configuration for `wasm32-unknown-unknown` with the
//! `wasm-size` profile and reads the size of the resulting `.wasm`. The probes are never run.
//!
//! Each probe is exported with `no_mangle`: an unreachable cdylib would let the linker drop the
//! whole crate, and every configuration would read as the baseline. That attribute is the only
//! unsafe item the crate allows.

#![deny(unsafe_code)]

/// Baseline export: a valid cdylib that pulls in no workspace crate.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn probe_baseline() -> u32 {
    0
}

/// Consumer of `mt-core`: builds a tree and walks to its root.
#[cfg(feature = "mt-core")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn probe_mt_core() -> u32 {
    let equation = mt_core::Math::new(mt_core::Node::variable('x'));
    u32::from(equation.node_at(&mt_core::Path::root()).is_some())
}

/// Consumer of `mt-omml`: writes a tree as Office Math markup.
#[cfg(feature = "mt-omml")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn probe_mt_omml() -> u32 {
    let equation = mt_core::Math::new(mt_core::Node::variable('x'));
    mt_omml::write(&equation).value.len() as u32
}

/// Consumer of `mt-mtef`: writes a tree as an MTEF stream.
#[cfg(feature = "mt-mtef")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn probe_mt_mtef() -> u32 {
    let equation = mt_core::Math::new(mt_core::Node::variable('x'));
    mt_mtef::write(&equation).value.len() as u32
}

/// Consumer of `mt-docx`: opens a document and counts its blocks.
#[cfg(feature = "mt-docx")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn probe_mt_docx() -> u32 {
    let bytes = std::hint::black_box(b"".as_slice());
    match mt_docx::Document::open(bytes) {
        Ok(document) => document.blocks().len() as u32,
        Err(_) => 1,
    }
}

/// Consumer of `mt-render`: lays out a tree and encodes it as PNG.
#[cfg(feature = "mt-render")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn probe_mt_render() -> u32 {
    let equation = mt_core::Math::new(mt_core::Node::variable('x'));
    let style = mt_layout::LayoutStyle::display(10.0);
    let metrics = mt_render::metrics::FaceMetrics::load();
    let boxes = mt_layout::layout(&equation, &metrics, &style);
    match mt_render::render_png(
        &boxes,
        &style,
        metrics.faces(),
        &mt_render::RenderOptions::default(),
    ) {
        Ok(png) => png.len() as u32,
        Err(_) => 0,
    }
}
