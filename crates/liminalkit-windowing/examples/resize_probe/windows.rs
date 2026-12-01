use std::io::{self, Write};
use std::num::NonZeroIsize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use liminalkit_raster::{Painter, Rect, WindowBuffer};
use liminalkit_shell::{PresentError, Presenter, PresenterBackend, Scale};
use liminalkit_text::TextCache;
use liminalkit_windowing::{
    FrameInfo, PixelApp, SoftbufferPresenter, SurfacePresenterFactory, Waker, WindowConfig,
    WindowHandles,
};
use raw_window_handle::RawWindowHandle;
use windows_sys::Win32::Foundation::{FILETIME, HWND, RECT};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, SetWindowPos, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOZORDER,
};

const PERIOD: Duration = Duration::from_nanos(16_666_667);
type Shared = Arc<Mutex<Trace>>;

#[derive(Default)]
struct Trace {
    requests: Vec<Request>,
    frames: Vec<Frame>,
    hwnd: Option<NonZeroIsize>,
    idle: Option<Idle>,
    interval: Option<Duration>,
    error: Option<String>,
    done: bool,
}

struct Request {
    at: Instant,
    size: (i32, i32),
}

struct Frame {
    at: Instant,
    outer: (i32, i32),
    visible: (u32, u32),
    drawn: (u32, u32),
    capacity: usize,
    resize: Duration,
    draw: Duration,
    submit: Duration,
}

impl Frame {
    fn matches(&self, request: &Request) -> bool {
        self.at >= request.at && self.outer == request.size && self.visible == self.drawn
    }
}

struct Idle {
    start: Instant,
    end: Instant,
    cpu: Duration,
}

struct Options {
    host: String,
    sweep: Duration,
    idle: Duration,
    csv: Option<PathBuf>,
    text: bool,
    hz: u32,
}

impl Options {
    fn read() -> Result<Self, Box<dyn std::error::Error>> {
        let mut options = Self {
            host: "win32".into(),
            sweep: Duration::from_secs(10),
            idle: Duration::from_secs(60),
            csv: None,
            text: false,
            hz: 60,
        };
        for arg in std::env::args().skip(1) {
            match arg.as_str() {
                "--win32" => options.host = "win32".into(),
                "--winit" => options.host = "winit".into(),
                "--winit-corners" => options.host = "winit-corners".into(),
                "--text" => options.text = true,
                "--quick" => {
                    options.sweep = Duration::from_secs(2);
                    options.idle = Duration::from_secs(1);
                }
                _ => {
                    if let Some(path) = arg.strip_prefix("--csv=") {
                        options.csv = Some(path.into());
                    } else if let Some(hz) = arg.strip_prefix("--hz=") {
                        options.hz = hz.parse()?;
                        if !(1..=1000).contains(&options.hz) {
                            return Err("--hz must be between 1 and 1000".into());
                        }
                    } else {
                        return Err(format!("unknown option {arg}; use --win32, --winit or --winit-corners, optionally --quick, --text, --hz=RATE and --csv=PATH").into());
                    }
                }
            }
        }
        Ok(options)
    }
}

pub(super) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::read()?;
    let trace = Shared::default();
    let app = Probe {
        sweep: options.sweep,
        idle: options.idle,
        waker: None,
        worker: None,
        trace: trace.clone(),
        draw: Arc::new(Mutex::new(Duration::ZERO)),
        text: options.text.then(TextScene::new),
        period: Duration::from_nanos(1_000_000_000u64.div_ceil(u64::from(options.hz))),
    };
    let observed = trace.clone();
    let draw = app.draw.clone();
    let presenter: SurfacePresenterFactory = Box::new(move |target| {
        Ok(Box::new(TimedPresenter {
            inner: SoftbufferPresenter::new(target)?,
            trace: observed,
            draw,
            resize: Duration::ZERO,
        }))
    });
    let mut config = WindowConfig::new("LiminalKit resize probe", 640.0, 400.0);
    if options.host != "winit" {
        config = config.corner_resize();
    }
    if options.host == "win32" {
        liminalkit_windowing::win32::run_app_with_surface_presenter(app, config, presenter)?;
    } else {
        liminalkit_windowing::run_app_with_surface_presenter(app, config, presenter)?;
    }
    let trace = trace.lock().unwrap();
    report(&options, &trace)
}

