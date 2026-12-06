//! Public API integration tests for the core audio primitives.
use resonance::audio::{AudioBuffer, ChannelCount, Sample, SampleRate};

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0),
        "expected {expected}, got {actual}"
    );
}

fn rate(hz: u32) -> SampleRate {
    SampleRate::new(hz).expect("nonzero sample rate")
}

fn from_samples(samples: Vec<Sample>, channels: ChannelCount) -> AudioBuffer {
    // Avoid imposing a Debug requirement on AudioBufferError.
    match AudioBuffer::from_samples(samples, channels, SampleRate::default()) {
        Ok(buffer) => buffer,
        Err(_) => panic!("valid interleaved samples were rejected"),
    }
}

#[test]
fn sample_is_f32() {
    let sample: Sample = 0.25_f32;
    let value: f32 = sample;
    assert_eq!(value, 0.25);
}

#[test]
fn sample_rate_rejects_zero() {
    assert!(SampleRate::new(0).is_err());
}

#[test]
fn sample_rate_accepts_nonzero_values() {
    for hz in [1, 44_100, 48_000, 96_000, u32::MAX] {
        assert_eq!(rate(hz).hz(), hz);
    }
}

#[test]
fn default_sample_rate_is_48_khz() {
    assert_eq!(SampleRate::default(), rate(48_000));
}

#[test]
fn sample_period_is_in_seconds() {
    for hz in [1, 2, 44_100, 48_000, 96_000] {
        assert_close(rate(hz).sample_period() * f64::from(hz), 1.0);
    }
}

#[test]
fn channel_count_conversions() {
    for (count, expected) in [(1, ChannelCount::Mono), (2, ChannelCount::Stereo)] {
        assert_eq!(expected.count(), count);
        assert!(matches!(ChannelCount::try_from(count), Ok(value) if value == expected));
    }
    for count in [0, 3, 4, 8, usize::MAX] {
        assert!(ChannelCount::try_from(count).is_err());
    }
}

#[test]
fn new_buffers_are_silent_and_have_correct_dimensions() {
    for channels in [ChannelCount::Mono, ChannelCount::Stereo] {
        for frames in [0, 1, 17, 512] {
            let buffer = AudioBuffer::new(frames, channels, rate(44_100));
            assert_eq!(buffer.frame_count(), frames);
            assert_eq!(buffer.sample_count(), frames * channels.count());
            assert_eq!(buffer.samples().len(), buffer.sample_count());
            assert_eq!(buffer.channels(), channels);
            assert_eq!(buffer.sample_rate(), rate(44_100));
            assert_eq!(buffer.is_empty(), frames == 0);
            assert!(buffer.samples().iter().all(|&sample| sample == 0.0));
        }
    }
}

#[test]
fn from_samples_preserves_values_and_metadata() {
    let buffer = match AudioBuffer::from_samples(
        vec![0.1, -0.2, 0.3, -0.4],
        ChannelCount::Stereo,
        rate(96_000),
    ) {
        Ok(buffer) => buffer,
        Err(_) => panic!("valid samples rejected"),
    };
    assert_eq!(buffer.samples(), &[0.1, -0.2, 0.3, -0.4]);
    assert_eq!(buffer.frame_count(), 2);
    assert_eq!(buffer.sample_count(), 4);
    assert_eq!(buffer.channels(), ChannelCount::Stereo);
    assert_eq!(buffer.sample_rate(), rate(96_000));
    assert!(!buffer.is_empty());
}

#[test]
fn from_samples_reuses_owned_allocation() {
    let samples = vec![0.1, 0.2, 0.3, 0.4];
    let original_ptr = samples.as_ptr();
    let buffer = from_samples(samples, ChannelCount::Stereo);
    assert_eq!(buffer.samples().as_ptr(), original_ptr);
}

#[test]
fn invalid_stereo_sample_lengths_are_rejected() {
    for len in [1, 3, 5, 101] {
        assert!(
            AudioBuffer::from_samples(vec![0.0; len], ChannelCount::Stereo, SampleRate::default(),)
                .is_err()
        );
    }
}

#[test]
fn odd_mono_sample_lengths_are_valid() {
    let buffer = from_samples(vec![0.1, 0.2, 0.3], ChannelCount::Mono);
    assert_eq!(buffer.frame_count(), 3);
    assert_eq!(buffer.sample_count(), 3);
}

#[test]
fn duration_depends_on_frames_not_samples() {
    for channels in [ChannelCount::Mono, ChannelCount::Stereo] {
        for hz in [44_100, 48_000, 96_000] {
            let second = AudioBuffer::new(hz as usize, channels, rate(hz));
            assert_close(second.duration(), 1.0);
            let block = AudioBuffer::new(512, channels, rate(hz));
            assert_close(block.duration(), 512.0 / f64::from(hz));
        }
    }
}

#[test]
fn frame_access_respects_interleaving() {
    let stereo = from_samples(vec![0.1, -0.1, 0.2, -0.2, 0.3, -0.3], ChannelCount::Stereo);
    assert_eq!(stereo.frame(0), Some(&[0.1, -0.1][..]));
    assert_eq!(stereo.frame(1), Some(&[0.2, -0.2][..]));
    assert_eq!(stereo.frame(2), Some(&[0.3, -0.3][..]));
    let mono = from_samples(vec![0.1, 0.2], ChannelCount::Mono);
    assert_eq!(mono.frame(1), Some(&[0.2][..]));
}

