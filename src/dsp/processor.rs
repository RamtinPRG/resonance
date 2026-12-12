use std::{error::Error, fmt::Display};

use crate::audio::{AudioBuffer, ChannelCount, SampleRate};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcessError {
    SampleRateMismatch {
        expected: SampleRate,
        actual: SampleRate,
    },
    ChannelCountMismatch {
        expected: ChannelCount,
        actual: ChannelCount,
    },
}

impl Display for ProcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProcessError::SampleRateMismatch { expected, actual } => {
                write!(
                    f,
                    "sample rate mismatch; expected: {}, actual: {}",
                    expected.hz(),
                    actual.hz()
                )
            }
            ProcessError::ChannelCountMismatch { expected, actual } => {
                write!(
                    f,
                    "channel count mismatch; expected: {}, actual: {}",
                    expected.count(),
                    actual.count()
                )
            }
        }
    }
}

impl Error for ProcessError {}

pub trait AudioProcessor: Send {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError>;
    fn reset(&mut self) {}
}
