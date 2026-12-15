use std::{error::Error, f32, fmt::Display};

use crate::{
    audio::SampleRate,
    dsp::{Oscillator, OscillatorError, Waveform},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlError {
    InvalidCapacity,
    AlreadyEnabled,
    QueueFull,
    Disconnected,
    InvalidGain(f32),
    Oscillator(OscillatorError),
}

impl Display for ControlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCapacity => write!(f, "Invalid capacity",),

            Self::AlreadyEnabled => write!(f, "Already enabled"),

            Self::QueueFull => {
                write!(f, "Queue is full")
            }

            Self::Disconnected => {
                write!(f, "Disconnected")
            }

            Self::InvalidGain(gain) => {
                write!(f, "Invalid gain: {gain}")
            }

            Self::Oscillator(error) => {
                write!(f, "Oscillator error: {error}")
            }
        }
    }
}

impl Error for ControlError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Oscillator(error) => Some(error),
            _ => None,
        }
    }
}

impl From<OscillatorError> for ControlError {
    fn from(error: OscillatorError) -> Self {
        Self::Oscillator(error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlCommand {
    SetFrequency(f64),
    SetWaveform(Waveform),
    SetMasterGain { gain: f32, ramp_frames: usize },
    Reset,
}

#[derive(Debug)]
pub struct ControlHandle {
    producer: rtrb::Producer<ControlCommand>,
    sample_rate: SampleRate,
}

impl ControlHandle {
    pub fn new(producer: rtrb::Producer<ControlCommand>, sample_rate: SampleRate) -> Self {
        Self {
            producer,
            sample_rate,
        }
    }

    pub fn send(&mut self, command: ControlCommand) -> Result<(), ControlError> {
        if self.producer.is_abandoned() {
            return Err(ControlError::Disconnected);
        }
        match command {
            ControlCommand::SetFrequency(freq) => {
                Oscillator::validate_frequency(freq)?;
                Oscillator::validate_frequency_range(freq, self.sample_rate)?;
            }
            ControlCommand::SetWaveform(waveform) => {
                waveform
                    .validate()
                    .map_err(|_| OscillatorError::InvalidWaveform)?;
            }
            ControlCommand::SetMasterGain {
                gain,
                ramp_frames: _,
            } if !gain.is_finite() || !(0.0_f32..=1.).contains(&gain) => {
                return Err(ControlError::InvalidGain(gain));
            }
            _ => {}
        }
        self.producer.push(command).map_err(|error| match error {
            rtrb::PushError::Full(_) => ControlError::QueueFull,
        })?;
        Ok(())
    }
}