struct Probe {
    sweep: Duration,
    idle: Duration,
    waker: Option<Waker>,
    worker: Option<JoinHandle<()>>,
    trace: Shared,
    draw: Arc<Mutex<Duration>>,
    text: Option<TextScene>,
    period: Duration,
}

struct TextScene {
    cache: TextCache,
    rows: Vec<String>,
}

impl TextScene {
    fn new() -> Self {
        Self {
            cache: TextCache::new(liminalkit_test_fonts::set()),
            rows: (1..=40)
                .map(|row| {
                    format!(
                        "Order {row:02} · รายการ · {:>5} units · ready for dispatch",
                        row * 17
                    )
                })
                .collect(),
        }
    }

    fn draw(&mut self, painter: &mut Painter<'_>, scale: Scale) {
        let bounds = painter.bounds();
        let padding = scale.px(16);
        let top = scale.px(64);
        let row_height = scale.px(22).max(1);
        let column_width = (bounds.w - 3 * padding) / 2;
        let rows_per_column = ((bounds.h - top - padding) / row_height).max(1) as usize;
        let style = liminalkit_test_fonts::style(scale.f(13.0));
        painter.clear(0x001a_2430);
        self.cache.draw(
            painter,
            "Order register",
            padding,
            padding,
            liminalkit_test_fonts::style(scale.f(22.0)),
            0x00ff_ffff,
        );
        for column in 0..2 {
            let x = padding + column * (column_width + padding);
            let offset = column as usize * rows_per_column;
            let rows = self.rows.iter().skip(offset).take(rows_per_column);
            let column = Rect::new(x, top, column_width, bounds.h - top - padding);
            painter.push_clip(column);
            for (row, text) in rows.enumerate() {
                let y = top + row as i32 * row_height;
                let row_color = if row % 2 == 0 {
                    0x0027_394a
                } else {
                    0x003e_5c76
                };
                painter.fill_rect(Rect::new(x, y, column_width, row_height), row_color);
                self.cache
                    .draw(painter, text, x + scale.px(4), y, style, 0x00ee_f3fa);
            }
            painter.pop_clip();
        }
    }
}

impl PixelApp for Probe {
    fn attach(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    fn on_window_attached(&mut self, window: &dyn WindowHandles) {
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                self.trace.lock().unwrap().hwnd = Some(handle.hwnd);
            }
        }
    }

    fn on_frame(&mut self, frame: &FrameInfo) {
        self.trace.lock().unwrap().interval = Some(frame.interval);
    }

    fn render(&mut self, buffer: &mut WindowBuffer, scale: Scale) {
        let started = Instant::now();
        let (w, h) = (buffer.width as i32, buffer.height as i32);
        let mut painter = Painter::new(buffer);
        if let Some(scene) = &mut self.text {
            scene.draw(&mut painter, scale);
        } else {
            painter.clear(0x001a_2430);
            painter.fill_rect(Rect::new(16, 16, w - 32, 52), 0x0037_5069);
            painter.fill_rect(Rect::new(16, 84, w / 3, h - 100), 0x0027_394a);
            painter.fill_rect(
                Rect::new(w / 3 + 32, 84, w * 2 / 3 - 48, h - 100),
                0x003e_5c76,
            );
        }
        *self.draw.lock().unwrap() = started.elapsed();
        if let Some(waker) = self.waker.take() {
            let trace = self.trace.clone();
            let (sweep, idle, period) = (self.sweep, self.idle, self.period);
            self.worker = Some(thread::spawn(move || {
                let result = drive(&trace, sweep, idle, period);
                {
                    let mut trace = trace.lock().unwrap();
                    if let Err(error) = result {
                        trace.error.get_or_insert_with(|| error.to_string());
                    }
                    trace.done = true;
                }
                waker.wake();
            }));
        }
    }

    fn should_exit(&self) -> bool {
        self.trace.lock().unwrap().done
    }

    fn on_host_error(&mut self, error: &str) {
        self.trace.lock().unwrap().error = Some(error.to_owned());
    }

    fn on_exit(&mut self) {
        self.trace.lock().unwrap().hwnd = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn drive(trace: &Shared, sweep: Duration, idle: Duration, period: Duration) -> io::Result<()> {
    let initial = {
        let trace = trace.lock().unwrap();
        let hwnd = trace
            .hwnd
            .ok_or_else(|| io::Error::other("Win32 HWND unavailable"))?;
        bounds(hwnd.get() as HWND)?
    };
    let started = Instant::now();
    let steps = (sweep.as_nanos() / period.as_nanos()) as u32;
    for seq in 0..steps {
        thread::sleep((started + period * seq).saturating_duration_since(Instant::now()));
        let phase = (seq % 58) as i32;
        let step = phase.min(58 - phase);
        request(
            trace,
            (initial.0 + 8 * (step + 1), initial.1 + 5 * (step + 1)),
        )?;
    }
    thread::sleep((started + sweep).saturating_duration_since(Instant::now()));
    request(trace, initial)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        {
            let trace = trace.lock().unwrap();
            if trace.hwnd.is_none() {
                return Err(io::Error::other("window closed during the sweep"));
            }
            let requested = &trace.requests[trace.requests.len() - 1];
            if trace
                .frames
                .last()
                .is_some_and(|frame| frame.matches(requested))
            {
                break;
            }
        }
        if Instant::now() >= deadline {
            return Err(io::Error::other("final window size was not presented"));
        }
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(200));
    let cpu = process_cpu()?;
    let start = Instant::now();
    while start.elapsed() < idle {
        if trace.lock().unwrap().hwnd.is_none() {
            return Err(io::Error::other("window closed during idle measurement"));
        }
        thread::sleep(Duration::from_millis(50).min(idle.saturating_sub(start.elapsed())));
    }
    let end = Instant::now();
    trace.lock().unwrap().idle = Some(Idle {
        start,
        end,
        cpu: process_cpu()?.saturating_sub(cpu),
    });
    Ok(())
}

