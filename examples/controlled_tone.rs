use std::io::{self, Write};

use resonance::{
    dsp::{Gain, GraphBuilder, Oscillator, Waveform},
    io::{ControlCommand, OutputDevice, OutputRenderer},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Open the default audio device.
    let device = OutputDevice::open_default()?;

    let sample_rate = device.sample_rate();
    let channels = device.channels();
    let block_frames = 128;

    // Create the oscillator.
    let oscillator = Oscillator::new(440.0, sample_rate, Waveform::Sine)?;

    // Build the audio processing graph.
    let mut builder = GraphBuilder::new();

    let input = builder.input();
    let gain = builder.add_processor(Gain::new(0.05)?);

    builder.connect(input, gain)?;

    let graph = builder.compile(gain, block_frames, channels, sample_rate)?;

    // Create the renderer and its control handle.
    let mut renderer = OutputRenderer::new(oscillator, graph)?;
    let mut control = renderer.enable_control(64)?;

    // Transfer renderer ownership to the audio callback.
    let playback = device.build_stream(renderer)?;

    // Gain transitions last approximately 10 milliseconds.
    let ramp_frames = (sample_rate.hz() as usize / 100).max(1);

    playback.play()?;

    println!("Resonance — Interactive tone generator");
    println!("Sample rate: {} Hz", sample_rate.hz());
    println!("Channels: {}", channels.count());
    println!("Block size: {block_frames} frames");

    print_help();

    let stdin = io::stdin();
    let mut line = String::new();

    loop {
        print!("resonance> ");
        io::stdout().flush()?;

        line.clear();

        if stdin.read_line(&mut line)? == 0 {
            break;
        }

        let mut args = line.split_whitespace();

        let Some(command) = args.next() else {
            continue;
        };

        let message = match command {
            "freq" => match args.next().and_then(|s| s.parse::<f64>().ok()) {
                Some(frequency) => ControlCommand::SetFrequency(frequency),
                None => {
                    eprintln!("Usage: freq <frequency>");
                    continue;
                }
            },

            "wave" => {
                let waveform = match args.next() {
                    Some("sine") => Waveform::Sine,
                    Some("square") => Waveform::Square,
                    Some("triangle") => Waveform::Triangle,
                    Some("sawtooth") => Waveform::Sawtooth,

                    Some("pulse") => match args.next().and_then(|s| s.parse::<f64>().ok()) {
                        Some(duty_cycle) => Waveform::Pulse { duty_cycle },
                        None => {
                            eprintln!("Usage: wave pulse <duty_cycle>");
                            continue;
                        }
                    },

                    _ => {
                        eprintln!("Unknown waveform.");
                        continue;
                    }
                };

                ControlCommand::SetWaveform(waveform)
            }

            "gain" => {
                match (
                    args.next().and_then(|s| s.parse::<f32>().ok()),
                    args.next().and_then(|s| s.parse::<usize>().ok()),
                ) {
                    (Some(gain), Some(ramp_frames)) => {
                        ControlCommand::SetMasterGain { gain, ramp_frames }
                    }
                    _ => {
                        eprintln!("Usage: gain <value> <ramp_frames>");
                        continue;
                    }
                }
            }

            "reset" => ControlCommand::Reset,

            "mute" => ControlCommand::SetMasterGain {
                gain: 0.0,
                ramp_frames,
            },

            "unmute" => ControlCommand::SetMasterGain {
                gain: 1.0,
                ramp_frames,
            },

            "stats" => {
                println!("Render errors: {}", playback.render_errors());
                println!("Stream errors: {}", playback.stream_errors());
                continue;
            }

            "help" => {
                print_help();
                continue;
            }

            "quit" | "exit" => break,

            _ => {
                eprintln!("Unknown command. Type 'help'.");
                continue;
            }
        };

        if let Err(error) = control.send(message) {
            eprintln!("Control error: {error}");
        }
    }

    playback.pause()?;

    println!("Render errors: {}", playback.render_errors());
    println!("Stream errors: {}", playback.stream_errors());
    println!("Playback stopped.");

    Ok(())
}

fn print_help() {
    println!(
        "
Available commands:

  freq <hz>          Change oscillator frequency
  wave sine          Select sine waveform
  wave square        Select square waveform
  wave triangle      Select triangle waveform
  wave sawtooth      Select sawtooth waveform
  wave pulse <duty>  Select pulse waveform
  gain <0..1> <frames>  Adjust master gain over N frames
  mute               Mute output
  unmute             Restore master gain to 1
  reset              Reset DSP state
  stats              Display error counters
  help               Display commands
  quit               Stop playback and exit
"
    );
}
