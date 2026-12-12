use crate::{
    audio::{AudioBuffer, Sample, SampleRate},
    dsp::waveform::{Waveform, WaveformError},
};
use std::{error::Error, f64::consts::TAU, fmt::Display};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OscillatorError {
    InvalidFrequencyRange(f64),
    InvalidFrequency(f64),
    BufferSampleRateMismatch,
    InvalidWaveformDutyCycle,
    InvalidWaveform,
}

impl Display for OscillatorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OscillatorError::InvalidFrequencyRange(freq) => write!(
                f,
                "Frequency:{freq} must be in the range of Nyquist frequency"
            ),
            OscillatorError::InvalidFrequency(freq) => write!(f, "Frequency:{freq} is invalid"),
            OscillatorError::BufferSampleRateMismatch => {
                write!(f, "Buffer sample rate doesn't match the oscillator's")
            }
            OscillatorError::InvalidWaveformDutyCycle => {
                write!(f, "Invalid waveform duty cycle")
            }
            OscillatorError::InvalidWaveform => {
                write!(f, "Invalid waveform")
            }
        }
    }
}

impl Error for OscillatorError {}

impl From<WaveformError> for OscillatorError {
    fn from(value: WaveformError) -> Self {
        match value {
            WaveformError::InvalidDutyCycle(_) => Self::InvalidWaveformDutyCycle,
            _ => Self::InvalidWaveform,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oscillator {
    frequency: f64,
    sample_rate: SampleRate,
    phase: f64,
    waveform: Waveform,
}

impl Oscillator {
    pub fn validate_frequency(frequency: f64) -> Result<(), OscillatorError> {
        if !frequency.is_finite() || frequency < 0. {
            return Err(OscillatorError::InvalidFrequency(frequency));
        }
        Ok(())
    }

    pub fn validate_frequency_range(
        frequency: f64,
        sample_rate: SampleRate,
    ) -> Result<(), OscillatorError> {
        let nyquist_freq = sample_rate.hz() as f64 / 2.;
        if !(0.0..nyquist_freq).contains(&frequency) {
            Err(OscillatorError::InvalidFrequencyRange(frequency))
        } else {
            Ok(())
        }
    }

    pub fn new(
        frequency: f64,
        sample_rate: SampleRate,
        waveform: Waveform,
    ) -> Result<Self, OscillatorError> {
        Self::validate_frequency(frequency)?;
        Self::validate_frequency_range(frequency, sample_rate)?;
        waveform.validate()?;
        Ok(Self {
            frequency,
            sample_rate,
            waveform,
            phase: 0.,
        })
    }

    pub fn frequency(&self) -> f64 {
        self.frequency
    }

    pub fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn waveform(&self) -> Waveform {
        self.waveform
    }

    pub fn set_frequency(&mut self, frequency: f64) -> Result<(), OscillatorError> {
        Self::validate_frequency(frequency)?;
        Self::validate_frequency_range(frequency, self.sample_rate)?;
        self.frequency = frequency;
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: Waveform) -> Result<(), OscillatorError> {
        waveform.validate()?;
        self.waveform = waveform;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.phase = 0.;
    }

    pub fn next_sample(&mut self) -> Sample {
        let sample = self.waveform.sample(self.phase);
        self.phase += TAU * self.frequency / self.sample_rate.hz() as f64;
        self.phase = self.phase.rem_euclid(TAU);
        sample
    }

    pub fn fill_buffer(&mut self, buffer: &mut [Sample]) {
        for sample in buffer {
            *sample = self.next_sample();
        }
    }

    pub fn render(&mut self, buffer: &mut AudioBuffer) -> Result<(), OscillatorError> {
        if buffer.sample_rate() != self.sample_rate {
            Err(OscillatorError::BufferSampleRateMismatch)
        } else {
            for frame_index in 0..buffer.frame_count() {
                let frame = buffer.frame_mut(frame_index).unwrap();
                let sample_value = self.next_sample();
                frame.iter_mut().for_each(|sample| *sample = sample_value);
            }
            Ok(())
        }
    }
}
