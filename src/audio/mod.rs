//! Fundamental digital audio types.

mod buffer;
mod channels;
mod sample;
mod sample_rate;

pub use buffer::AudioBuffer;
pub use channels::ChannelCount;
pub use sample::Sample;
pub use sample_rate::SampleRate;
