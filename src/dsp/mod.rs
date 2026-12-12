mod chain;
mod oscillator;
mod processor;
mod waveform;

pub use chain::ProcessorChain;
pub use oscillator::{Oscillator, OscillatorError};
pub use processor::{AudioProcessor, ProcessError};
pub use waveform::{Waveform, WaveformError};
