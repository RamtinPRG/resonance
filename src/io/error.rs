use std::{
    error::Error,
    fmt::{self, Display},
};

use crate::{
    audio::{ChannelCount, SampleRate},
    dsp::{GraphError, OscillatorError},
};

#[derive(Debug)]
pub enum OutputError {
    SampleRateMismatch {
        expected: SampleRate,
        actual: SampleRate,
    },

    IncompleteFrame {
        samples: usize,
        channels: ChannelCount,
    },

    Oscillator(OscillatorError),
    Graph(GraphError),
    AllocationFailed,
}

impl Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SampleRateMismatch { expected, actual } => write!(
                f,
                "Sample rate mismatch: expected {} Hz, got {} Hz",
                expected.hz(),
                actual.hz()
            ),

            Self::IncompleteFrame { samples, channels } => write!(
                f,
                "Incomplete frame: {} samples are not divisible by {} channels",
                samples,
                channels.count()
            ),

            Self::Oscillator(error) => {
                write!(f, "Oscillator error: {error}")
            }

            Self::Graph(error) => {
                write!(f, "Graph processing error: {error}")
            }

            Self::AllocationFailed => {
                write!(f, "Failed to allocate output buffer")
            }
        }
    }
}

impl Error for OutputError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Oscillator(error) => Some(error),
            Self::Graph(error) => Some(error),
            _ => None,
        }
    }
}

impl From<OscillatorError> for OutputError {
    fn from(error: OscillatorError) -> Self {
        Self::Oscillator(error)
    }
}

impl From<GraphError> for OutputError {
    fn from(error: GraphError) -> Self {
        Self::Graph(error)
    }
}

impl From<std::collections::TryReserveError> for OutputError {
    fn from(_: std::collections::TryReserveError) -> Self {
        Self::AllocationFailed
    }
}