fn request(shared: &Shared, size: (i32, i32)) -> io::Result<()> {
    let mut trace = shared.lock().unwrap();
    let hwnd = trace
        .hwnd
        .ok_or_else(|| io::Error::other("window closed during the sweep"))?;
    trace.requests.push(Request {
        at: Instant::now(),
        size,
    });
    // SAFETY: on_exit clears the HWND while holding the same lock, and the
    // worker's input queue is separate from the window's UI thread.
    let accepted = unsafe {
        SetWindowPos(
            hwnd.get() as HWND,
            std::ptr::null_mut(),
            0,
            0,
            size.0,
            size.1,
            SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
        )
    };
    if accepted == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn bounds(hwnd: HWND) -> io::Result<(i32, i32)> {
    let mut rect = RECT::default();
    // SAFETY: the caller takes the trace lock before reading the live HWND.
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((rect.right - rect.left, rect.bottom - rect.top))
}

fn process_cpu() -> io::Result<Duration> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: outputs are four distinct, initialized FILETIMEs.
    if unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let ticks =
        |time: FILETIME| u64::from(time.dwLowDateTime) | (u64::from(time.dwHighDateTime) << 32);
    Ok(Duration::from_nanos((ticks(kernel) + ticks(user)) * 100))
}

struct TimedPresenter {
    inner: SoftbufferPresenter,
    trace: Shared,
    draw: Arc<Mutex<Duration>>,
    resize: Duration,
}

impl Presenter for TimedPresenter {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), PresentError> {
        let now = Instant::now();
        let result = self.inner.resize(width, height);
        self.resize += now.elapsed();
        result
    }

    fn present(&mut self, buffer: &WindowBuffer) -> Result<(), PresentError> {
        let (outer, visible) = {
            let trace = self.trace.lock().unwrap();
            trace
                .hwnd
                .and_then(|hwnd| {
                    let hwnd = hwnd.get() as HWND;
                    let mut client = RECT::default();
                    // SAFETY: the trace lock holds the HWND live.
                    if unsafe { GetClientRect(hwnd, &mut client) } == 0 {
                        return None;
                    }
                    Some((
                        bounds(hwnd).ok()?,
                        (
                            (client.right - client.left) as u32,
                            (client.bottom - client.top) as u32,
                        ),
                    ))
                })
                .unwrap_or_default()
        };
        let start = Instant::now();
        self.inner.present(buffer)?;
        let at = Instant::now();
        let mut trace = self.trace.lock().unwrap();
        trace.frames.push(Frame {
            at,
            outer,
            visible,
            drawn: (buffer.width, buffer.height),
            capacity: buffer.pixels.capacity(),
            resize: std::mem::take(&mut self.resize),
            draw: *self.draw.lock().unwrap(),
            submit: at - start,
        });
        Ok(())
    }

    fn backend(&self) -> PresenterBackend {
        self.inner.backend()
    }
}

