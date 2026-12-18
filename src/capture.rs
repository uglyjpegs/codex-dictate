use base64::Engine as _;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::time::{Duration, Instant};

pub(super) enum Update {
    Level(u8),
    Partial(String),
    Done(String),
    Error(&'static str),
}

pub(super) struct Take {
    pub events: Receiver<Update>,
    stop: Sender<bool>,
}
impl Take {
    pub fn begin(window: usize) -> Self {
        #[cfg(test)]
        if super::SIMULATE.get() {
            return Take::simulated().0;
        }
        let (send, events) = mpsc::channel();
        let (stop, control) = mpsc::channel();
        std::thread::spawn(move || {
            if let Err(msg) = run(&send, control, window) {
                let _ = send.send(Update::Error(msg));
            }
        });
        Self { events, stop }
    }
    pub fn finish(&self) {
        let _ = self.stop.send(true);
    }
}
impl Drop for Take {
    fn drop(&mut self) {
        let _ = self.stop.send(false);
    }
}

struct Decoder(Child);
impl Drop for Decoder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// WASAPI marks remote-audio discontinuities as Xrun, then delivers the
// next valid packet. Only terminal failures should interrupt the take.
fn input_failure(kind: cpal::ErrorKind) -> Option<&'static str> {
    use cpal::ErrorKind::*;
    match kind {
        Xrun => None,
        DeviceNotAvailable | StreamInvalidated | DeviceChanged => {
            Some("Microphone changed or disconnected. Hold Space to reconnect.")
        }
        PermissionDenied => Some("Check Windows microphone access"),
        DeviceBusy => Some("Microphone in use by another application"),
        _ => Some("Audio input failed. Check the Windows default microphone."),
    }
}

fn stream<T: cpal::SizedSample>(
    device: &cpal::Device,
    cfg: cpal::StreamConfig,
    tx: SyncSender<Result<Vec<i16>, &'static str>>,
) -> Result<cpal::Stream, cpal::Error>
where
    f32: cpal::FromSample<T>,
{
    use cpal::Sample;
    let n = usize::from(cfg.channels);
    let err = tx.clone();
    device.build_input_stream(
        cfg,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            if data.is_empty() {
                return;
            }
            let samples = data
                .chunks_exact(n)
                .map(|frame| {
                    let mono = frame.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / n as f32;
                    (mono * 32767.) as i16
                })
                .collect();
            let _ = tx.try_send(Ok(samples));
        },
        move |error| {
            if let Some(reason) = input_failure(error.kind()) {
                let _ = err.try_send(Err(reason));
            }
        },
        None,
    )
}

// Cloud mode must never receive partial recordings, even when preview thresholds
// have been met. A final request always includes the complete recording.
fn request_offset(
    api: bool,
    finished: bool,
    loud: usize,
    bytes: usize,
    next: usize,
    rate: usize,
) -> Option<usize> {
    if finished {
        Some(0)
    } else if !api && loud > rate / 100 && bytes >= next {
        Some(bytes.saturating_sub(20 * rate))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::request_offset;

    #[test]
    fn only_local_mode_can_preview() {
        assert_eq!(
            request_offset(true, false, 500, 400_000, 48_000, 16_000),
            None
        );
        assert_eq!(
            request_offset(false, false, 500, 400_000, 48_000, 16_000),
            Some(80_000)
        );
        for api in [true, false] {
            assert_eq!(
                request_offset(api, true, 500, 400_000, 48_000, 16_000),
                Some(0)
            );
        }
    }

    #[test]
    fn native_sample_rate_controls_preview_length() {
        assert_eq!(
            request_offset(false, false, 600, 1_000_000, 144_000, 48_000),
            Some(40_000)
        );
        assert_eq!(
            request_offset(true, false, 600, 1_000_000, 144_000, 48_000),
            None
        );
    }

    #[test]
    fn remote_audio_discontinuities_are_recoverable() {
        assert!(super::input_failure(cpal::ErrorKind::Xrun).is_none());
        assert!(super::input_failure(cpal::ErrorKind::DeviceNotAvailable).is_some());
    }
}

// Reuse only a Turbo worker with a completed final response. A cancelled
// request drops the child and both pipes, including any late response.
struct Engine {
    decoder: Decoder,
    write: SyncSender<String>,
    lines: Receiver<String>,
    warm: bool,
}
static IDLE: std::sync::Mutex<Option<(Instant, Engine)>> = std::sync::Mutex::new(None);

fn recycle(mut engine: Engine) {
    engine.warm = true;
    let since = Instant::now();
    *IDLE.lock().unwrap() = Some((since, engine));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        let mut slot = IDLE.lock().unwrap();
        if slot.as_ref().is_some_and(|(stamp, _)| *stamp == since) {
            slot.take();
        }
    });
}

