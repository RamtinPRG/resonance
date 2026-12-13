use std::{
    error::Error,
    fmt::{self, Display},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use cpal::{
    SampleFormat, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::audio::{ChannelCount, SampleRate};

use super::OutputRenderer;

#[derive(Debug)]
pub enum BackendError {
    NoOutputDevice,
    UnsupportedConfiguration,
    RendererMismatch,
    Cpal(cpal::Error),
}

impl From<cpal::Error> for BackendError {
    fn from(error: cpal::Error) -> Self {
        Self::Cpal(error)
    }
}

impl Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoOutputDevice => {
                write!(f, "No output device available")
            }
            Self::UnsupportedConfiguration => {
                write!(f, "No supported mono or stereo f32 configuration")
            }
            Self::RendererMismatch => {
                write!(f, "Renderer and output device configurations differ")
            }
            Self::Cpal(error) => {
                write!(f, "CPAL error: {error}")
            }
        }
    }
}

impl Error for BackendError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Cpal(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct OutputDevice {
    device: cpal::Device,
    config: StreamConfig,
    channels: ChannelCount,
    sample_rate: SampleRate,
}

impl OutputDevice {
    pub fn open_default() -> Result<Self, BackendError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(BackendError::NoOutputDevice)?;
        let default = device.default_output_config().ok();
        let selected = match default {
            Some(config)
                if config.sample_format() == SampleFormat::F32
                    && matches!(config.channels(), 1 | 2) =>
            {
                config
            }
            _ => {
                let range = device
                    .supported_output_configs()?
                    .filter(|config| {
                        config.sample_format() == SampleFormat::F32
                            && matches!(config.channels(), 1 | 2)
                    })
                    .max_by(|a, b| a.cmp_default_heuristics(b))
                    .ok_or(BackendError::UnsupportedConfiguration)?;

                let rate = if range.contains_rate(48000) {
                    48000
                } else if range.contains_rate(44100) {
                    44100
                } else {
                    range.max_sample_rate()
                };
                range.with_sample_rate(rate)
            }
        };

        let channels = ChannelCount::try_from(usize::from(selected.channels()))
            .map_err(|_| BackendError::UnsupportedConfiguration)?;

        let sample_rate = SampleRate::new(selected.sample_rate())
            .map_err(|_| BackendError::UnsupportedConfiguration)?;

        let config = StreamConfig {
            channels: selected.channels(),
            sample_rate: selected.sample_rate(),
            buffer_size: cpal::BufferSize::Default,
        };

        Ok(Self {
            device,
            config,
            channels,
            sample_rate,
        })
    }

    pub fn channels(&self) -> ChannelCount {
        self.channels
    }

    pub fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn build_stream(self, mut renderer: OutputRenderer) -> Result<Playback, BackendError> {
        if renderer.sample_rate() != self.sample_rate || renderer.channels() != self.channels {
            return Err(BackendError::RendererMismatch);
        }

        let render_errors = Arc::new(AtomicUsize::new(0));
        let stream_errors = Arc::new(AtomicUsize::new(0));

        let render_errors_callback = Arc::clone(&render_errors);
        let stream_errors_callback = Arc::clone(&stream_errors);

        let stream = self.device.build_output_stream(
            self.config,
            move |output, _info| {
                if renderer.fill(output).is_err() {
                    output.fill(0.);
                    render_errors_callback.fetch_add(1, Ordering::Relaxed);
                }
            },
            move |_error| {
                stream_errors_callback.fetch_add(1, Ordering::Relaxed);
            },
            None,
        )?;

        Ok(Playback {
            stream,
            render_errors,
            stream_errors,
        })
    }
}

pub struct Playback {
    stream: cpal::Stream,
    render_errors: Arc<AtomicUsize>,
    stream_errors: Arc<AtomicUsize>,
}

impl Playback {
    pub fn play(&self) -> Result<(), BackendError> {
        self.stream.play()?;
        Ok(())
    }

    pub fn pause(&self) -> Result<(), BackendError> {
        self.stream.pause()?;
        Ok(())
    }

    pub fn render_errors(&self) -> usize {
        self.render_errors.load(Ordering::Relaxed)
    }

    pub fn stream_errors(&self) -> usize {
        self.stream_errors.load(Ordering::Relaxed)
    }
}