fn report(options: &Options, trace: &Trace) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(error) = &trace.error {
        return Err(error.clone().into());
    }
    let (Some(first), Some(last), Some(idle)) =
        (trace.requests.first(), trace.requests.last(), &trace.idle)
    else {
        return Err("resize probe ended before completing the workload".into());
    };
    let mut delays = Vec::new();
    let mut previous = None;
    let mut seq = 0;
    let mut allocations = 0;
    let mut peak_bytes = 0;
    let budget = trace.interval.unwrap_or(PERIOD);
    let mut long_gaps = 0;
    let mut longest_gap = Duration::ZERO;
    let mut last_frame = None;
    let mut slow_resize = Vec::new();
    let mut draw = Vec::new();
    let mut submit = Vec::new();
    for frame in &trace.frames {
        if previous
            .replace(frame.capacity)
            .is_some_and(|p| p != frame.capacity)
        {
            allocations += 1;
        }
        peak_bytes = peak_bytes.max(frame.capacity * 4);
        if frame.at < first.at || frame.at >= idle.start {
            continue;
        }
        if let Some(before) = last_frame.replace(frame.at) {
            let gap = frame.at - before;
            longest_gap = longest_gap.max(gap);
            if gap > budget.mul_f64(1.5) {
                long_gaps += 1;
            }
        }
        slow_resize.push(frame.resize);
        draw.push(frame.draw);
        submit.push(frame.submit);
        let requests = &trace.requests[seq..];
        let ready = requests.partition_point(|request| request.at <= frame.at);
        if let Some(index) = requests[..ready]
            .iter()
            .rposition(|request| frame.matches(request))
        {
            let request = &requests[index];
            delays.push(frame.at - request.at);
            seq += index + 1;
        }
    }
    let idle_frames = trace
        .frames
        .iter()
        .filter(|frame| (idle.start..idle.end).contains(&frame.at))
        .count();
    let final_delay = trace
        .frames
        .iter()
        .find(|frame| frame.matches(last))
        .map(|frame| ms(frame.at - last.at));
    println!(
        "{} {} | {} Hz requests | refresh budget {:.2} ms | {} of {} requests matched | {} long frame gaps, max {:.1} ms",
        options.host,
        if options.text { "text" } else { "light" },
        options.hz,
        ms(budget),
        delays.len(),
        trace.requests.len(),
        long_gaps,
        ms(longest_gap),
    );
    println!(
        "request-to-submit ms p50/p95: {:.3}/{:.3}; resize/draw/present p95 ms: {:.3}/{:.3}/{:.3}",
        percentile(&mut delays, 50),
        percentile(&mut delays, 95),
        percentile(&mut slow_resize, 95),
        percentile(&mut draw, 95),
        percentile(&mut submit, 95)
    );
    println!("final size submitted in {:.3} ms | {} CPU buffer capacity changes | {} peak CPU buffer bytes",
        final_delay.unwrap_or(f64::NAN), allocations, peak_bytes);
    println!(
        "idle: {} frames, {:.3} ms process CPU over {:.2} s",
        idle_frames,
        ms(idle.cpu),
        (idle.end - idle.start).as_secs_f64()
    );
    if let Some(path) = &options.csv {
        let mut csv = io::BufWriter::new(std::fs::File::create(path)?);
        writeln!(csv, "kind,elapsed_ms,outer_w,outer_h,visible_w,visible_h,drawn_w,drawn_h,capacity_bytes,resize_ms,draw_ms,submit_ms")?;
        for request in &trace.requests {
            writeln!(
                csv,
                "request,{:.3},{},{},,,,,,,,",
                ms(request.at - first.at),
                request.size.0,
                request.size.1
            )?;
        }
        for frame in &trace.frames {
            let relative = if frame.at < first.at {
                -ms(first.at - frame.at)
            } else {
                ms(frame.at - first.at)
            };
            writeln!(
                csv,
                "frame,{relative:.3},{},{},{},{},{},{},{},{:.3},{:.3},{:.3}",
                frame.outer.0,
                frame.outer.1,
                frame.visible.0,
                frame.visible.1,
                frame.drawn.0,
                frame.drawn.1,
                frame.capacity * 4,
                ms(frame.resize),
                ms(frame.draw),
                ms(frame.submit)
            )?;
        }
        csv.flush()?;
    }
    Ok(())
}

fn percentile(values: &mut [Duration], p: usize) -> f64 {
    values.sort_unstable();
    let rank = (values.len() * p).div_ceil(100).saturating_sub(1);
    values.get(rank).copied().map_or(f64::NAN, ms)
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}
