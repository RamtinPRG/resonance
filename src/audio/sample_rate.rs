use std::{error::Error, fmt::Display};

use crate::audio::sample_rate::SampleRateError::InvalidSampleRate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRate(u32);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SampleRateError {
    InvalidSampleRate(u32),
}

impl SampleRate {
    pub fn new(hz: u32) -> Result<Self, SampleRateError> {
        if hz == 0 {
            Err(InvalidSampleRate(hz))
        } else {
            Ok(Self(hz))
        }
    }

    pub fn hz(&self) -> u32 {
        self.0
    }

    pub fn sample_period(&self) -> f64 {
        1. / self.0 as f64
    }
}

impl Default for SampleRate {
    fn default() -> Self {
        Self(48000)
    }
}

impl Display for SampleRateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InvalidSampleRate(hz) => write!(f, "Sample Rate: {} hz", hz),
        }
    }
}

impl Error for SampleRateError {}