#[test]
fn mutable_frame_access_changes_only_selected_frame() {
    let mut buffer = from_samples(vec![0.1, -0.1, 0.2, -0.2, 0.3, -0.3], ChannelCount::Stereo);
    buffer
        .frame_mut(1)
        .expect("frame exists")
        .copy_from_slice(&[0.8, -0.8]);
    assert_eq!(buffer.samples(), &[0.1, -0.1, 0.8, -0.8, 0.3, -0.3]);
}

#[test]
fn mutable_samples_access_changes_underlying_data() {
    let mut buffer = AudioBuffer::new(2, ChannelCount::Stereo, SampleRate::default());
    buffer.samples_mut().copy_from_slice(&[0.1, 0.2, 0.3, 0.4]);
    assert_eq!(buffer.frame(1), Some(&[0.3, 0.4][..]));
    assert_eq!(buffer.sample_count(), 4);
}

#[test]
fn get_returns_correct_sample() {
    let buffer = from_samples(vec![0.1, -0.1, 0.2, -0.2], ChannelCount::Stereo);
    assert_eq!(buffer.get(0, 0), Some(0.1));
    assert_eq!(buffer.get(0, 1), Some(-0.1));
    assert_eq!(buffer.get(1, 0), Some(0.2));
    assert_eq!(buffer.get(1, 1), Some(-0.2));
    let mono = from_samples(vec![0.1, 0.2], ChannelCount::Mono);
    assert_eq!(mono.get(1, 0), Some(0.2));
    assert_eq!(mono.get(0, 1), None);
}

#[test]
fn out_of_bounds_access_is_safe_even_for_extreme_indices() {
    for channels in [ChannelCount::Mono, ChannelCount::Stereo] {
        let mut buffer = AudioBuffer::new(3, channels, SampleRate::default());
        for index in [3, 4, usize::MAX / 2 + 1, usize::MAX] {
            assert!(buffer.frame(index).is_none());
            assert!(buffer.frame_mut(index).is_none());
            assert_eq!(buffer.get(index, 0), None);
        }
        for channel in [channels.count(), channels.count() + 1, usize::MAX] {
            assert_eq!(buffer.get(0, channel), None);
        }
        assert_eq!(buffer.get(usize::MAX, usize::MAX), None);
    }
}

#[test]
fn clear_and_fill_preserve_dimensions_metadata_and_storage() {
    let mut buffer = AudioBuffer::new(3, ChannelCount::Stereo, rate(44_100));
    let ptr = buffer.samples().as_ptr();
    for value in [0.75, -0.5, 2.0] {
        buffer.fill(value);
        assert_eq!(buffer.samples(), &[value; 6]);
        assert_eq!(buffer.samples().as_ptr(), ptr);
        buffer.clear();
        assert_eq!(buffer.samples(), &[0.0; 6]);
        assert_eq!(buffer.samples().as_ptr(), ptr);
        assert_eq!(buffer.frame_count(), 3);
        assert_eq!(buffer.sample_count(), 6);
        assert_eq!(buffer.channels(), ChannelCount::Stereo);
        assert_eq!(buffer.sample_rate(), rate(44_100));
        assert!(!buffer.is_empty());
    }
}

#[test]
fn samples_outside_nominal_range_are_not_clipped() {
    let mut buffer = from_samples(vec![2.5, -3.0], ChannelCount::Stereo);
    assert_eq!(buffer.samples(), &[2.5, -3.0]);
    buffer.samples_mut()[0] = 4.0;
    buffer.frame_mut(0).expect("frame exists")[1] = -4.0;
    assert_eq!(buffer.samples(), &[4.0, -4.0]);
    buffer.fill(-2.0);
    assert_eq!(buffer.samples(), &[-2.0, -2.0]);
}

#[test]
fn empty_buffers_are_valid() {
    for channels in [ChannelCount::Mono, ChannelCount::Stereo] {
        for mut buffer in [
            AudioBuffer::new(0, channels, SampleRate::default()),
            from_samples(Vec::new(), channels),
        ] {
            assert!(buffer.is_empty());
            assert_eq!(buffer.sample_count(), 0);
            assert_eq!(buffer.frame_count(), 0);
            assert_eq!(buffer.duration(), 0.0);
            assert_eq!(buffer.channels(), channels);
            assert_eq!(buffer.sample_rate(), SampleRate::default());
            assert!(buffer.samples().is_empty());
            assert!(buffer.samples_mut().is_empty());
            assert!(buffer.frame(0).is_none());
            assert!(buffer.frame_mut(0).is_none());
            assert_eq!(buffer.get(0, 0), None);
            buffer.fill(1.0);
            buffer.clear();
            assert!(buffer.is_empty());
        }
    }
}

#[test]
#[should_panic]
fn constructor_rejects_frame_count_overflow() {
    // Twice this count wraps to zero if multiplication is unchecked.
    // No huge allocation is needed to exercise this particular edge case.
    let _ = AudioBuffer::new(
        usize::MAX / 2 + 1,
        ChannelCount::Stereo,
        SampleRate::default(),
    );
}
