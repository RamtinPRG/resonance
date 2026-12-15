use crate::audio::{AudioBuffer, ChannelCount, Sample, SampleRate};
use crate::dsp::{AudioGraph, Oscillator};
use crate::io::control::ControlError;
use crate::io::{ControlCommand, ControlHandle, OutputError};

struct GainRamp {
    current: f64,
    target: f64,
    increment: f64,
    remaining_frames: f64,
}

impl GainRamp {
    fn next(&mut self) {
        if self.remaining_frames > 0. {
            self.current += self.increment;
            self.remaining_frames -= 1.;
        } else if self.remaining_frames == 0. {
            self.current = self.target;
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
        if self.remaining_frames > 0. {
            self.increment = (self.target - self.current) / self.remaining_frames;
        } else if self.remaining_frames == 0. {
            self.increment = 0.;
        }
    }

    fn set_remaining_frames(&mut self, remaining_frames: f64) {
        self.remaining_frames = remaining_frames;
        if self.remaining_frames > 0. {
            self.increment = (self.target - self.current) / self.remaining_frames;
        } else if self.remaining_frames == 0. {
            self.increment = 0.;
        }
    }
}

pub struct OutputRenderer {
    oscillator: Oscillator,
    graph: AudioGraph,
    buffer: AudioBuffer,
    position: usize,

    commands: Option<rtrb::Consumer<ControlCommand>>,
    master_gain: f32,

    gain_ramp: GainRamp,
}

impl OutputRenderer {
    const MAX_COMMANDS_PER_BLOCK: usize = 32;

    pub fn new(oscillator: Oscillator, graph: AudioGraph) -> Result<Self, OutputError> {
        if oscillator.sample_rate() != graph.sample_rate() {
            return Err(OutputError::SampleRateMismatch {
                expected: graph.sample_rate(),
                actual: oscillator.sample_rate(),
            });
        }
        let buffer = AudioBuffer::new(graph.block_frames(), graph.channels(), graph.sample_rate());
        Ok(Self {
            position: buffer.sample_count(),
            oscillator,
            graph,
            buffer,
            master_gain: 1.,
            commands: None,
            gain_ramp: GainRamp {
                current: 1.,
                target: 1.,
                increment: 0.,
                remaining_frames: 0.,
            },
        })
    }

    pub fn block_frames(&self) -> usize {
        self.graph.block_frames()
    }

    pub fn channels(&self) -> ChannelCount {
        self.graph.channels()
    }

    pub fn sample_rate(&self) -> SampleRate {
        self.graph.sample_rate()
    }

    pub fn fill(&mut self, output: &mut [Sample]) -> Result<(), OutputError> {
        output.fill(0.);

        if !output.len().is_multiple_of(self.channels().count()) {
            return Err(OutputError::IncompleteFrame {
                samples: output.len(),
                channels: self.channels(),
            });
        }

        let mut output_position = 0;
        while output_position < output.len() {
            // generating new block
            if self.position >= self.buffer.sample_count() {
                // applying new commands
                if let Some(consumer) = &mut self.commands {
                    let mut command_count = 0;
                    while command_count < OutputRenderer::MAX_COMMANDS_PER_BLOCK
                        && let Ok(command) = consumer.pop()
                    {
                        match command {
                            ControlCommand::SetFrequency(freq) => {
                                self.oscillator.set_frequency(freq)?;
                            }
                            ControlCommand::SetWaveform(waveform) => {
                                self.oscillator.set_waveform(waveform)?;
                            }
                            ControlCommand::SetMasterGain { gain, ramp_frames } => {
                                self.master_gain = gain;
                                self.gain_ramp.set_remaining_frames(ramp_frames as f64);
                                self.gain_ramp.set_target(self.master_gain as f64);
                            }
                            ControlCommand::Reset => {
                                self.oscillator.reset();
                                self.graph.reset();
                            }
                        }
                        command_count += 1;
                    }
                }

                self.oscillator.render(&mut self.buffer).map_err(|source| {
                    output.fill(0.);
                    OutputError::Oscillator(source)
                })?;

                self.graph.process(&mut self.buffer).map_err(|source| {
                    output.fill(0.);
                    OutputError::Graph(source)
                })?;

                self.position = 0;
            }
            let start = self.position;
            let end = (start + output.len() - output_position).min(self.buffer.sample_count());
            let slice = &self.buffer.samples()[start..end];

            for &sample in slice {
                if output_position.is_multiple_of(self.channels().count()) {
                    self.gain_ramp.next();
                }
                output[output_position] = if sample.is_finite() {
                    let gained_sample = sample * self.gain_ramp.current as f32;
                    gained_sample.clamp(-1., 1.)
                } else {
                    0.
                };
                output_position += 1;
            }
            self.position = end;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.position = self.buffer.sample_count();
        self.oscillator.reset();
        self.graph.reset();
    }

    pub fn enable_control(&mut self, capacity: usize) -> Result<ControlHandle, ControlError> {
        if self.commands.is_some() {
            return Err(ControlError::AlreadyEnabled);
        }
        if !(1..4096).contains(&capacity) {
            return Err(ControlError::InvalidCapacity);
        }
        let (p, c) = rtrb::RingBuffer::new(capacity);
        self.commands = Some(c);
        Ok(ControlHandle::new(p, self.sample_rate()))
    }
}
