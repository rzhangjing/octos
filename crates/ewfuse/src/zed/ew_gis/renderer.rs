//! The EW GIS render thread: a headless `ew_gis::viewer::Viewer` on a thread of
//! its own, publishing finished frames to the GPUI view.
//!
//! `ew_gis` is a library now (`crates/fundamental/ew_gis`), but its renderer
//! still blocks: an offscreen frame is copied to a readback buffer and mapped
//! with `device.poll`. That may not happen on a GPUI executor thread, so the
//! viewer is built and driven here, on a plain OS thread, and the window only
//! ever sees finished bytes.
//!
//! The channel discipline: a **capacity-1** frame channel with `try_send`,
//! keeping the newest frame and dropping older ones, so a slow window can never
//! apply backpressure to the render thread. A `pending` flag stops the thread
//! from rendering a frame nobody has collected yet (a minimised window must not
//! peg a core); the collector clears it as soon as it takes a frame, which is
//! why the flag travels with the [`FrameFeed`].
//!
//! Frames are published as **BGRA**, the byte order gpui's sprite atlas uploads
//! as-is. The swap happens here, once, on this thread: doing it in the window
//! would put a full-frame pass on the UI thread every frame.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use ew_gis::gpu::shared::{SharedFrame, SharedTarget};
use ew_gis::menu::{CommandId, MenuModifiers, MenuPointer, MenuProvider, MenuTarget, ResolvedMenu};
use ew_gis::scene::SceneMode;
use ew_gis::scene::plot::LayerId;
use ew_gis::scene::plot::element::Element;
use ew_gis::screenshot::FrameRgba;
use ew_gis::viewer::{Viewer, ViewerKey, ViewerOptions};
use futures::StreamExt as _;
use futures::channel::mpsc;

/// How long the thread waits before re-checking a full frame channel.
const IDLE: Duration = Duration::from_millis(4);

/// How many frames one adaptation window covers.
///
/// The window has to be short enough to react to a resize or a heavy scene, and
/// long enough that one slow frame (a tile upload) does not move the scale.
const ADAPT_WINDOW: u32 = 30;

/// The knobs the adaptive controller runs with.
///
/// Tier 1 is the CPU presentation path, so the controller trades resolution for
/// frame rate instead of dropping straight to 30 fps: the frame is read back and
/// uploaded through the CPU either way, and a smaller frame is cheaper on both
/// sides of the channel.
struct Settings {
    /// Frames per second to aim for.
    target_fps: u64,
    /// Largest internal frame, in pixels, whatever the window size.
    max_pixels: f32,
    /// Never shrink below this fraction of the window's device pixels.
    min_scale: f32,
}

impl Settings {
    fn from_env() -> Self {
        let target_fps = std::env::var("ZED_EW_GIS_FPS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(60)
            .clamp(15, 240);
        let max_pixels = std::env::var("ZED_EW_GIS_MAX_PIXELS")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .map(|value| value as f32)
            .filter(|value| *value >= 64_000.0)
            .unwrap_or(2_304_000.0);
        let min_scale = std::env::var("ZED_EW_GIS_MIN_SCALE")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(0.5)
            .clamp(0.1, 1.0);
        Self {
            target_fps,
            max_pixels,
            min_scale,
        }
    }
}

/// Chooses the internal frame size for the window size the host asked for.
///
/// The controller trades resolution for frame rate, but only down to a quality
/// floor: past that it gives up the frame rate instead, because a 4K window
/// showing a 670x380 upscale is worse than a sharp 30 fps map. So it
/// binary-searches the largest scale that holds the target, and if even the
/// floor cannot hold it, drops the target to 30 fps and restores full
/// resolution.
///
/// `cap_scale` is the largest fraction that keeps the frame under
/// [`Settings::max_pixels`], so a 4K window never asks for a 4K readback.
struct Adapter {
    base: (u32, u32),
    scale: f32,
    cap_scale: f32,
    /// The frame rate to aim for; kept at the configured target. The achieved
    /// rate can be lower at the quality floor, which is by design.
    target_fps: f64,
    /// Highest scale known to hold the target.
    lo: f32,
    /// Lowest scale known to miss it.
    hi: f32,
    /// The search has converged; no more resizes until the window changes.
    settled: bool,
}

impl Adapter {
    fn new(width: u32, height: u32, settings: &Settings) -> Self {
        let base = (width.max(1), height.max(1));
        let cap_scale = Self::cap_scale(base, settings);
        Self {
            base,
            scale: cap_scale,
            cap_scale,
            target_fps: settings.target_fps as f64,
            lo: settings.min_scale.min(cap_scale),
            hi: cap_scale,
            settled: false,
        }
    }

