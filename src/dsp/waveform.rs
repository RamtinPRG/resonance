use std::{error::Error, f64::consts::TAU, fmt::Display};

use crate::audio::Sample;

#[derive(Debug, Clone, PartialEq)]
pub enum WaveformError {
    UnknownWaveform(String),
    InvalidDutyCycle(f64),
}

impl Display for WaveformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WaveformError::UnknownWaveform(name) => write!(f, "Invalid waveform: {name}"),
            WaveformError::InvalidDutyCycle(duty_cycle) => {
                write!(f, "Invalid duty cycle: {duty_cycle}")
            }
        }
    }
}

impl Error for WaveformError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Waveform {
    Sine,
    Square,
    Triangle,
    Sawtooth,
    Pulse { duty_cycle: f64 },
}

impl Waveform {
    pub fn sample(&self, phase: f64) -> Sample {
        let p = phase / TAU;
        match self {
            Self::Sine => phase.sin() as Sample,
            Self::Square => {
                if p < 0.5 {
                    1.
                } else {
                    -1.
                }
            }
            Self::Triangle => (1. - 4. * (p - 0.5).abs()) as Sample,
            Self::Sawtooth => (2. * p - 1.) as Sample,
            Self::Pulse { duty_cycle } => {
                if p < *duty_cycle {
                    1.
                } else {
                    -1.
                }
            }
        }
    }

    pub fn from_name(name: &str) -> Result<Self, WaveformError> {
        match name {
            "sine" => Ok(Self::Sine),
            "square" => Ok(Self::Square),
            "triangle" => Ok(Self::Triangle),
            "sawtooth" => Ok(Self::Sawtooth),
            "pulse" => Ok(Self::Pulse { duty_cycle: 0.5 }),
            _ => Err(WaveformError::UnknownWaveform(name.to_string())),
        }
    }

    pub fn validate(&self) -> Result<(), WaveformError> {
        match self {
            Self::Pulse { duty_cycle } if !(0. < *duty_cycle && *duty_cycle < 1.) => {
                Err(WaveformError::InvalidDutyCycle(*duty_cycle))
            }
            _ => Ok(()),
        }
    }
}