fn acquire(turbo: bool) -> Result<Engine, &'static str> {
    if turbo {
        if let Some((_, mut idle)) = IDLE.lock().unwrap().take() {
            if matches!(idle.decoder.0.try_wait(), Ok(None)) {
                return Ok(idle);
            }
        }
    }
    let variable = if turbo {
        "CODEX_DICTATE_PYTHON"
    } else {
        "CODEX_DICTATE_NODE"
    };
    let program = std::env::var_os(variable).ok_or("Start with dictate.ps1")?;
    let worker = std::env::var_os("CODEX_DICTATE_WORKER").ok_or("Start with dictate.ps1")?;
    let mut command = Command::new(program);
    if turbo {
        command.args(["-I", "-u"]);
    }
    let mut decoder = Decoder(
        command
            .arg(worker)
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot start dictation worker")?,
    );
    let stdout = decoder.0.stdout.take().ok_or("No output from decoder")?;
    let (write, requests) = mpsc::sync_channel::<String>(1);
    let mut stdin = decoder.0.stdin.take().ok_or("No input to decoder")?;
    std::thread::spawn(move || {
        for data in requests {
            if writeln!(stdin, "{data}").is_err() {
                break;
            }
        }
    });
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    Ok(Engine {
        decoder,
        write,
        lines,
        warm: false,
    })
}

