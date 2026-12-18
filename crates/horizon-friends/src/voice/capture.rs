use super::processing::{INPUT_FRAME, INPUT_RATE, Transmitter};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::JoinHandle,
    time::Duration,
};

pub struct Capture {
    pub talking: Arc<AtomicBool>,
    pub speaking: Arc<AtomicBool>,
    pub open_mic: Arc<AtomicBool>,
    pub noise_suppression: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    pub packets: Receiver<Result<Vec<u8>, String>>,
    worker: Option<JoinHandle<()>>,
}
impl Capture {
    /// No device is touched until the caller has user opt-in AND a server grant.
    pub fn start(device_name: Option<String>) -> Self {
        let talking = Arc::new(AtomicBool::new(false));
        let speaking = Arc::new(AtomicBool::new(false));
        let active = speaking.clone();
        let open_mic = Arc::new(AtomicBool::new(false));
        let open = open_mic.clone();
        let noise_suppression = Arc::new(AtomicBool::new(true));
        let noise = noise_suppression.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let gate = talking.clone();
        let stopped = stop.clone();
        let (send, packets) = mpsc::sync_channel(8);
        let startup_errors = send.clone();
        let worker = std::thread::Builder::new()
            .name("Horizon microphone".into())
            .spawn(move || {
                let result = (|| -> Result<(), String> {
                    let host = cpal::default_host();
                    let device = if let Some(name) = device_name {
                        host.input_devices()
                            .map_err(|e| e.to_string())?
                            .find(|d| d.name().ok().as_deref() == Some(&name))
                    } else {
                        host.default_input_device()
                    }
                    .ok_or("No microphone")?;
                    let supported = device.default_input_config().map_err(|e| e.to_string())?;
                    let format = supported.sample_format();
                    let config: cpal::StreamConfig = supported.into();
                    let (raw, frames) = mpsc::sync_channel(3);
                    let stream = match format {
                        cpal::SampleFormat::F32 => {
                            build::<f32>(&device, &config, raw, gate.clone(), send.clone())?
                        }
                        cpal::SampleFormat::I16 => {
                            build::<i16>(&device, &config, raw, gate.clone(), send.clone())?
                        }
                        cpal::SampleFormat::U16 => {
                            build::<u16>(&device, &config, raw, gate.clone(), send.clone())?
                        }
                        _ => return Err("Unsupported microphone sample format".into()),
                    };
                    let mut transmitter = Transmitter::new()?;
                    stream.play().map_err(|e| e.to_string())?;
                    while !stopped.load(Ordering::Acquire) {
                        let received = frames.recv_timeout(Duration::from_millis(50));
                        if !gate.load(Ordering::Acquire) {
                            transmitter.pause();
                            active.store(false, Ordering::Release);
                            continue;
                        }
                        let Ok(frame) = received else {
                            continue;
                        };
                        let transmission = transmitter.process(
                            &frame,
                            open.load(Ordering::Acquire),
                            noise.load(Ordering::Acquire),
                            true,
                        )?;
                        active.store(transmission.speaking, Ordering::Release);
                        for packet in transmission.packets {
                            let _ = send.try_send(Ok(packet));
                        }
                    }
                    active.store(false, Ordering::Release);
                    drop(stream);
                    Ok(())
                })();
                if let Err(error) = result {
                    let _ = send.try_send(Err(error));
                }
            })
            .map_err(|error| {
                let _ = startup_errors.try_send(Err(error.to_string()));
            })
            .ok();
        Self {
            talking,
            speaking,
            open_mic,
            noise_suppression,
            stop,
            packets,
            worker,
        }
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.talking.store(false, Ordering::Release);
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn build<T: cpal::SizedSample>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    send: SyncSender<[f32; INPUT_FRAME]>,
    talking: Arc<AtomicBool>,
    errors: SyncSender<Result<Vec<u8>, String>>,
) -> Result<cpal::Stream, String>
where
    f32: cpal::FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    let rate = config.sample_rate.0;
    let mut phase = 0u32;
    let mut frame = [0.0; INPUT_FRAME];
    let mut len = 0;
    let mut filtered = 0.0f32;
    device
        .build_input_stream(
            config,
            move |input: &[T], _| {
                if !talking.load(Ordering::Acquire) {
                    len = 0;
                    phase = 0;
                    filtered = 0.0;
                    return;
                }
                for samples in input.chunks_exact(channels) {
                    let mono =
                        samples.iter().map(|v| v.to_sample::<f32>()).sum::<f32>() / channels as f32;
                    filtered += (mono - filtered) * 0.65;
                    phase += INPUT_RATE;
                    while phase >= rate {
                        phase -= rate;
                        frame[len] = if filtered.is_finite() {
                            filtered.clamp(-1.0, 1.0)
                        } else {
                            0.0
                        };
                        len += 1;
                        if len == INPUT_FRAME {
                            let _ = send.try_send(frame);
                            len = 0;
                        }
                    }
                }
            },
            move |error| {
                let _ = errors.try_send(Err(error.to_string()));
            },
            None,
        )
        .map_err(|e| e.to_string())
}
