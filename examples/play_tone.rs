use std::{error::Error, thread, time::Duration};

use resonance::{
    dsp::{Gain, GraphBuilder, Oscillator, Waveform},
    io::{OutputDevice, OutputRenderer},
};

fn main() -> Result<(), Box<dyn Error>> {
    let device = OutputDevice::open_default()?;

    let sample_rate = device.sample_rate();
    let channels = device.channels();

    println!("Sample rate: {} Hz", sample_rate.hz());
    println!("Channels: {}", channels.count());

    let oscillator = Oscillator::new(440.0, sample_rate, Waveform::Sine)?;

    let mut builder = GraphBuilder::new();

    let input = builder.input();
    let gain = builder.add_processor(Gain::new(0.05)?);

    builder.connect(input, gain)?;

    let graph = builder.compile(gain, 128, channels, sample_rate)?;

    let renderer = OutputRenderer::new(oscillator, graph)?;

    let playback = device.build_stream(renderer)?;

    println!("Playing tone...");

    playback.play()?;

    thread::sleep(Duration::from_secs(3));

    playback.pause()?;

    println!("Render errors: {}", playback.render_errors());
    println!("Stream errors: {}", playback.stream_errors());

    Ok(())
}