fn run(out: &Sender<Update>, control: Receiver<bool>, window: usize) -> Result<(), &'static str> {
    let (api, turbo) = match std::env::var("CODEX_DICTATE_MODE").as_deref() {
        Ok("api") => (true, false),
        Ok("turbo") => (false, true),
        Ok("local") | Err(std::env::VarError::NotPresent) => (false, false),
        _ => return Err("Use turbo, local or api for CODEX_DICTATE_MODE"),
    };
    if api
        && std::env::var("CODEX_DICTATE_KEY")
            .unwrap_or_default()
            .trim()
            .is_empty()
    {
        return Err("API mode needs CODEX_DICTATE_KEY");
    }
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No default microphone")?;
    let fmt = device
        .default_input_config()
        .map_err(|_| "Check microphone permissions")?;
    let cfg = fmt.config();
    let rate = cfg.sample_rate as usize;
    let (tx, rx) = mpsc::sync_channel(256);
    let capture = match fmt.sample_format() {
        cpal::SampleFormat::F32 => stream::<f32>(&device, cfg, tx),
        cpal::SampleFormat::I16 => stream::<i16>(&device, cfg, tx),
        cpal::SampleFormat::U16 => stream::<u16>(&device, cfg, tx),
        cpal::SampleFormat::I32 => stream::<i32>(&device, cfg, tx),
        _ => return Err("Unsupported microphone format"),
    }
    .map_err(|_| "Could not open microphone")?;
    if control.try_recv().is_ok() || !super::down() || super::foreground() != window {
        return Err("Hold Space until Listening appears");
    }
    capture.play().map_err(|_| "Microphone could not start")?;
    let mut mic = Some(capture);
    out.send(Update::Level(0)).map_err(|_| "Cancelled")?;
    let engine = acquire(turbo)?;
    let mut ready = engine.warm;
    let lines = &engine.lines;
    let write = &engine.write;
    let pcm_rate = if turbo { rate } else { 16000 };
    let mut pcm = Vec::new();
    let mut phase = 0;
    let mut loud = 0;
    let mut next = 3 * pcm_rate;

    let mut final_sent = false;
    let start = Instant::now();
    let mut level = start;
    let mut finished = None;
    let mut peak = 0;
    loop {
        match control.recv_timeout(Duration::from_millis(12)) {
            Ok(false) | Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(true) => {
                drop(mic.take());
                finished = Some(Instant::now());
            }
            Err(_) => {}
        }
        // The audio thread must also stop if the terminal stalls during a redraw.
        if super::foreground() != window {
            return Err("Dictation cancelled");
        }
        if mic.is_some() && !super::down() {
            drop(mic.take());
            finished = Some(Instant::now());
        }
        for block in rx.try_iter() {
            for x in block? {
                phase += pcm_rate;
                while phase >= rate {
                    phase -= rate;
                    peak = peak.max(x.unsigned_abs());
                    if x.unsigned_abs() > if turbo { 180 } else { 300 } {
                        loud += 1;
                    }
                    pcm.extend(x.to_le_bytes());
                }
            }
        }
        if start.elapsed().as_secs() > 150 || pcm.len() > 240 * pcm_rate {
            return Err("Dictation limit reached");
        }
        if mic.is_some() && level.elapsed().as_millis() >= 65 {
            let _ = out.send(Update::Level(
                ((peak as f32 / 32768.).sqrt() * 16.).min(8.) as u8
            ));
            peak = 0;
            level = Instant::now();
        }
        if let Some(t) = finished {
            if pcm.is_empty() {
                return Err("No audio packets. Check Remote Desktop microphone redirection.");
            }
            if loud < pcm_rate / 100 || pcm.len() < pcm_rate * 2 / 5 {
                return Err("No clear speech detected");
            }
            if t.elapsed().as_secs() > 30 {
                return Err("Transcription timed out");
            }
        }
        match lines.try_recv() {
            Ok(s) if s == "READY" => ready = true,
            Ok(s) if s == "AUTH" => return Err("Check transcription API key and permissions"),
            Ok(s) if s == "LIMIT" => return Err("Check API quota and rate limits"),
            Ok(s) if s == "FAILED" => {
                return Err("Transcription failed. Check connection or model");
            }
            Ok(s) => {
                if let Some(words) = s.strip_prefix("TEXT ") {
                    if final_sent {
                        if words.is_empty() {
                            return Err("No speech detected");
                        }
                        if turbo {
                            recycle(engine);
                        }
                        let _ = out.send(Update::Done(words.to_owned()));
                        return Ok(());
                    }
                    let _ = out.send(Update::Partial(words.to_owned()));
                    ready = true;
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err(if api {
                    "API worker failed. Check Node.js"
                } else if turbo {
                    "Check Turbo setup, CUDA libraries and model"
                } else {
                    "Check local model, WebGPU and npm dependencies"
                });
            }
            Err(_) => {}
        }
        if !ready {
            continue;
        }
        if let Some(offset) =
            request_offset(api, finished.is_some(), loud, pcm.len(), next, pcm_rate)
        {
            final_sent = finished.is_some();
            let payload = base64::engine::general_purpose::STANDARD.encode(&pcm[offset..]);
            let request = if turbo {
                let kind = if final_sent { "final" } else { "preview" };
                format!("{rate} {kind} {payload}")
            } else {
                payload
            };
            write
                .try_send(request)
                .map_err(|_| "Decoder input unavailable")?;
            ready = false;
            next = pcm.len() + 3 * pcm_rate;
        }
    }
}
#[cfg(test)]
impl Take {
    pub(super) fn simulated() -> (Take, Sender<Update>) {
        let (send, events) = mpsc::channel();
        let (stop, _) = mpsc::channel();
        (Take { events, stop }, send)
    }
}
