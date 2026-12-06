//! Fundamental digital audio types.

mod buffer;
mod channels;
mod sample;
mod sample_rate;

pub use buffer::AudioBuffer;
pub use buffer::AudioBufferError;
pub use channels::ChannelCount;
pub use channels::ChannelCountError;
pub use sample::Sample;
pub use sample_rate::SampleRate;
pub use sample_rate::SampleRateError;
