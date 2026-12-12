use std::collections::VecDeque;
use std::mem::size_of;

use crate::audio::{AudioBuffer, ChannelCount, Sample, SampleRate};
use crate::dsp::AudioProcessor;

use super::compiled::AudioGraph;
use super::error::GraphError;
use super::node::{Edge, Node, NodeId};

type AdjacencyList = Vec<Vec<NodeId>>;

pub struct GraphBuilder {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

impl Default for GraphBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphBuilder {
    pub fn new() -> Self {
        Self {
            nodes: vec![Node::Input],
            edges: Vec::new(),
        }
    }

    pub fn input(&self) -> NodeId {
        NodeId(0)
    }

    pub fn add_processor<P: AudioProcessor + 'static>(&mut self, processor: P) -> NodeId {
        let id = NodeId(self.nodes.len());

        self.nodes.push(Node::Processor(Box::new(processor)));

        id
    }

    pub fn connect(&mut self, from: NodeId, to: NodeId) -> Result<(), GraphError> {
        self.validate_node(from)?;
        self.validate_node(to)?;

        if to == self.input() || from == to {
            return Err(GraphError::InvalidConnection);
        }

        let edge = Edge { from, to };

        if self.edges.contains(&edge) {
            return Err(GraphError::DuplicateConnection);
        }

        self.edges.push(edge);

        Ok(())
    }

    pub fn compile(
        self,
        output: NodeId,
        block_frames: usize,
        channels: ChannelCount,
        sample_rate: SampleRate,
    ) -> Result<AudioGraph, GraphError> {
        self.validate_node(output)?;

        let sample_count = Self::validate_block_size(block_frames, channels)?;

        let (incoming, outgoing) = self.build_adjacency_lists();

        let order = Self::topological_sort(&incoming, &outgoing)?;

        self.validate_reachability(output, &incoming, &outgoing)?;

        let buffers =
            Self::allocate_buffers(self.nodes.len(), sample_count, channels, sample_rate)?;

        Ok(AudioGraph {
            nodes: self.nodes,
            incoming,
            order,
            buffers,
            output,
            block_frames,
            channels,
            sample_rate,
        })
    }

    // ------------------------------------------------
    // Validation
    // ------------------------------------------------

    fn validate_node(&self, id: NodeId) -> Result<(), GraphError> {
        if id.0 >= self.nodes.len() {
            return Err(GraphError::UnknownNode(id));
        }

        Ok(())
    }

    fn validate_block_size(
        block_frames: usize,
        channels: ChannelCount,
    ) -> Result<usize, GraphError> {
        if block_frames == 0 {
            return Err(GraphError::InvalidBlockSize);
        }

        let sample_count = block_frames
            .checked_mul(channels.count())
            .ok_or(GraphError::SizeOverflow)?;

        let byte_count = sample_count
            .checked_mul(size_of::<Sample>())
            .ok_or(GraphError::SizeOverflow)?;

        if byte_count > isize::MAX as usize {
            return Err(GraphError::SizeOverflow);
        }

        Ok(sample_count)
    }

    // ------------------------------------------------
    // Adjacency lists
    // ------------------------------------------------

    fn build_adjacency_lists(&self) -> (AdjacencyList, AdjacencyList) {
        let count = self.nodes.len();

        let mut incoming = vec![Vec::new(); count];
        let mut outgoing = vec![Vec::new(); count];

        for edge in &self.edges {
            outgoing[edge.from.0].push(edge.to);
            incoming[edge.to.0].push(edge.from);
        }

        (incoming, outgoing)
    }

    // ------------------------------------------------
    // Topological sorting — Kahn's algorithm
    // ------------------------------------------------

    fn topological_sort(
        incoming: &[Vec<NodeId>],
        outgoing: &[Vec<NodeId>],
    ) -> Result<Vec<NodeId>, GraphError> {
        let count = incoming.len();

        let mut indegree: Vec<usize> = incoming.iter().map(Vec::len).collect();

        let mut queue = VecDeque::new();

        let mut order = Vec::with_capacity(count);

        for (index, &degree) in indegree.iter().enumerate() {
            if degree == 0 {
                queue.push_back(NodeId(index));
            }
        }

        while let Some(node) = queue.pop_front() {
            order.push(node);

            for &neighbor in &outgoing[node.0] {
                indegree[neighbor.0] -= 1;

                if indegree[neighbor.0] == 0 {
                    queue.push_back(neighbor);
                }
            }
        }

        if order.len() != count {
            return Err(GraphError::CycleDetected);
        }

        Ok(order)
    }

    // ------------------------------------------------
    // Reachability — iterative depth-first search
    // ------------------------------------------------

    fn reachable(start: NodeId, adjacency: &[Vec<NodeId>]) -> Vec<bool> {
        let mut visited = vec![false; adjacency.len()];
        let mut stack = vec![start];

        visited[start.0] = true;

        while let Some(node) = stack.pop() {
            for &neighbor in &adjacency[node.0] {
                if !visited[neighbor.0] {
                    visited[neighbor.0] = true;
                    stack.push(neighbor);
                }
            }
        }

        visited
    }

    fn validate_reachability(
        &self,
        output: NodeId,
        incoming: &[Vec<NodeId>],
        outgoing: &[Vec<NodeId>],
    ) -> Result<(), GraphError> {
        let from_input = Self::reachable(self.input(), outgoing);

        let to_output = Self::reachable(output, incoming);

        for index in 0..self.nodes.len() {
            if !from_input[index] || !to_output[index] {
                return Err(GraphError::DisconnectedNode(NodeId(index)));
            }
        }

        Ok(())
    }

    // ------------------------------------------------
    // Scratch buffer allocation
    // ------------------------------------------------

    fn allocate_buffers(
        node_count: usize,
        sample_count: usize,
        channels: ChannelCount,
        sample_rate: SampleRate,
    ) -> Result<Vec<AudioBuffer>, GraphError> {
        let mut buffers = Vec::new();

        buffers
            .try_reserve_exact(node_count)
            .map_err(|_| GraphError::AllocationFailed)?;

        for _ in 0..node_count {
            let mut samples: Vec<Sample> = Vec::new();

            samples
                .try_reserve_exact(sample_count)
                .map_err(|_| GraphError::AllocationFailed)?;

            samples.resize(sample_count, 0.0);

            let buffer = AudioBuffer::from_samples(samples, channels, sample_rate)
                .map_err(|_| GraphError::InvalidBlockSize)?;

            buffers.push(buffer);
        }

        Ok(buffers)
    }
}
