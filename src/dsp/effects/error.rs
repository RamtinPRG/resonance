use std::{error::Error, fmt::Display};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EffectError {
    InvalidGain(f32),
    InvalidDecibels(f32),
    InvalidThreshold(f32),
    InvalidDelayLength(usize),
    InvalidFeedback(f32),
    InvalidWetMix(f32),
    InvalidCutoff(f64),
    SizeOverflow,
}

impl Display for EffectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EffectError::InvalidGain(gain) => write!(f, "invalid gain: {gain}"),
            EffectError::InvalidDecibels(db) => write!(f, "invalid decibels: {db}"),
            EffectError::InvalidThreshold(threshold) => write!(f, "invalid threshold: {threshold}"),
            EffectError::InvalidDelayLength(length) => write!(f, "invalid delay length: {length}"),
            EffectError::InvalidFeedback(feedback) => {
                write!(f, "invalid delay feedback: {feedback}")
            }
            EffectError::InvalidWetMix(wet) => write!(f, "invalid delay wet mix: {wet}"),
            EffectError::InvalidCutoff(cutoff) => {
                write!(f, "invalid low pass filter cutoff: {cutoff}")
            }
            EffectError::SizeOverflow => write!(f, "size overflow"),
        }
    }
}

impl Error for EffectError {}
