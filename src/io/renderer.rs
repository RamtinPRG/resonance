use crate::audio::{AudioBuffer, ChannelCount, Sample, SampleRate};
use crate::dsp::{AudioGraph, Oscillator};
use crate::io::OutputError;

pub struct OutputRenderer {
    oscillator: Oscillator,
    graph: AudioGraph,
    buffer: AudioBuffer,
    position: usize,
}

impl OutputRenderer {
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
            if self.position >= self.buffer.sample_count() {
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
                output[output_position] = if sample.is_finite() {
                    sample.clamp(-1., 1.)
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
}
