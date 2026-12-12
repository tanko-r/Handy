//! CPU inference transport inside Handy. No native inference subprocess.
//!
//! Cancellation discards the result after the native call returns. Closing the
//! channel stops the loop, and Drop joins it before another model can load.
//! Threads cannot safely be killed: native hangs require restarting Handy and
//! native aborts/access violations terminate Handy along with the engine.

use super::*;
use crate::engine_supervisor::worker::{serve_requests, Incoming};
use std::io::Cursor;
use std::thread::JoinHandle;

pub(super) struct Control {
    pub(super) pid: u32,
    requests: Mutex<Option<mpsc::Sender<Incoming>>>,
}

impl Control {
    pub(super) fn send(&self, frame: Vec<u8>) -> bool {
        let Ok(Some((request, pcm))) = read_message::<Request>(&mut Cursor::new(frame)) else {
            return false;
        };
        lock(&self.requests)
            .as_ref()
            .is_some_and(|tx| tx.send(Incoming { request, pcm }).is_ok())
    }

    fn close(&self) {
        lock(&self.requests).take();
    }

    // Called by the supervisor on cancellation. Do not terminate the process
    // or detach native work; wait() consumes its response and Drop joins it.
    pub(super) fn kill(&self) {
        self.close();
    }
}

pub(super) struct Worker {
    pub(super) control: Arc<Control>,
    responses: mpsc::Receiver<Response>,
    thread: Option<JoinHandle<i32>>,
    pub(super) info: Option<LoadedInfo>,
}

impl Worker {
    pub(super) fn spawn(_cpu_only: bool) -> io::Result<Self> {
        let (tx, requests) = mpsc::channel();
        let (responses_tx, responses) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("transcribe-in-process".into())
            .spawn(move || {
                serve_requests(
                    requests,
                    |response| {
                        responses_tx
                            .send(response)
                            .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))
                    },
                    true,
                )
            })?;
        info!(
            "Started in-process CPU transcription thread in Handy pid {}",
            std::process::id()
        );
        Ok(Self {
            control: Arc::new(Control {
                pid: std::process::id(),
                requests: Mutex::new(Some(tx)),
            }),
            responses,
            thread: Some(thread),
            info: None,
        })
    }

    pub(super) fn load(&mut self, spec: &LoadSpec) -> Result<LoadedInfo, Failure> {
        let request = Request::Load {
            path: spec.path.clone(),
            backend: Backend::Cpu,
            device: DeviceSelector::Auto,
        };
        match self.call(&request, None, LOAD_TIMEOUT)? {
            Response::Loaded(info) => {
                self.info = Some(info.clone());
                Ok(info)
            }
            other => Err(unexpected(&other)),
        }
    }

    pub(super) fn call(
        &mut self,
        request: &Request,
        pcm: Option<&[f32]>,
        deadline: Duration,
    ) -> Result<Response, Failure> {
        if !self.control.send(encode_request(request, pcm)?) {
            return Err(self.died());
        }
        self.wait(request, deadline)
    }

    pub(super) fn wait(
        &mut self,
        _request: &Request,
        _deadline: Duration,
    ) -> Result<Response, Failure> {
        // No process-style timeout/restart: it could leave the old native model
        // computing while a replacement starts. Always keep a single owner.
        match self.responses.recv() {
            Ok(Response::Error(message)) => Err(Failure::Remote(message)),
            Ok(Response::BackendError(message)) => Err(Failure::Backend(message)),
            Ok(response) => Ok(response),
            Err(_) => Err(self.died()),
        }
    }

    pub(super) fn died(&mut self) -> Failure {
        Failure::Crashed("in-process inference thread stopped".into())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.control.close();
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                error!("In-process transcription thread panicked");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_waits_for_active_call_and_joins_before_replacement() {
        let (requests_tx, requests) = mpsc::channel::<Incoming>();
        let (responses_tx, responses) = mpsc::channel();
        let (entered_tx, entered) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let native = thread::spawn(move || {
            requests.recv().expect("request received");
            entered_tx.send(()).expect("entered");
            released.recv().expect("release native call");
            responses_tx.send(Response::Ok).expect("response");
            0
        });
        let worker = Worker {
            control: Arc::new(Control {
                pid: std::process::id(),
                requests: Mutex::new(Some(requests_tx)),
            }),
            responses,
            thread: Some(native),
            info: None,
        };
        let shared = Arc::new(Shared::default());
        let mut owner = Owner {
            shared: Arc::clone(&shared),
            worker: Some(worker),
            spec: None,
            stream: None,
            unloads_done: 0,
            gpu_backend_error: false,
        };
        let (commands, _queue) = mpsc::channel();
        let engine = EngineSupervisor { commands, shared };
        let (done_tx, done) = mpsc::channel();
        let caller = thread::spawn(move || {
            let result = owner.call_work(
                &Request::Run {
                    options: RunOptions::default(),
                },
                None,
                Duration::from_secs(1),
                0,
            );
            done_tx
                .send((
                    matches!(result, Err(Failure::Cancelled)),
                    owner.worker.is_none(),
                ))
                .expect("done");
        });
        entered
            .recv_timeout(Duration::from_secs(5))
            .expect("native call entered");
        engine.cancel();
        assert!(matches!(
            done.recv_timeout(Duration::from_millis(50)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        release.send(()).expect("release");
        assert_eq!(
            done.recv_timeout(Duration::from_secs(5))
                .expect("cancelled and joined"),
            (true, true)
        );
        caller.join().expect("caller joined");
    }
}
