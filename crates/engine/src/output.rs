//! The audio device and the thread that owns its stream. What the stream plays comes from
//! [`Renderer`].

#[cfg(windows)]
mod wasapi_stream;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, OutputCallbackInfo, StreamConfig};
use rtrb::{Consumer, Producer};

use crate::error::EngineError;
use crate::published::Published;
use crate::renderer::{Control, Renderer, Retired};

/// The buffer the stream asks the device for.
pub const REQUESTED_BUFFER_FRAMES: u32 = 256;

/// How the stream asks for the output device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputMode {
    /// Shared with other programs, at the shortest period the system's mixer allows.
    #[default]
    Shared,
    /// The device for this program alone, at [`REQUESTED_BUFFER_FRAMES`] where it allows that.
    /// Other programs cannot play sound meanwhile. Only Windows has it; elsewhere, or when the
    /// device refuses, the stream is shared.
    Exclusive,
}

/// The device as the stream opened it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    /// The mode the device accepted, which is shared when exclusive use was refused.
    pub mode: OutputMode,
    pub requested_buffer_frames: u32,
    /// The period the device runs its callback at, whatever was asked for.
    pub period_frames: u32,
}

/// The open stream. It lives on its own thread, which drops it when this is dropped.
pub(crate) struct Output {
    stop: Option<mpsc::Sender<()>>,
    /// Read by a render loop that runs on the output thread itself, which cannot wait on `stop`.
    stopping: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub device: Device,
}

impl Drop for Output {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(crate) struct Opened {
    pub output: Output,
    pub controls: Producer<Control>,
    pub retired: Consumer<Retired>,
}

pub(crate) fn open(
    published: &Arc<Published>,
    epoch: Instant,
    force_silent: bool,
    mode: OutputMode,
) -> Result<Opened, EngineError> {
    if force_silent || use_silent_output() {
        return open_silent(published, epoch);
    }
    let (renderer, controls, retired) = Renderer::new(published, epoch);
    let (ready, opened) = mpsc::sync_channel(1);
    let (stop, stopped) = mpsc::channel::<()>();
    let stopping = Arc::new(AtomicBool::new(false));
    let for_thread = Arc::clone(published);
    let stopping_for_thread = Arc::clone(&stopping);
    let thread = thread::Builder::new()
        .name("audio output".to_owned())
        .spawn(move || {
            #[cfg(windows)]
            let renderer = match wasapi_stream::Stream::open(mode, &for_thread) {
                Ok(stream) => {
                    let _ = ready.send(Ok(stream.device.clone()));
                    stream.run(renderer, &stopping_for_thread);
                    return;
                }
                // The device refused both modes through WASAPI directly, so cpal gets a go.
                Err(_) => renderer,
            };
            #[cfg(not(windows))]
            let _ = (mode, &stopping_for_thread);
            match start(renderer, &for_thread) {
                Ok((stream, device)) => {
                    let _ = ready.send(Ok(device));
                    let _ = stopped.recv();
                    drop(stream);
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            }
        })
        .map_err(EngineError::Thread)?;
    let device = opened.recv().map_err(|_| EngineError::OutputGone)??;
    Ok(Opened {
        output: Output {
            stop: Some(stop),
            stopping,
            thread: Some(thread),
            device,
        },
        controls,
        retired,
    })
}

fn use_silent_output() -> bool {
    matches!(
        std::env::var("RESONANCE_SILENT_AUDIO").as_deref(),
        Ok("1" | "true")
    )
}

fn open_silent(published: &Arc<Published>, epoch: Instant) -> Result<Opened, EngineError> {
    const SILENT_RATE: u32 = 48_000;
    const SILENT_CHANNELS: u16 = 2;
    const SILENT_PERIOD_FRAMES: u32 = 480;
    let (mut renderer, controls, retired) = Renderer::new(published, epoch);
    renderer.set_format(SILENT_RATE, usize::from(SILENT_CHANNELS));
    published
        .counters
        .period_frames
        .store(SILENT_PERIOD_FRAMES, Ordering::Relaxed);
    let (stop, stopped) = mpsc::channel::<()>();
    let thread = thread::Builder::new()
        .name("silent audio output".to_owned())
        .spawn(move || {
            let mut out =
                vec![0.0f32; SILENT_PERIOD_FRAMES as usize * usize::from(SILENT_CHANNELS)];
            let step = Duration::from_millis(10);
            while stopped.recv_timeout(step) == Err(mpsc::RecvTimeoutError::Timeout) {
                renderer.render_with_latency(&mut out, step);
            }
        })
        .map_err(EngineError::Thread)?;
    Ok(Opened {
        output: Output {
            stop: Some(stop),
            stopping: Arc::new(AtomicBool::new(false)),
            thread: Some(thread),
            device: Device {
                name: "Silent output".to_owned(),
                sample_rate: SILENT_RATE,
                channels: SILENT_CHANNELS,
                mode: OutputMode::Shared,
                requested_buffer_frames: REQUESTED_BUFFER_FRAMES,
                period_frames: SILENT_PERIOD_FRAMES,
            },
        },
        controls,
        retired,
    })
}

fn start(
    mut renderer: Renderer,
    published: &Arc<Published>,
) -> Result<(cpal::Stream, Device), EngineError> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or(EngineError::NoOutputDevice)?;
    let name = device
        .description()
        .map(|description| description.name().to_owned())
        .unwrap_or_else(|_| "Default output".to_owned());
    let supported = device.default_output_config()?;
    let channels = supported.channels();
    let sample_rate = supported.sample_rate();
    renderer.set_format(sample_rate, usize::from(channels.max(1)));
    let errors = Arc::clone(published);
    let stream = device.build_output_stream::<f32, _, _>(
        StreamConfig {
            channels,
            sample_rate,
            buffer_size: BufferSize::Fixed(REQUESTED_BUFFER_FRAMES),
        },
        move |out: &mut [f32], info: &OutputCallbackInfo| renderer.render(out, info),
        move |_| {
            errors
                .counters
                .stream_errors
                .fetch_add(1, Ordering::Relaxed);
        },
        None,
    )?;
    let period_frames = stream.buffer_size().unwrap_or(0);
    published
        .counters
        .period_frames
        .store(period_frames, Ordering::Relaxed);
    stream.play()?;
    Ok((
        stream,
        Device {
            name,
            sample_rate,
            channels,
            mode: OutputMode::Shared,
            requested_buffer_frames: REQUESTED_BUFFER_FRAMES,
            period_frames,
        },
    ))
}
