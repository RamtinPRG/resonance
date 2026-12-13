//! Resonance: A modular real-time audio processing engine.

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub mod audio;
pub mod dsp;
pub mod io;
