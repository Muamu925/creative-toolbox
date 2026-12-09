use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

#[link(name = "kernel32")]
extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

pub struct KeepAwakeGuard {
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl KeepAwakeGuard {
    pub fn start() -> Result<Self, String> {
        const CONTINUOUS: u32 = 0x8000_0000;
        let (stop, stopped) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(0);
        let worker = thread::Builder::new()
            .name("windows-keep-awake".into())
            .spawn(move || {
                let active = unsafe { SetThreadExecutionState(CONTINUOUS | 0x3) != 0 };
                if ready.send(active).is_ok() && active {
                    let _ = stopped.recv();
                }
                if active {
                    unsafe { SetThreadExecutionState(CONTINUOUS) };
                }
            })
            .map_err(|e| format!("无法启动防休眠守护：{e}"))?;
        let guard = Self {
            stop,
            worker: Some(worker),
        };
        if started.recv() == Ok(true) {
            Ok(guard)
        } else {
            Err("Windows 未接受防休眠请求".into())
        }
    }
}

impl Drop for KeepAwakeGuard {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
