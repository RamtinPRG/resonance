use crate::audio::channels::ChannelCountError::InvalidChannelCount;

pub enum ChannelCountError {
    InvalidChannelCount(usize),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ChannelCount {
    Mono,
    Stereo,
}

impl ChannelCount {
    pub fn count(&self) -> usize {
        match self {
            ChannelCount::Mono => 1,
            ChannelCount::Stereo => 2,
        }
    }
}

impl TryFrom<usize> for ChannelCount {
    type Error = ChannelCountError;
    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            _ => Err(InvalidChannelCount(value)),
        }
    }
}
