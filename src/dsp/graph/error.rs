use std::{error::Error, fmt::Display};

use crate::{
    audio::{ChannelCount, SampleRate},
    dsp::{NodeId, ProcessError},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphError {
    UnknownNode(NodeId),
    DuplicateConnection,
    InvalidConnection,
    CycleDetected,
    DisconnectedNode(NodeId),
    InvalidBlockSize,
    SizeOverflow,
    AllocationFailed,

    FrameCountMismatch {
        expected: usize,
        actual: usize,
    },

    SampleRateMismatch {
        expected: SampleRate,
        actual: SampleRate,
    },

    ChannelCountMismatch {
        expected: ChannelCount,
        actual: ChannelCount,
    },

    Processing {
        node: NodeId,
        source: ProcessError,
    },
}

impl Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownNode(id) => {
                write!(f, "Unknown node: {id:?}")
            }
            Self::InvalidConnection => {
                write!(f, "Invalid connection between nodes")
            }
            Self::DuplicateConnection => {
                write!(f, "Connection already exists")
            }
            Self::CycleDetected => {
                write!(f, "The graph contains a directed cycle")
            }
            Self::DisconnectedNode(id) => {
                write!(f, "Node {id:?} is not on an input-to-output path")
            }
            Self::InvalidBlockSize => {
                write!(f, "Invalid audio block size")
            }
            Self::SizeOverflow => {
                write!(f, "Audio buffer size exceeds the maximum supported size")
            }
            Self::AllocationFailed => {
                write!(f, "Failed to allocate graph buffers")
            }
            Self::FrameCountMismatch { expected, actual } => {
                write!(f, "Frame count mismatch: expected {expected}, got {actual}")
            }
            Self::SampleRateMismatch { expected, actual } => {
                write!(
                    f,
                    "Sample rate mismatch: expected {} Hz, got {} Hz",
                    expected.hz(),
                    actual.hz()
                )
            }
            Self::ChannelCountMismatch { expected, actual } => {
                write!(
                    f,
                    "Channel count mismatch: expected {}, got {}",
                    expected.count(),
                    actual.count()
                )
            }
            Self::Processing { node, source } => {
                write!(f, "Processing failed at node {node:?}: {source}")
            }
        }
    }
}

impl Error for GraphError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Processing { source, .. } => Some(source),
            _ => None,
        }
    }
}
