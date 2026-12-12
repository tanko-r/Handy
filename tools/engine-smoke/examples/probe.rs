//! Headless check of the same inference modules used by the custom app.
use handy_engine_smoke::engine_supervisor::{DeviceSelector, EngineSupervisor, LoadSpec};
use std::path::PathBuf;
use transcribe_cpp::{Backend, RunOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: probe MODEL 16KHZ_MONO_WAV".into());
    }
    handy_engine_smoke::init_for_test();
    let engine = EngineSupervisor::new(false);
    let info = engine.load(LoadSpec {
        path: PathBuf::from(&args[0]),
        backend: Backend::Cpu,
        device: DeviceSelector::Auto,
    })?;
    assert!(!info.on_gpu);
    println!(
        "Handy in-process CPU engine: pid {}, model {}, device {}",
        std::process::id(),
        info.arch,
        info.device
    );
    let mut wav = hound::WavReader::open(PathBuf::from(&args[1]))?;
    if wav.spec().sample_rate != 16000
        || wav.spec().channels != 1
        || wav.spec().bits_per_sample != 16
    {
        return Err("input must be 16 kHz mono 16-bit PCM WAV".into());
    }
    let pcm = wav
        .samples::<i16>()
        .map(|s| s.map(|v| v as f32 / 32768.0))
        .collect::<Result<Vec<_>, _>>()?;
    println!("{}", engine.transcribe(pcm, RunOptions::default())?.text);
    engine.unload().wait();
    println!("Model unloaded successfully");
    Ok(())
}
