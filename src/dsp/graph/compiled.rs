use crate::{
    audio::{AudioBuffer, ChannelCount, SampleRate},
    dsp::GraphError,
};

use super::node::{Node, NodeId};

pub struct AudioGraph {
    pub(super) nodes: Vec<Node>,
    pub(super) incoming: Vec<Vec<NodeId>>,
    pub(super) order: Vec<NodeId>,
    pub(super) buffers: Vec<AudioBuffer>,
    pub(super) output: NodeId,

    pub(super) block_frames: usize,
    pub(super) channels: ChannelCount,
    pub(super) sample_rate: SampleRate,
}

impl AudioGraph {
    pub fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), GraphError> {
        if self.block_frames != buffer.frame_count() {
            return Err(GraphError::FrameCountMismatch {
                expected: self.block_frames,
                actual: buffer.frame_count(),
            });
        }

        if self.sample_rate != buffer.sample_rate() {
            return Err(GraphError::SampleRateMismatch {
                expected: self.sample_rate,
                actual: buffer.sample_rate(),
            });
        }

        if self.channels != buffer.channels() {
            return Err(GraphError::ChannelCountMismatch {
                expected: self.channels,
                actual: buffer.channels(),
            });
        }

        self.buffers[0]
            .samples_mut()
            .copy_from_slice(buffer.samples());

        for &node_id in &self.order {
            let index = node_id.0;

            match &mut self.nodes[index] {
                Node::Input => continue,

                Node::Processor(processor) => {
                    self.buffers[index].clear();

                    for &parent in &self.incoming[index] {
                        let [source, destination] = self
                            .buffers
                            .get_disjoint_mut([parent.0, index])
                            .expect("Invalid compiled graph");

                        for (dst, src) in destination.samples_mut().iter_mut().zip(source.samples())
                        {
                            *dst += *src;
                        }
                    }

                    processor
                        .process(&mut self.buffers[index])
                        .map_err(|source| GraphError::Processing {
                            node: node_id,
                            source,
                        })?;
                }
            }
        }

        buffer
            .samples_mut()
            .copy_from_slice(self.buffers[self.output.0].samples());

        Ok(())
    }

    pub fn reset(&mut self) {
        for node in &mut self.nodes {
            if let Node::Processor(processor) = node {
                processor.reset();
            }
        }

        for buffer in &mut self.buffers {
            buffer.clear();
        }
    }

    pub fn block_frames(&self) -> usize {
        self.block_frames
    }

    pub fn channels(&self) -> ChannelCount {
        self.channels
    }

    pub fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }
}