    fn cap_scale(base: (u32, u32), settings: &Settings) -> f32 {
        let pixels = (base.0 as f32) * (base.1 as f32);
        let cap = (settings.max_pixels / pixels).sqrt();
        cap.clamp(settings.min_scale, 1.0)
    }

    fn effective(&self) -> (u32, u32) {
        (
            ((self.base.0 as f32 * self.scale).round() as u32).max(1),
            ((self.base.1 as f32 * self.scale).round() as u32).max(1),
        )
    }

    /// A resize restarts the search: the new window is a new cost, and it is
    /// also the moment to try 60 fps again after a 30 fps fallback.
    fn set_base(&mut self, width: u32, height: u32, settings: &Settings) {
        self.base = (width.max(1), height.max(1));
        self.cap_scale = Self::cap_scale(self.base, settings);
        self.target_fps = settings.target_fps as f64;
        self.lo = settings.min_scale.min(self.cap_scale);
        self.hi = self.cap_scale;
        self.scale = self.cap_scale;
        self.settled = false;
    }

    /// One controller step. Returns the new scale when it moved.
    ///
    /// `fps` is the rate the whole pipeline achieved over the last window: a
    /// frame is only rendered after the previous one was collected, so it
    /// already includes the window's upload and paint.
    fn adapt(&mut self, fps: f64, settings: &Settings) -> Option<f32> {
        if self.settled {
            return None;
        }
        let previous = self.scale;

        if fps >= self.target_fps * 0.95 {
            // Holding the target: this scale is good, look higher.
            self.lo = self.lo.max(self.scale);
            if self.hi - self.lo <= 0.05 {
                self.settled = true;
                return None;
            }
            self.scale = ((self.lo + self.hi) / 2.0).clamp(self.lo, self.cap_scale);
        } else if fps < self.target_fps * 0.90 {
            // Missing it: this scale is too expensive, look lower — but never
            // past the quality floor. Shrinking further would turn the map into
            // an upscale, and on a machine that cannot hold 60 fps even there,
            // the achieved rate is simply what the hardware gives.
            self.hi = self.hi.min(self.scale);
            if self.scale <= settings.min_scale + 1e-4 || self.hi - self.lo <= 0.05 {
                if self.scale > settings.min_scale + 1e-4 {
                    self.scale = settings.min_scale;
                    return Some(self.scale);
                }
                self.settled = true;
                return None;
            }
            self.scale = ((self.lo + self.scale) / 2.0).max(settings.min_scale);
        } else {
            // Between 90% and 95% of the target: good enough, leave it alone.
            self.settled = true;
            return None;
        }

        if (self.scale - previous).abs() > 1e-4 {
            Some(self.scale)
        } else {
            self.settled = true;
            None
        }
    }
}

/// A finished frame or the error that stopped the viewer.
pub enum FrameMessage {
    Frame(FrameRgba),
    /// A frame the host composites straight from a shared GPU texture.
    #[cfg(target_os = "windows")]
    Shared(SharedFrame),
    Error(String),
}

/// Renderer-thread response for a right-click probe or command.
#[derive(Debug, Clone)]
pub enum MenuMessage {
    /// 菜单位置解析完成；`menu` 是 owned 的、可直接交给 GPUI 的树。
    Opened { token: u64, menu: ResolvedMenu },
    /// 标绘命令执行完成。
    CommandFinished {
        token: u64,
        result: Result<(), String>,
    },
    /// The document changed while the menu was open; the host must dismiss or
    /// rebuild it.
    Invalidated { token: u64, revision: u64 },
    /// Business-id snapshots for the host control tree.
    ControlElements(Vec<ew_gis_control::GisElementSnapshot>),
}

/// The menu side of [`Renderer`]: what the GPUI window awaits.
pub struct MenuFeed {
    menu: mpsc::UnboundedReceiver<MenuMessage>,
}

impl MenuFeed {
    /// 等待下一条菜单响应。
    pub async fn next(&mut self) -> Option<MenuMessage> {
        self.menu.next().await
    }
}

/// One input event the window forwards to the viewer.
///
/// Positions are in the viewer's own pixel coordinates (physical pixels of the
/// offscreen frame), not the window's logical pixels; the GPUI side maps them.
#[derive(Clone)]
pub enum ViewerInput {
    Cursor {
        x: f32,
        y: f32,
    },
    MouseDown {
        x: f32,
        y: f32,
    },
    MouseUp,
    /// Positive `lines` scrolls up, zooming in.
    Wheel {
        lines: f32,
    },
    Key(ViewerKey),
    /// 右键探针：在查看器物理像素坐标处解析菜单。
    MenuProbe {
        token: u64,
        x: f32,
        y: f32,
        modifiers: MenuModifiers,
    },
    /// 执行菜单里的标绘命令。
    MenuCommand {
        token: u64,
        command: CommandId,
        target: MenuTarget,
        selection: Vec<ew_gis::scene::plot::ElementId>,
        pointer: MenuPointer,
    },
    /// 宿主注册一个菜单 provider。
    RegisterMenuProvider(Arc<dyn MenuProvider>),
    /// 宿主打开/关闭某项菜单能力。
    SetMenuCapability {
        name: String,
        enabled: bool,
    },
    /// Append preview plots built by the element test pages.
    AddTestElements {
        elements: std::sync::Arc<Vec<ew_gis::scene::plot::PlotElement>>,
    },
    /// Remove all preview plots added by the test pages.
    ClearTestElements,
    /// Apply the control tree's business-id visibility overrides.
    SetBusinessVisibilityMask(Arc<ew_gis::scene::plot::BusinessVisibilityMask>),
    Resize {
        width: u32,
        height: u32,
    },
}

impl ViewerInput {
    /// Whether this input can alter the plot document (and therefore needs a
    /// fresh business-id snapshot for the control tree).
    fn changes_document(&self) -> bool {
        !matches!(
            self,
            Self::Cursor { .. }
                | Self::MouseDown { .. }
                | Self::MouseUp
                | Self::Wheel { .. }
                | Self::Resize { .. }
                | Self::SetBusinessVisibilityMask(_)
        )
    }
}

/// Handle to the render thread.
///
/// Dropping this asks the thread to stop and joins it, so closing the window
/// releases the wgpu device, the tile atlas and every texture.
pub struct Renderer {
    input: mpsc::UnboundedSender<ViewerInput>,
    running: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Renderer {
    /// Start the render thread. Returns immediately; the first frame arrives
    /// only after the headless wgpu device, the tile atlas and the globe have
    /// been created, which takes a moment.
    /// `prefer_shared` is false for a dock panel: resizing the shared target
    /// while the host still samples it deadlocks, so panels use readback.
    pub fn start_with(width: u32, height: u32, prefer_shared: bool) -> (Self, FrameFeed, MenuFeed) {
        let (frame_tx, frames) = mpsc::channel(1);
        let (menu_tx, menu_rx) = mpsc::unbounded();
        let (input, input_rx) = mpsc::unbounded();
        let running = Arc::new(AtomicBool::new(true));
        let pending = Arc::new(AtomicBool::new(false));
        let thread_running = running.clone();
        let thread_pending = pending.clone();

        let thread = std::thread::Builder::new()
            .name("ew-gis-renderer".into())
            .spawn(move || {
                // The thread owns the viewer for its whole life. Any panic here
                // is contained to this thread; the window keeps its last frame.
                run(
                    frame_tx,
                    menu_tx,
                    input_rx,
                    thread_running,
                    thread_pending,
                    width,
                    height,
                    prefer_shared,
                );
            })
            .ok();

        (
            Self {
                input,
                running,
                thread,
            },
            FrameFeed { frames, pending },
            MenuFeed { menu: menu_rx },
        )
    }

    /// A sender for input events.
    ///
    /// Cloneable and lock-free: the window's event handlers each keep one, so a
    /// mouse move never touches the renderer itself.
    pub fn input(&self) -> mpsc::UnboundedSender<ViewerInput> {
        self.input.clone()
    }

    /// Ask the thread to stop. Idempotent.
    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.stop();
        if let Some(thread) = self.thread.take() {
            // The thread checks `running` once per tick, so this waits at most
            // about one tick plus the tail of the frame in flight.
            let _ = thread.join();
        }
    }
}

/// The frame side of a [`Renderer`]: what the window awaits.
pub struct FrameFeed {
    frames: mpsc::Receiver<FrameMessage>,
    pending: Arc<AtomicBool>,
}

impl FrameFeed {
    /// The next frame, or `None` once the render thread is gone.
    pub async fn next(&mut self) -> Option<FrameMessage> {
        let message = self.frames.next().await;
        // The window has the newest frame: the thread may render again.
        self.pending.store(false, Ordering::Relaxed);
        message
    }
}

/// Build the viewer, preferring Direct3D 12 on Windows.
///
/// A D3D12 device is what makes the shared-texture path possible; on a machine
/// where it cannot be created (an older driver, a remote session) the default
/// backend set is used instead and presentation falls back to the CPU readback.
fn new_viewer(width: u32, height: u32) -> Result<Viewer, String> {
    let options = |backends| ViewerOptions {
        width,
        height,
        mode: SceneMode::Plane,
        // The integrated panel is a clean operational view. The old demo
        // shapes looked like accumulated test plots and made the map unusable.
        demo: false,
        backends,
        // Local PNG icons use `库号##编号##库名##图标名.png`; the host may
        // point the panel at a deployment folder.
        icon_dir: std::env::var("EW_GIS_ICON_DIR").ok(),
        ..ViewerOptions::default()
    };

    #[cfg(target_os = "windows")]
    {
        match Viewer::new(options(ew_gis::gpu::HOST_SHARED_BACKENDS)) {
            Ok(viewer) => return Ok(viewer),
            Err(error) => {
                log::info!(
                    "[ew-gis] Direct3D 12 context unavailable ({error}); using the default backends"
                );
            }
        }
        Viewer::new(options(None))
    }

    #[cfg(not(target_os = "windows"))]
    {
        Viewer::new(options(None))
    }
}

fn run(
    mut tx: mpsc::Sender<FrameMessage>,
    menu_tx: mpsc::UnboundedSender<MenuMessage>,
    mut input: mpsc::UnboundedReceiver<ViewerInput>,
    running: Arc<AtomicBool>,
    pending: Arc<AtomicBool>,
    width: u32,
    height: u32,
    prefer_shared: bool,
) {
    let settings = Settings::from_env();
    let mut adapter = Adapter::new(width, height, &settings);
    let (mut frame_width, mut frame_height) = adapter.effective();
    if (frame_width, frame_height) != (width, height) {
        log::info!(
            "[ew-gis] presenting {}x{} for a {}x{} window (cap {:.0} px, {} fps target)",
            frame_width,
            frame_height,
            width,
            height,
            settings.max_pixels,
            settings.target_fps
        );
    }

    let mut viewer = match new_viewer(frame_width, frame_height) {
        Ok(viewer) => viewer,
        Err(error) => {
            let _ = tx.try_send(FrameMessage::Error(error));
            return;
        }
    };
    log::info!(
        "[ew-gis] headless viewer started: {}x{} ({}x{} requested)",
        viewer.gpu.width,
        viewer.gpu.height,
        width,
        height
    );

    #[cfg(target_os = "windows")]
    if prefer_shared
        && let Some(shared) = SharedTarget::try_new(&viewer.gpu, frame_width, frame_height)
    {
        log::info!(
            "[ew-gis] presenting through a shared D3D12 texture at {frame_width}x{frame_height}"
        );
        run_shared(&mut viewer, shared, &mut tx, &menu_tx, &mut input, &running);
        return;
    }
    #[cfg(target_os = "windows")]
    log::info!("[ew-gis] shared textures unavailable; presenting through a CPU readback");

    let mut tick = Duration::from_secs_f64(1.0 / adapter.target_fps);
    let mut next = Instant::now();
    let mut window_started = Instant::now();
    let mut window_frames = 0u32;
    let mut menu_open: Option<(u64, u64)> = None;
    let mut test_layer: Option<LayerId> = None;
    let mut control_dirty = true;
    let mut measured_frames = 0u64;
    let mut reported_frames = 0u64;
    let mut report_from = Instant::now();

    while running.load(Ordering::Relaxed) {
        // Drain input without blocking: a mouse move is coalesced by the
        // viewer, and the queue is unbounded so a burst of move events costs
        // nothing here.
        while let Ok(input) = input.try_recv() {
            control_dirty |= input.changes_document();
            if let ViewerInput::Resize { width, height } = input {
                // A resize changes the window's device pixels, not the
                // controller's intent: re-derive the cap and keep the scale.
                adapter.set_base(width, height, &settings);
                let wanted = adapter.effective();
                if wanted != (frame_width, frame_height) {
                    frame_width = wanted.0;
                    frame_height = wanted.1;
                    viewer.resize(frame_width, frame_height);
                    log::info!("[ew-gis] frame target resized to {frame_width}x{frame_height}");
                }
            } else if matches!(
                &input,
                ViewerInput::MenuProbe { .. } | ViewerInput::MenuCommand { .. }
            ) {
                // The embedded dock uses the CPU readback loop; menu probes
                // must be handled here too, not only in `run_shared`.
                let probe_token = match &input {
                    ViewerInput::MenuProbe { token, .. } => Some(*token),
                    _ => None,
                };
                let revision = viewer.menu_revision();
                handle_menu_input(&mut viewer, &menu_tx, input);
                menu_open = probe_token.map(|token| (token, revision));
            } else {
                apply(&mut viewer, input, &mut test_layer);
            }
        }

        if control_dirty {
            let snapshots = control_elements(viewer.document());
            if !snapshots.is_empty() || viewer.document().elements().is_empty() {
                let _ = menu_tx.unbounded_send(MenuMessage::ControlElements(snapshots));
            }
            control_dirty = false;
        }

        if let Some((token, revision)) = menu_open {
            if viewer.menu_revision() != revision {
                let _ = menu_tx.unbounded_send(MenuMessage::Invalidated {
                    token,
                    revision: viewer.menu_revision(),
                });
                menu_open = None;
            }
        }

        // Do not render ahead of the window: a frame that has not been
        // collected yet is the freshest state the user can see.
        if pending.load(Ordering::Relaxed) {
            std::thread::sleep(IDLE);
            continue;
        }

        let render_started = Instant::now();
        match viewer.render_rgba() {
            Ok(mut frame) => {
                let render_and_readback_ms = render_started.elapsed().as_secs_f64() * 1000.0;
                // gpui's atlas stores BGRA; swizzle here, on this thread, so
                // the UI thread only wraps the buffer in a `RenderImage`.
                for pixel in frame.bytes.chunks_exact_mut(4) {
                    pixel.swap(0, 2);
                }

                measured_frames += 1;
                window_frames += 1;
                if measured_frames == 300 || measured_frames == 600 || measured_frames == 900 {
                    let elapsed = report_from.elapsed().as_secs_f64();
                    let frames = measured_frames - reported_frames;
                    log::info!(
                        "[ew-gis] {}x{} (scale {:.2}): frames {}-{} in {:.2} s ({:.1} fps presented, last render+readback {:.2} ms)",
                        frame.width,
                        frame.height,
                        adapter.scale,
                        reported_frames + 1,
                        measured_frames,
                        elapsed,
                        if elapsed > 0.0 {
                            frames as f64 / elapsed
                        } else {
                            0.0
                        },
                        render_and_readback_ms
                    );
                    reported_frames = measured_frames;
                    report_from = Instant::now();
                }

                // One controller step per window. The achieved rate already
                // includes the window's upload and paint: a frame is only
                // rendered after the previous one was collected, so this is the
                // sustainable rate of the whole pipeline.
                if window_frames >= ADAPT_WINDOW {
                    let elapsed = window_started.elapsed().as_secs_f64();
                    let fps = if elapsed > 0.0 {
                        window_frames as f64 / elapsed
                    } else {
                        settings.target_fps as f64
                    };
                    if let Some(scale) = adapter.adapt(fps, &settings) {
                        tick = Duration::from_secs_f64(1.0 / adapter.target_fps);
                        let wanted = adapter.effective();
                        if wanted != (frame_width, frame_height) {
                            frame_width = wanted.0;
                            frame_height = wanted.1;
                            viewer.resize(frame_width, frame_height);
                            log::info!(
                                "[ew-gis] {:.1} fps: internal scale {:.2} -> {frame_width}x{frame_height} ({:.0} fps target)",
                                fps,
                                scale,
                                adapter.target_fps
                            );
                        }
                    }
                    window_started = Instant::now();
                    window_frames = 0;
                }

                pending.store(true, Ordering::Relaxed);
                match tx.try_send(FrameMessage::Frame(frame)) {
                    Ok(()) => {}
                    // A full channel means the window still shows the previous
                    // frame; the one just rendered is dropped, not queued.
                    Err(error) if !error.is_disconnected() => {}
                    // The window is gone; nothing left to publish to.
                    Err(_) => return,
                }
            }
            Err(error) => {
                log::error!("[ew-gis] offscreen frame failed: {error}");
                let _ = tx.try_send(FrameMessage::Error(error));
                return;
            }
        }

        next += tick;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
}

/// Present every frame through the host's shared texture.
///
/// `SharedTarget::begin` waits for the host to release the previous frame, so
/// the loop is paced by the host's own draw rate — 60 Hz on a 60 Hz display —
/// instead of a timer that could run ahead of it.
#[cfg(target_os = "windows")]
fn run_shared(
    viewer: &mut Viewer,
    mut shared: SharedTarget,
    tx: &mut mpsc::Sender<FrameMessage>,
    menu_tx: &mpsc::UnboundedSender<MenuMessage>,
    input: &mut mpsc::UnboundedReceiver<ViewerInput>,
    running: &Arc<AtomicBool>,
) {
    let started = Instant::now();
    let mut sent = 0u64;
    let mut measured_from = Instant::now();
    let mut pending_resize: Option<(u32, u32)> = None;
    let mut menu_open: Option<(u64, u64)> = None;
    let mut test_layer: Option<LayerId> = None;
    let mut control_dirty = true;
    while running.load(Ordering::Relaxed) {
        while let Ok(event) = input.try_recv() {
            control_dirty |= event.changes_document();
            match event {
                // Never swap the shared target while the host still samples an
                // older frame: dropping those textures wedges the window. Keep
                // rendering the old size until the host has acknowledged the
                // last frame, then resize once.
                ViewerInput::Resize { width, height } => {
                    pending_resize = Some((width, height));
                }
                other => {
                    let is_menu = matches!(
                        &other,
                        ViewerInput::MenuProbe { .. } | ViewerInput::MenuCommand { .. }
                    );
                    if is_menu {
                        let probe_token = match &other {
                            ViewerInput::MenuProbe { token, .. } => Some(*token),
                            _ => None,
                        };
                        let revision = viewer.menu_revision();
                        handle_menu_input(viewer, &menu_tx, other);
                        menu_open = probe_token.map(|token| (token, revision));
                    } else {
                        apply(viewer, other, &mut test_layer);
                    }
                }
            }
        }

        if control_dirty {
            let snapshots = control_elements(viewer.document());
            if !snapshots.is_empty() || viewer.document().elements().is_empty() {
                let _ = menu_tx.unbounded_send(MenuMessage::ControlElements(snapshots));
            }
            control_dirty = false;
        }

        if let Some((token, revision)) = menu_open {
            if viewer.menu_revision() != revision {
                let _ = menu_tx.unbounded_send(MenuMessage::Invalidated {
                    token,
                    revision: viewer.menu_revision(),
                });
                menu_open = None;
            }
        }

        if let Some((width, height)) = pending_resize {
            if shared.is_idle() {
                viewer.resize(width, height);
                match SharedTarget::try_new(&viewer.gpu, width, height) {
                    Some(next) => {
                        shared = next;
                        pending_resize = None;
                    }
                    None => {
                        log::warn!(
                            "[ew-gis] could not recreate the shared texture at {width}x{height}; \
                             keeping the previous one"
                        );
                        pending_resize = None;
                    }
                }
            }
        }

        //
        // `render_to_view` uses the viewer's own depth buffer; only the colour
        // attachment is the shared texture.
        let color = match shared.begin() {
            Some((color, _depth)) => color.clone(),
            // The host still holds the texture (minimised, or its paint has not
            // caught up). Skip this frame instead of overwriting what it reads.
            None => {
                std::thread::sleep(std::time::Duration::from_millis(1));
                continue;
            }
        };
        // Advance the scene before drawing: tile streaming, camera lerps and
        // the clocked layer effects all happen in `update`, and the readback
        // path calls it inside `render_rgba`.
        viewer.update(started.elapsed().as_secs_f32());
        viewer.render_to_view(&color);
        shared.signal(&viewer.gpu);
        let frame = shared.publish();

        sent += 1;
        if sent % 300 == 0 {
            let elapsed = measured_from.elapsed().as_secs_f64();
            if elapsed > 0.0 {
                log::info!(
                    "[ew-gis] shared presentation: {:.1} fps over {sent} frames ({}x{}), {} skipped for the host",
                    sent as f64 / elapsed,
                    frame.width,
                    frame.height,
                    shared.skipped()
                );
            }
            measured_from = Instant::now();
            sent = 0;
        }
        match tx.try_send(FrameMessage::Shared(frame)) {
            Ok(()) => {}
            Err(error) if !error.is_disconnected() => {}
            Err(_) => return,
        }

        // No extra sleep: `begin` blocks until the host acknowledged the
        // previous frame, which already paces this loop to the window's
        // presentation rate. Adding a timer on top would halve it.
    }
}

fn handle_menu_input(
    viewer: &mut Viewer,
    menu_tx: &mpsc::UnboundedSender<MenuMessage>,
    input: ViewerInput,
) -> bool {
    match input {
        ViewerInput::MenuProbe {
            token,
            x,
            y,
            modifiers,
        } => {
            let menu = viewer.context_menu(x, y, modifiers);
            let _ = menu_tx.unbounded_send(MenuMessage::Opened { token, menu });
            true
        }
        ViewerInput::MenuCommand {
            token,
            command,
            target,
            selection,
            pointer,
        } => {
            let result = viewer.execute_menu_command(&command, &target, &selection, pointer);
            let _ = menu_tx.unbounded_send(MenuMessage::CommandFinished { token, result });
            true
        }
        _ => false,
    }
}

fn control_elements(
    document: &ew_gis::scene::plot::PlotDocument,
) -> Vec<ew_gis_control::GisElementSnapshot> {
    let mut snapshots = Vec::new();
    for element in document.elements() {
        let Some(business) = element.common().business.as_ref() else {
            continue;
        };
        let layer_name = document
            .layers()
            .layer(element.layer())
            .map(|layer| layer.name.clone())
            .unwrap_or_else(|| "未命名图层".to_string());
        let group_name = element
            .groups()
            .first()
            .and_then(|group| document.layers().group(*group))
            .map(|group| group.name.clone())
            .unwrap_or_else(|| "未分组".to_string());
        let label = element
            .common()
            .label
            .as_ref()
            .map(|label| label.text.clone())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| business.to_string());
        snapshots.push(ew_gis_control::GisElementSnapshot::builtin(
            business.clone(),
            element.kind(),
            label,
            layer_name,
            group_name,
        ));
    }
    snapshots
}

fn apply(viewer: &mut Viewer, input: ViewerInput, test_layer: &mut Option<LayerId>) {
    match input {
        ViewerInput::Cursor { x, y } => viewer.mouse_move(x, y),
        ViewerInput::MouseDown { x, y } => viewer.mouse_down(x, y),
        ViewerInput::MouseUp => viewer.mouse_up(),
        ViewerInput::Wheel { lines } => viewer.wheel(lines),
        ViewerInput::Key(key) => {
            viewer.key_down(key);
        }
        ViewerInput::Resize { width, height } => {
            viewer.resize(width, height);
            log::info!("[ew-gis] frame target resized to {width}x{height}");
        }
        // MenuProbe / MenuCommand 在循环入口已由 handle_menu_input 消费。
        ViewerInput::MenuProbe { .. } | ViewerInput::MenuCommand { .. } => {}
        ViewerInput::RegisterMenuProvider(provider) => {
            viewer.register_menu_provider(provider);
        }
        ViewerInput::SetMenuCapability { name, enabled } => {
            viewer.set_menu_capability(name, enabled);
        }
        ViewerInput::AddTestElements { elements } => {
            let layer = match *test_layer {
                Some(layer) => layer,
                None => {
                    let layer = viewer
                        .document_mut()
                        .layers_mut()
                        .add_layer("EW GIS Tests", 1_000);
                    *test_layer = Some(layer);
                    layer
                }
            };
            let mut elements =
                std::sync::Arc::try_unwrap(elements).unwrap_or_else(|elements| (*elements).clone());
            for element in &mut elements {
                element.set_layer(layer);
                if element.common().business.is_none() {
                    element.common_mut().business = Some(ew_gis::scene::plot::BusinessId::from(
                        format!("test-{}", element.id().0),
                    ));
                }
            }
            let icon_count = elements
                .iter()
                .filter(|element| matches!(element, ew_gis::scene::plot::PlotElement::Icon(_)))
                .count();
            let count = viewer.document_mut().add_elements(elements).len();
            log::info!("[ew-gis] added {count} test preview element(s), {icon_count} icon(s)");
        }
        ViewerInput::ClearTestElements => {
            if let Some(layer) = *test_layer {
                viewer.document_mut().clear_layer(layer);
            }
            log::info!("[ew-gis] cleared test preview elements");
        }
        ViewerInput::SetBusinessVisibilityMask(mask) => {
            viewer
                .document_mut()
                .set_business_visibility((*mask).clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Adapter, Settings};

    fn settings() -> Settings {
        Settings {
            target_fps: 60,
            max_pixels: 2_304_000.0,
            min_scale: 0.5,
        }
    }

    /// A window that already fits the cap is rendered at its own size.
    #[test]
    fn a_small_window_renders_at_native_resolution() {
        let adapter = Adapter::new(1280, 720, &settings());
        assert_eq!(adapter.effective(), (1280, 720));
    }

    /// A 4K window is presented below the pixel cap, which is what makes Tier 1
    /// viable at 4K: the readback and the atlas upload both scale with it.
    #[test]
    fn a_4k_window_is_presented_below_the_cap() {
        let adapter = Adapter::new(3840, 2160, &settings());
        let (width, height) = adapter.effective();
        assert!((width as f32 * height as f32) <= settings().max_pixels);
        assert!(width < 3840, "4K is downscaled before the readback");
        assert!((width as f32 / height as f32 - 16.0 / 9.0).abs() < 0.01);
    }

    /// Slow frames shrink the frame; once the search converges it stops moving
    /// instead of oscillating every window.
    #[test]
    fn the_controller_converges_instead_of_oscillating() {
        let mut adapter = Adapter::new(1920, 1080, &settings());
        let mut resizes = 0;
        for _ in 0..12 {
            if adapter.adapt(40.0, &settings()).is_some() {
                resizes += 1;
            }
        }
        assert!(resizes >= 1, "a slow pipeline shrinks the frame");
        assert!(adapter.settled, "the search stops once the band is small");
        assert!(adapter.effective().0 < 1920);
    }

    /// The floor is a quality floor: the search never goes below it, even when
    /// the target is never reached.
    #[test]
    fn the_floor_stops_the_search() {
        let mut adapter = Adapter::new(1920, 1080, &settings());
        for _ in 0..20 {
            adapter.adapt(20.0, &settings());
        }
        assert!(adapter.settled, "the search ends");
        assert!(
            (adapter.scale - settings().min_scale).abs() < 1e-4,
            "it stops at the quality floor, not below it"
        );
        assert!(adapter.effective().0 >= 1);
    }

    /// A resize restarts the search from the new window's cap.
    #[test]
    fn a_resize_restarts_the_search() {
        let mut adapter = Adapter::new(1920, 1080, &settings());
        for _ in 0..20 {
            adapter.adapt(20.0, &settings());
        }
        assert!(adapter.settled);
        adapter.set_base(960, 540, &settings());
        assert!(!adapter.settled);
        assert_eq!(adapter.effective(), (960, 540), "540p fits the cap at 1.0");
    }
}

#[cfg(test)]
mod control_snapshot_tests {
    use super::control_elements;
    use ew_gis::scene::plot::{BusinessId, PlotDocument};

    #[test]
    fn should_snapshot_elements_by_business_id() {
        let mut document = PlotDocument::new(ew_gis::scene::plot::DemoShapes::empty());
        let layer = document.layers().default_layer();
        document.upsert_point(BusinessId::from("TGT-SNAPSHOT-1"), layer, 116.0, 39.0, 6.0);
        let snapshots = control_elements(&document);
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].business_id.as_str(), "TGT-SNAPSHOT-1");
    }
}
