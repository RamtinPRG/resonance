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

#[cfg(test)]
mod tests {
    use crate::audio::channels::ChannelCountError::InvalidChannelCount;

    use super::ChannelCount;

    #[test]
    fn acceptable_channel_counts() {
        for i in 0..10 {
            let channel_count = ChannelCount::try_from(i);
            if i == 1 {
                assert!(matches!(channel_count, Ok(ChannelCount::Mono)));
            } else if i == 2 {
                assert!(matches!(channel_count, Ok(ChannelCount::Stereo)));
            } else {
                assert!(matches!(
                    channel_count,
                    Err(InvalidChannelCount(x)) if x == i
                ));
            }
        }
    }
}
