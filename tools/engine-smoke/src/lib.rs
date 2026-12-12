//! Tests the actual Handy inference modules without initializing the GUI.
mod audio_toolkit;
#[path = "../../../src-tauri/src/engine_supervisor/mod.rs"]
pub mod engine_supervisor;
#[path = "../../../src-tauri/src/memory.rs"]
mod memory;

pub fn init_for_test() {
    memory::init_allocator();
}

#[cfg(test)]
mod tests {
    use super::engine_supervisor::*;
    use std::path::PathBuf;
    use transcribe_cpp::{Backend, RunOptions, StreamOptions};

    #[test]
    fn devices_are_cpu_and_failed_load_can_be_unloaded() {
        super::init_for_test();
        // Even a persisted GPU preference must not enable GPU code here.
        let engine = EngineSupervisor::new(true);
        let devices = engine.devices().expect("CPU devices available");
        assert!(!devices.is_empty());
        assert!(devices.iter().all(|d| !d.is_gpu()));
        assert!(engine
            .load(LoadSpec {
                path: PathBuf::from("/nonexistent/handy-test-model.gguf"),
                backend: Backend::Auto,
                device: DeviceSelector::Auto,
            })
            .is_err());
        engine.unload().wait();
        assert!(engine.loaded().is_none());
    }

    #[test]
    #[ignore = "requires HANDY_TEST_MODEL and HANDY_TEST_WAV"]
    fn real_model_cancel_transcribe_unload_reload() {
        let engine = EngineSupervisor::new(true);
        let spec = LoadSpec {
            path: PathBuf::from(std::env::var_os("HANDY_TEST_MODEL").expect("model path")),
            backend: Backend::Auto,
            device: DeviceSelector::Auto,
        };
        let info = engine.load(spec.clone()).expect("load model in process");
        assert!(!info.on_gpu);
        let wav = std::env::var_os("HANDY_TEST_WAV").expect("WAV path");
        let mut reader = hound::WavReader::open(wav).expect("read WAV");
        assert_eq!(reader.spec().sample_rate, 16000);
        assert_eq!(reader.spec().channels, 1);
        let pcm: Vec<f32> = reader
            .samples::<i16>()
            .map(|s| s.expect("sample") as f32 / 32768.0)
            .collect();
        let mark = engine.cancel_mark();
        engine.cancel();
        assert!(matches!(
            engine.transcribe_since(mark, pcm.clone(), RunOptions::default()),
            Err(EngineError::Cancelled)
        ));
        for _ in 0..2 {
            let transcript = engine
                .transcribe(pcm.clone(), RunOptions::default())
                .expect("transcribe");
            println!("Transcript: {}", transcript.text);
            assert!(transcript.text.to_lowercase().contains("country"));
        }
        if info.capabilities.supports_streaming {
            let stream = engine
                .start_stream(RunOptions::default(), StreamOptions::default(), |_| {})
                .expect("start stream");
            for frame in pcm.chunks(1600) {
                stream.feed(frame.to_vec());
            }
            let finalized = stream
                .finalize(false)
                .expect("finalize stream")
                .expect("stream result");
            println!("Stream transcript: {}", finalized.text.full);
            assert!(finalized.text.full.to_lowercase().contains("country"));
            // Dropping a stream must reset its borrow before a batch run.
            let stream = engine
                .start_stream(RunOptions::default(), StreamOptions::default(), |_| {})
                .expect("restart stream");
            stream.feed(pcm[..1600].to_vec());
            drop(stream);
            assert!(engine
                .transcribe(pcm.clone(), RunOptions::default())
                .is_ok());
        }
        #[cfg(target_os = "linux")]
        for task in std::fs::read_dir("/proc/self/task").expect("task list") {
            if let Ok(children) =
                std::fs::read_to_string(task.expect("task").path().join("children"))
            {
                assert!(
                    children.trim().is_empty(),
                    "inference spawned a child process: {children}"
                );
            }
        }
        engine.unload().wait();
        assert!(engine.loaded().is_none());
        assert!(engine.load(spec).is_ok());
        engine.unload().wait();
    }
}
