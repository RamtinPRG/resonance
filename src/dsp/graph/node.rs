use crate::dsp::AudioProcessor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub(super) usize);

pub(super) enum Node {
    Input,
    Processor(Box<dyn AudioProcessor>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Edge {
    pub from: NodeId,
    pub to: NodeId,
}
