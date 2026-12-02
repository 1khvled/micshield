
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

// ---------- apple dark palette ----------
const WINDOW: Color32 = Color32::from_rgb(24, 24, 26);
const SIDEBAR: Color32 = Color32::from_rgb(30, 30, 33);
const CARD: Color32 = Color32::from_rgb(38, 38, 42);
const CARD_EDGE: Color32 = Color32::from_rgb(58, 58, 63);
const SEP: Color32 = Color32::from_rgb(48, 48, 52);
const LABEL: Color32 = Color32::from_rgb(242, 242, 247);
const SECONDARY: Color32 = Color32::from_rgb(152, 152, 159);
const TERTIARY: Color32 = Color32::from_rgb(110, 110, 118);
const BLUE: Color32 = Color32::from_rgb(10, 132, 255);
const GREEN: Color32 = Color32::from_rgb(48, 209, 88);
const ORANGE: Color32 = Color32::from_rgb(255, 159, 10);
const RED: Color32 = Color32::from_rgb(255, 69, 58);
const SEL: Color32 = Color32::from_rgb(58, 58, 62);

fn fam_med() -> FontFamily {
    FontFamily::Name("medium".into())
}
fn fam_semi() -> FontFamily {
    FontFamily::Name("semibold".into())
}
fn fam_disp() -> FontFamily {
    FontFamily::Name("display".into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Protect,
    Check,
    Setup,
    About,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Filter {
    Dfn,
    Rnnoise,
    Bypass,
}

impl Filter {
    fn all() -> [Filter; 3] {
        [Filter::Dfn, Filter::Rnnoise, Filter::Bypass]
    }
    fn name(self) -> &'static str {
        match self {
            Filter::Dfn => "DeepFilterNet3",
            Filter::Rnnoise => "RNNoise",
            Filter::Bypass => "Bypass",
        }
    }
    fn plain(self) -> &'static str {
        match self {
            Filter::Dfn => "Best",
            Filter::Rnnoise => "Light",
            Filter::Bypass => "Off",
        }
    }
    fn detail(self) -> &'static str {
        match self {
            Filter::Dfn => "Removes keyboard clicks, fans and room noise",
            Filter::Rnnoise => "Saves CPU, good on fans and hum",
            Filter::Bypass => "Nothing is filtered",
        }
    }
    fn dll(self) -> Option<&'static str> {
        match self {
            Filter::Dfn => Some("DeepFilterNet.dll"),
            Filter::Rnnoise => Some("rnnoise_mono.dll"),
            Filter::Bypass => None,
        }
    }
}

fn config_path() -> PathBuf {
    PathBuf::from(r"C:\Program Files\EqualizerAPO\config\config.txt")
}
fn vst_dir() -> PathBuf {
    PathBuf::from(r"C:\Program Files\EqualizerAPO\VSTPlugins")
}
fn apo_installed() -> bool {
    PathBuf::from(r"C:\Program Files\EqualizerAPO\EqualizerAPO.dll").exists()
}

fn parse_config(s: &str) -> Filter {
    for line in s.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("VSTPlugin:") {
            let r = rest.trim();
            let p = r.strip_prefix("Library").unwrap_or(r).trim().trim_matches('"');
            let low = p.to_lowercase();
            if low.ends_with("deepfilternet.dll") {
                return Filter::Dfn;
            }
            if low.contains("rnnoise") {
                return Filter::Rnnoise;
            }
        }
    }
    Filter::Bypass
}

fn config_text(f: Filter) -> String {
    match f.dll() {
        Some(d) => format!("VSTPlugin: Library \"{}\"\r\n", vst_dir().join(d).display()),
        None => String::new(),
    }
}

fn write_config(f: Filter) -> Result<(), String> {
    let p = config_path();
    if let Ok(prev) = std::fs::read_to_string(&p) {
        let _ = std::fs::write(p.with_extension("txt.bak"), prev);
    }
    std::fs::write(&p, config_text(f)).map_err(|e| e.to_string())
}

fn vst_file(f: Filter) -> PathBuf {
    match f.dll() {
        Some(d) => vst_dir().join(d),
        None => PathBuf::new(),
    }
}

fn vst_present(f: Filter) -> bool {
    f.dll().map(|_| vst_file(f).exists()).unwrap_or(true)
}

fn open_url(url: &str) {
    let _ = std::process::Command::new("cmd")
        .args(["/c", "start", "", url])
        .spawn();
}

fn autostart_enabled() -> bool {
    std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "MicShield",
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn set_autostart(on: bool) {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if on {
        let _ = std::process::Command::new("reg")
            .args(["add", key, "/v", "MicShield", "/t", "REG_SZ", "/d", &exe, "/f"])
            .output();
    } else {
        let _ = std::process::Command::new("reg")
            .args(["delete", key, "/v", "MicShield", "/f"])
            .output();
    }
}

fn config_writable() -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .open(config_path())
        .is_ok()
}

// ---------- meter ----------
#[derive(Clone, Copy)]
enum Cmd {
    Start,
    Stop,
}

#[derive(Clone)]
struct Meter {
    peak: Arc<AtomicU32>,
    rms: Arc<AtomicU32>,
    device: Arc<Mutex<String>>,
    rate: Arc<AtomicU32>,
    channels: Arc<AtomicU32>,
    online: Arc<AtomicBool>,
    tx: mpsc::Sender<Cmd>,
}

fn push_f32(it: impl Iterator<Item = f32>, peak: &AtomicU32, rms: &AtomicU32) {
    let mut mx = 0.0f32;
    let mut sum = 0.0f64;
    let mut n = 0usize;
    for v in it {
        let a = v.abs();
        if a > mx {
            mx = a;
        }
        sum += (v as f64) * (v as f64);
        n += 1;
    }
    if n == 0 {
        return;
    }
    rms.store(((sum / n as f64).sqrt() as f32).to_bits(), Ordering::Relaxed);
    peak.fetch_max(mx.to_bits(), Ordering::Relaxed);
}

fn open_stream(
    peak: &Arc<AtomicU32>,
    rms: &Arc<AtomicU32>,
    dev: &Arc<Mutex<String>>,
    rate: &Arc<AtomicU32>,
    chans: &Arc<AtomicU32>,
    online: &Arc<AtomicBool>,
) -> Option<cpal::Stream> {
    for attempt in 0..6u32 {
        if let Some(s) = try_open(peak, rms, dev, rate, chans, online) {
            return Some(s);
        }
        std::thread::sleep(Duration::from_millis(250 + attempt as u64 * 100));
    }
    None
}

fn try_open(
    peak: &Arc<AtomicU32>,
    rms: &Arc<AtomicU32>,
    dev: &Arc<Mutex<String>>,
    rate: &Arc<AtomicU32>,
    chans: &Arc<AtomicU32>,
    online: &Arc<AtomicBool>,
) -> Option<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let mut pick: Option<(cpal::Device, String)> = None;
    if let Ok(list) = host.input_devices() {
        for d in list {
            if let Ok(desc) = d.description() {
                let n = desc.name().to_string();
                if n.to_lowercase().contains("usb audio") {
                    pick = Some((d, n));
                    break;
                }
            }
        }
    }
    if pick.is_none() {
        if let Some(d) = host.default_input_device() {
            let n = d
                .description()
                .map(|x| x.name().to_string())
                .unwrap_or_else(|_| "Input".to_string());
            pick = Some((d, n));
        }
    }
    let (device, name) = pick?;
    if let Ok(mut g) = dev.lock() {
        *g = name;
    }
    let cfg = device.default_input_config().ok()?;
    rate.store(cfg.sample_rate(), Ordering::Relaxed);
    chans.store(cfg.channels() as u32, Ordering::Relaxed);
    let sc = cpal::StreamConfig {
        channels: cfg.channels(),
        sample_rate: cfg.sample_rate(),
        buffer_size: cpal::BufferSize::Default,
    };

    let pk = peak.clone();
    let rm = rms.clone();
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            sc.clone(),
            move |d: &[f32], _: &cpal::InputCallbackInfo| push_f32(d.iter().copied(), &pk, &rm),
            |_e| {},
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            sc.clone(),
            move |d: &[i16], _: &cpal::InputCallbackInfo| {
                push_f32(d.iter().map(|&v| v as f32 / 32768.0), &pk, &rm)
            },
            |_e| {},
            None,
        ),
        cpal::SampleFormat::U16 => device.build_input_stream(
            sc.clone(),
            move |d: &[u16], _: &cpal::InputCallbackInfo| {
                push_f32(d.iter().map(|&v| (v as f32 - 32768.0) / 32768.0), &pk, &rm)
            },
            |_e| {},
            None,
        ),
        _ => return None,
    };
    match stream {
        Ok(s) => {
            if s.play().is_ok() {
                online.store(true, Ordering::Relaxed);
                Some(s)
            } else {
                None
            }
        }
        Err(_) => None,
    }
}

fn start_meter() -> Meter {
    let (tx, rx) = mpsc::channel::<Cmd>();
    let m = Meter {
        peak: Arc::new(AtomicU32::new(0)),
        rms: Arc::new(AtomicU32::new(0)),
        device: Arc::new(Mutex::new(String::from("searching..."))),
        rate: Arc::new(AtomicU32::new(0)),
        channels: Arc::new(AtomicU32::new(0)),
        online: Arc::new(AtomicBool::new(false)),
        tx: tx.clone(),
    };
    let peak = m.peak.clone();
    let rms = m.rms.clone();
    let dev = m.device.clone();
    let rate = m.rate.clone();
    let chans = m.channels.clone();
    let online = m.online.clone();

    std::thread::spawn(move || {
        let mut stream: Option<cpal::Stream> = None;
        while let Ok(cmd) = rx.recv() {
            match cmd {
                Cmd::Start => {
                    if stream.is_none() {
                        stream = open_stream(&peak, &rms, &dev, &rate, &chans, &online);
                    }
                }
                Cmd::Stop => {
                    stream = None;
                    online.store(false, Ordering::Relaxed);
                }
            }
        }
    });
    let _ = m.tx.send(Cmd::Start);
    m
}

impl Meter {
    fn start(&self) {
        let _ = self.tx.send(Cmd::Start);
    }
    fn stop(&self) {
        let _ = self.tx.send(Cmd::Stop);
    }
    fn sample_rms(&self, dur: Duration) -> (f32, usize) {
        let mut vals: Vec<f32> = Vec::new();
        let t0 = Instant::now();
        while t0.elapsed() < dur {
            std::thread::sleep(Duration::from_millis(40));
            let v = f32::from_bits(self.rms.load(Ordering::Relaxed));
            if v > 1e-7 {
                vals.push(v);
            }
        }
        if vals.is_empty() {
            return (0.0, 0);
        }
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        (vals[vals.len() / 2], vals.len())
    }
}

// ---------- measurement ----------
#[derive(Clone, Copy)]
struct TestResult {
    percent: f32,
    db: f32,
    at: Instant,
    raw: f32,
    filt: f32,
    raw_n: usize,
    filt_n: usize,
    raw_online: bool,
    filt_online: bool,
}

#[derive(Clone, Default)]
struct MeasureState {
    running: bool,
    progress: f32,
    message: String,
    result: Option<TestResult>,
}

fn spawn_measure(meter: Meter, state: Arc<Mutex<MeasureState>>, filter: Filter) {
    std::thread::spawn(move || {
        let set = |p: f32, msg: &str| {
            if let Ok(mut s) = state.lock() {
                s.running = true;
                s.progress = p;
                s.message = msg.to_string();
            }
        };

        // one continuous stream: Equalizer APO applies config edits live,
        // which is exactly the situation being measured.
        set(0.08, "Listening to your room...");
        let _ = write_config(Filter::Bypass);
        std::thread::sleep(Duration::from_millis(2500));
        let (raw, raw_n) = meter.sample_rms(Duration::from_millis(3500));

        set(0.58, "Turning the cleanup on...");
        let _ = write_config(filter);
        std::thread::sleep(Duration::from_millis(2500));
        let (filt, filt_n) = meter.sample_rms(Duration::from_millis(3500));

        let raw_online = meter.online.load(Ordering::Relaxed);
        let filt_online = raw_online;

        let (percent, db) = if raw > 1e-6 && filt > 1e-6 {
            let db = 20.0 * (raw / filt).log10();
            (((1.0 - filt / raw) * 100.0).clamp(0.0, 99.9), db)
        } else {
            (0.0, 0.0)
        };

        if let Ok(mut s) = state.lock() {
            s.running = false;
            s.progress = 1.0;
            s.message = String::from("Done");
            s.result = Some(TestResult {
                percent,
                db,
                at: Instant::now(),
                raw,
                filt,
                raw_n,
                filt_n,
                raw_online,
                filt_online,
            });
        }
    });
}

// ---------- app ----------
struct App {
    installed: bool,
    writable: bool,
    enabled: bool,
    filter: Filter,
    meter: Meter,
    level: f32,
    hold: f32,
    hold_until: Option<Instant>,
    anim: f32,
    log: Vec<String>,
    last_sync: Instant,
    measure: Arc<Mutex<MeasureState>>,
    page: Page,
    hover_page: Option<Page>,
}

impl App {
    fn new() -> Self {
        let disk = std::fs::read_to_string(config_path()).unwrap_or_default();
        let f = parse_config(&disk);
        Self {
            installed: apo_installed(),
            writable: config_writable(),
            enabled: f != Filter::Bypass,
            filter: if f == Filter::Bypass { Filter::Dfn } else { f },
            meter: start_meter(),
            level: -60.0,
            hold: -60.0,
            hold_until: None,
            anim: if f != Filter::Bypass { 1.0 } else { 0.0 },
            log: vec!["ready".to_string()],
            last_sync: Instant::now(),
            measure: Arc::new(Mutex::new(MeasureState::default())),
            page: PAGE_OVERRIDE.with(|c| c.borrow().unwrap_or(Page::Protect)),
            hover_page: None,
        }
    }

    fn measuring(&self) -> bool {
        self.measure.lock().map(|s| s.running).unwrap_or(false)
    }

    fn note(&mut self, s: impl Into<String>) {
        self.log.push(s.into());
        if self.log.len() > 40 {
            self.log.remove(0);
        }
    }

    fn apply(&mut self, f: Filter) {
        if !self.installed || self.measuring() {
            return;
        }
        match write_config(f) {
            Ok(()) => {
                self.enabled = f != Filter::Bypass;
                if f != Filter::Bypass {
                    self.filter = f;
                }
                self.note(format!("Applied {}", f.name()));
            }
            Err(e) => {
                self.writable = false;
                self.note(format!("Write failed: {e}"));
            }
        }
    }

    fn sync_disk(&mut self) {
        if self.measuring() {
            return;
        }
        if self.last_sync.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_sync = Instant::now();
        self.installed = apo_installed();
        let disk = std::fs::read_to_string(config_path()).unwrap_or_default();
        let f = parse_config(&disk);
        if (f != Filter::Bypass) != self.enabled || (f != Filter::Bypass && f != self.filter) {
            self.enabled = f != Filter::Bypass;
            if f != Filter::Bypass {
                self.filter = f;
            }
            self.note("Synced with config");
        }
        self.writable = config_writable();
    }

    fn start_check(&mut self) {
        if self.measuring() {
            return;
        }
        if let Ok(mut s) = self.measure.lock() {
            s.running = true;
            s.progress = 0.0;
            s.message = String::from("Starting...");
        }
        spawn_measure(self.meter.clone(), self.measure.clone(), self.filter);
        self.enabled = true;
        self.note("Checking how much noise is removed");
    }

    fn grant(&mut self) {
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "Users".into());
        let script = format!(
            "icacls 'C:\\Program Files\\EqualizerAPO\\config' /grant '{user}:(OI)(CI)M' /T /C | Out-Null\r\n"
        );
        let path = std::env::temp_dir().join("eqctl_grant.ps1");
        if std::fs::write(&path, script).is_err() {
            self.note("Could not stage permission script");
            return;
        }
        let arg = format!(
            "Start-Process powershell -Verb RunAs -WindowStyle Hidden -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{}' -Wait",
            path.display()
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &arg])
            .spawn();
        self.note("Accept the Windows prompt to grant write access");
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_disk();

        let pk = f32::from_bits(self.meter.peak.swap(0, Ordering::Relaxed));
        let target = if pk > 1e-6 {
            (20.0 * pk.log10()).clamp(-60.0, 0.0)
        } else {
            -60.0
        };
        if target > self.level {
            self.level = target;
        } else {
            self.level += (target - self.level) * 0.12;
        }
        if self.level >= self.hold {
            self.hold = self.level;
            self.hold_until = Some(Instant::now() + Duration::from_millis(900));
        } else if let Some(t) = self.hold_until {
            if Instant::now() > t {
                self.hold += (self.level - self.hold) * 0.2;
            }
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Space)) && !self.measuring() {
            let f = if self.enabled { Filter::Bypass } else { self.filter };
            self.apply(f);
        }

        let speed = ctx.input(|i| i.stable_dt).min(0.1) * 9.0;
        let want = if self.enabled { 1.0 } else { 0.0 };
        self.anim += (want - self.anim) * speed;

        draw(self, ui, &ctx);
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

// ---------- drawing helpers ----------
fn text(p: &egui::Painter, pos: Pos2, s: &str, size: f32, fam: FontFamily, color: Color32) {
    p.text(pos, Align2::LEFT_CENTER, s, FontId::new(size, fam), color);
}

fn body(p: &egui::Painter, pos: Pos2, s: &str, size: f32, color: Color32) {
    text(p, pos, s, size, FontFamily::Proportional, color);
}

fn semi(p: &egui::Painter, pos: Pos2, s: &str, size: f32, color: Color32) {
    text(p, pos, s, size, fam_semi(), color);
}

fn display(p: &egui::Painter, pos: Pos2, s: &str, size: f32, color: Color32) {
    text(p, pos, s, size, fam_disp(), color);
}

fn card(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, CornerRadius::same(10), CARD);
    p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, CARD_EDGE), StrokeKind::Inside);
}

fn shield(p: &egui::Painter, r: Rect, color: Color32) {
    let top = Rect::from_min_size(r.min, Vec2::new(r.width(), r.height() * 0.58));
    p.rect_filled(top, CornerRadius::same((r.width() * 0.28) as u8), color);
    let pts = vec![
        Pos2::new(r.left() + r.width() * 0.12, r.top() + r.height() * 0.50),
        Pos2::new(r.right() - r.width() * 0.12, r.top() + r.height() * 0.50),
        Pos2::new(r.center().x, r.bottom()),
    ];
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn toggle(p: &egui::Painter, r: Rect, on: f32, enabled: bool) {
    let track = if on > 0.5 { GREEN } else { Color32::from_rgb(72, 72, 78) };
    p.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), track);
    let knob_r = r.height() / 2.0 - 2.0;
    let x = r.left() + knob_r + 2.0 + (r.width() - 2.0 * (knob_r + 2.0)) * on;
    p.circle_filled(Pos2::new(x, r.center().y), knob_r, Color32::from_rgb(250, 250, 252));
}

fn row_hover(ui: &egui::Ui, r: Rect) -> bool {
    ui.rect_contains_pointer(r)
}

fn para(
    p: &egui::Painter,
    pos: Pos2,
    s: &str,
    size: f32,
    fam: FontFamily,
    color: Color32,
    wrap: f32,
) {
    let g = p.layout(s.to_string(), FontId::new(size, fam), color, wrap);
    p.galley(pos, g, color);
}

// ---------- main draw ----------
fn draw(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    let rect = ui.max_rect();
    let p = ui.painter().clone();
    let w = rect.width();
    let h = rect.height();

    // window body
    p.rect_filled(rect, CornerRadius::same(12), WINDOW);
    // sidebar
    let side_w = 236.0;
    p.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(side_w, h)),
        CornerRadius { nw: 12, ne: 0, sw: 12, se: 0 },
        SIDEBAR,
    );
    p.line_segment(
        [Pos2::new(rect.left() + side_w, rect.top()), Pos2::new(rect.left() + side_w, rect.bottom())],
        Stroke::new(1.0, SEP),
    );

    // traffic lights
    let light_colors = [RED, ORANGE, GREEN];
    let mut hover_lights = false;
    for i in 0..3 {
        let c = Pos2::new(rect.left() + 20.0 + i as f32 * 20.0, rect.top() + 20.0);
        let hit = Rect::from_center_size(c, Vec2::splat(16.0));
        if ui.rect_contains_pointer(hit) {
            hover_lights = true;
        }
        p.circle_filled(c, 6.0, light_colors[i]);
        if hover_lights || ui.rect_contains_pointer(hit) {
            let sym = match i {
                0 => Color32::from_rgb(90, 20, 16),
                1 => Color32::from_rgb(90, 60, 8),
                _ => Color32::from_rgb(12, 70, 26),
            };
            match i {
                0 => {
                    p.line_segment([Pos2::new(c.x - 2.5, c.y - 2.5), Pos2::new(c.x + 2.5, c.y + 2.5)], Stroke::new(1.2, sym));
                    p.line_segment([Pos2::new(c.x + 2.5, c.y - 2.5), Pos2::new(c.x - 2.5, c.y + 2.5)], Stroke::new(1.2, sym));
                }
                1 => {
                    p.line_segment([Pos2::new(c.x - 3.0, c.y), Pos2::new(c.x + 3.0, c.y)], Stroke::new(1.2, sym));
                }
                _ => {
                    p.line_segment([Pos2::new(c.x - 2.5, c.y), Pos2::new(c.x + 2.5, c.y)], Stroke::new(1.2, sym));
                    p.line_segment([Pos2::new(c.x, c.y - 2.5), Pos2::new(c.x, c.y + 2.5)], Stroke::new(1.2, sym));
                }
            }
        }
        if ui
            .interact(hit, ui.scope_id().with(("light", i)), Sense::click())
            .clicked()
        {
            match i {
                0 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                1 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                _ => {
                    let max = ctx.input(|x| x.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                }
            }
        }
    }

    // drag anywhere on the top strip
    let strip = Rect::from_min_max(
        Pos2::new(rect.left() + 84.0, rect.top()),
        Pos2::new(rect.right() - 8.0, rect.top() + 36.0),
    );
    if !hover_lights {
        let r = ui.interact(strip, ui.scope_id().with("drag"), Sense::drag());
        if r.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }

    // window title
    p.text(
        Pos2::new(rect.center().x, rect.top() + 20.0),
        Align2::CENTER_CENTER,
        "Mic Shield",
        FontId::new(13.0, fam_semi()),
        Color32::from_rgb(200, 200, 206),
    );

    // ---------- sidebar ----------
    let icon_r = Rect::from_min_size(Pos2::new(rect.left() + 18.0, rect.top() + 48.0), Vec2::splat(38.0));
    p.rect_filled(icon_r, CornerRadius::same(9), Color32::from_rgb(44, 46, 54));
    shield(&p, icon_r.shrink(9.0), BLUE);
    semi(&p, Pos2::new(rect.left() + 66.0, rect.top() + 62.0), "Mic Shield", 13.5, LABEL);
    body(&p, Pos2::new(rect.left() + 66.0, rect.top() + 78.0), "Equalizer APO", 12.0, TERTIARY);

    // nav
    let mut nav_click: Option<Page> = None;
    app.hover_page = None;
    let items = [
        (Page::Protect, "Protection"),
        (Page::Check, "Noise check"),
        (Page::Setup, "Setup"),
        (Page::About, "About"),
    ];
    for (i, (pg, label)) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + 12.0, rect.top() + 116.0 + i as f32 * 34.0),
            Vec2::new(side_w - 24.0, 30.0),
        );
        let selected = app.page == *pg;
        let hovered = row_hover(ui, r);
        if hovered {
            app.hover_page = Some(*pg);
        }
        if selected {
            p.rect_filled(r, CornerRadius::same(7), SEL);
        } else if hovered {
            p.rect_filled(r, CornerRadius::same(7), Color32::from_rgb(44, 44, 48));
        }
        let icol = if selected { LABEL } else { SECONDARY };
        let cx = r.left() + 18.0;
        let cy = r.center().y;
        match pg {
            Page::Protect => shield(&p, Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(13.0)), icol),
            Page::Check => {
                for (k, hh) in [4.0f32, 9.0, 6.0].iter().enumerate() {
                    let x = cx - 5.0 + k as f32 * 5.0;
                    p.line_segment(
                        [Pos2::new(x, cy - hh / 2.0), Pos2::new(x, cy + hh / 2.0)],
                        Stroke::new(2.0, icol),
                    );
                }
            }
            Page::Setup => {
                for k in 0..3 {
                    let yy = cy - 4.0 + k as f32 * 4.0;
                    p.line_segment([Pos2::new(cx - 6.0, yy), Pos2::new(cx + 6.0, yy)], Stroke::new(1.3, icol));
                    let knob = cx - 3.0 + k as f32 * 3.0;
                    p.circle_filled(Pos2::new(knob, yy), 1.6, icol);
                }
            }
            Page::About => {
                p.circle_stroke(Pos2::new(cx, cy), 6.0, Stroke::new(1.3, icol));
                p.circle_filled(Pos2::new(cx, cy - 2.6), 0.9, icol);
                p.line_segment([Pos2::new(cx, cy - 0.2), Pos2::new(cx, cy + 3.0)], Stroke::new(1.3, icol));
            }
        }
        body(&p, Pos2::new(r.left() + 34.0, cy), label, 13.0, icol);
        if ui.interact(r, ui.scope_id().with(("nav", i)), Sense::click()).clicked() {
            nav_click = Some(*pg);
        }
    }
    if let Some(pg) = nav_click {
        app.page = pg;
    }

    // sidebar footer: live status
    let online = app.meter.online.load(Ordering::Relaxed);
    let dot = if !app.installed || !online {
        RED
    } else if app.enabled {
        GREEN
    } else {
        ORANGE
    };
    p.circle_filled(Pos2::new(rect.left() + 22.0, rect.bottom() - 54.0), 4.0, dot);
    semi(
        &p,
        Pos2::new(rect.left() + 34.0, rect.bottom() - 54.0),
        if !app.installed {
            "Filter missing"
        } else if !online {
            "No microphone"
        } else if app.enabled {
            "Protection on"
        } else {
            "Protection off"
        },
        12.0,
        LABEL,
    );
    let dev = app.meter.device.lock().map(|g| g.clone()).unwrap_or_default();
    let short: String = if dev.chars().count() > 26 {
        format!("{}…", dev.chars().take(25).collect::<String>())
    } else {
        dev
    };
    body(&p, Pos2::new(rect.left() + 22.0, rect.bottom() - 34.0), &short, 12.0, TERTIARY);

    // live level bar
    let bar = Rect::from_min_size(
        Pos2::new(rect.left() + 22.0, rect.bottom() - 16.0),
        Vec2::new(side_w - 44.0, 4.0),
    );
    p.rect_filled(bar, CornerRadius::same(2), Color32::from_rgb(44, 44, 48));
    let frac = ((app.level + 60.0) / 60.0).clamp(0.0, 1.0);
    if frac > 0.01 {
        let fr = Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, bar.height()));
        p.rect_filled(fr, CornerRadius::same(2), if app.level > -18.0 { ORANGE } else { GREEN });
    }

    // ---------- content ----------
    let cx0 = rect.left() + side_w + 30.0;
    let cw = w - side_w - 60.0;
    match app.page {
        Page::Protect => page_protect(app, ui, &p, cx0, rect.top() + 54.0, cw),
        Page::Check => page_check(app, ui, &p, cx0, rect.top() + 54.0, cw),
        Page::Setup => page_setup(app, ui, &p, cx0, rect.top() + 54.0, cw),
        Page::About => page_about(app, ui, &p, cx0, rect.top() + 54.0, cw),
    }
}

fn page_protect(app: &mut App, ui: &mut egui::Ui, p: &egui::Painter, x: f32, y: f32, w: f32) {
    display(p, Pos2::new(x, y + 8.0), "Protection", 24.0, LABEL);
    body(
        p,
        Pos2::new(x, y + 34.0),
        "Stop keyboard and room noise from reaching your voice chat.",
        12.5,
        SECONDARY,
    );

    // main card
    let c1 = Rect::from_min_size(Pos2::new(x, y + 62.0), Vec2::new(w, 88.0));
    card(p, c1);
    semi(p, Pos2::new(c1.left() + 18.0, c1.top() + 28.0), "Protect my microphone", 13.5, LABEL);
    let sub = if app.enabled {
        format!("{} is cleaning your voice", app.filter.plain())
    } else {
        "Everything is passed through unfiltered".to_string()
    };
    body(p, Pos2::new(c1.left() + 18.0, c1.top() + 50.0), &sub, 12.0, SECONDARY);

    let sw = Rect::from_min_size(Pos2::new(c1.right() - 18.0 - 52.0, c1.top() + 28.0), Vec2::new(52.0, 30.0));
    let resp = ui.interact(sw, ui.scope_id().with("main_switch"), Sense::click());
    toggle(p, sw, app.anim, app.enabled);
    if resp.hovered() && !app.measuring() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() && !app.measuring() {
        let f = if app.enabled { Filter::Bypass } else { app.filter };
        app.apply(f);
    }

    // strength
    let c2 = Rect::from_min_size(Pos2::new(x, y + 162.0), Vec2::new(w, 172.0));
    card(p, c2);
    body(p, Pos2::new(c2.left() + 18.0, c2.top() + 20.0), "Strength", 11.5, TERTIARY);
    let mut picked = None;
    for (i, f) in Filter::all().iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(c2.left() + 10.0, c2.top() + 36.0 + i as f32 * 42.0),
            Vec2::new(c2.width() - 20.0, 40.0),
        );
        let selected = *f == app.filter && app.enabled;
        let hovered = row_hover(ui, r);
        if selected {
            p.rect_filled(r, CornerRadius::same(7), Color32::from_rgb(52, 52, 58));
        } else if hovered {
            p.rect_filled(r, CornerRadius::same(7), Color32::from_rgb(46, 46, 51));
        }
        semi(p, Pos2::new(r.left() + 12.0, r.center().y - 7.0), f.plain(), 13.0, LABEL);
        body(
            p,
            Pos2::new(r.left() + 12.0, r.center().y + 9.0),
            f.detail(),
            11.5,
            SECONDARY,
        );
        if selected {
            p.text(
                Pos2::new(r.right() - 14.0, r.center().y),
                Align2::RIGHT_CENTER,
                "✓",
                FontId::new(13.0, fam_semi()),
                BLUE,
            );
        }
        let rr = ui.interact(r, ui.scope_id().with(("strength", i)), Sense::click());
        if rr.hovered() && !app.measuring() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if rr.clicked() && !app.measuring() {
            picked = Some(*f);
        }
    }
    if let Some(f) = picked {
        app.apply(f);
    }

    // how it works
    let c3 = Rect::from_min_size(Pos2::new(x, y + 346.0), Vec2::new(w, 118.0));
    card(p, c3);
    body(p, Pos2::new(c3.left() + 18.0, c3.top() + 22.0), "How it works", 11.5, TERTIARY);
    let note = if app.writable {
        "The cleanup runs inside the Windows audio engine, so every app gets the clean mic. No extra app stays open, and nothing is recorded."
    } else {
        "Mic Shield needs permission to change the audio setting. Use Grant access to fix that."
    };
    para(
        p,
        Pos2::new(c3.left() + 18.0, c3.top() + 42.0),
        note,
        12.0,
        FontFamily::Proportional,
        SECONDARY,
        c3.width() - 36.0,
    );
    body(
        p,
        Pos2::new(c3.left() + 18.0, c3.top() + 94.0),
        "Press SPACE to switch protection on or off.",
        12.0,
        TERTIARY,
    );
}

fn page_check(app: &mut App, ui: &mut egui::Ui, p: &egui::Painter, x: f32, y: f32, w: f32) {
    display(p, Pos2::new(x, y + 8.0), "Noise check", 24.0, LABEL);
    body(
        p,
        Pos2::new(x, y + 34.0),
        "Measure how much quieter your microphone gets.",
        12.5,
        SECONDARY,
    );

    let mstate = app.measure.lock().map(|s| s.clone()).unwrap_or_default();
    let busy = mstate.running;

    let c = Rect::from_min_size(Pos2::new(x, y + 62.0), Vec2::new(w, 236.0));
    card(p, c);

    // big number
    if let Some(res) = mstate.result {
        let col = if res.percent > 60.0 {
            GREEN
        } else if res.percent > 20.0 {
            ORANGE
        } else {
            RED
        };
        display(p, Pos2::new(c.left() + 24.0, c.top() + 76.0), &format!("{:.0}%", res.percent), 56.0, col);
        body(
            p,
            Pos2::new(c.left() + 24.0, c.top() + 116.0),
            &format!("quieter, about {:.0} dB less noise", res.db),
            12.5,
            SECONDARY,
        );
    } else if busy {
        display(p, Pos2::new(c.left() + 24.0, c.top() + 76.0), "...", 56.0, SECONDARY);
        body(p, Pos2::new(c.left() + 24.0, c.top() + 116.0), &mstate.message, 12.5, SECONDARY);
    } else {
        semi(p, Pos2::new(c.left() + 24.0, c.top() + 78.0), "Not measured yet", 22.0, LABEL);
        body(
            p,
            Pos2::new(c.left() + 24.0, c.top() + 110.0),
            "Run a check to see how much noise is removed.",
            12.0,
            TERTIARY,
        );
    }

    // bar
    let bar = Rect::from_min_size(Pos2::new(c.left() + 24.0, c.top() + 142.0), Vec2::new(c.width() - 48.0, 10.0));
    p.rect_filled(bar, CornerRadius::same(5), Color32::from_rgb(28, 28, 32));
    let fill = if busy {
        mstate.progress.clamp(0.0, 1.0)
    } else {
        mstate.result.map(|r| (r.percent / 100.0) as f32).unwrap_or(0.0)
    };
    let bar_col = mstate
        .result
        .map(|r| {
            if r.percent > 60.0 {
                GREEN
            } else if r.percent > 20.0 {
                ORANGE
            } else {
                RED
            }
        })
        .unwrap_or(TERTIARY);
    if fill > 0.001 {
        let fr = Rect::from_min_size(bar.min, Vec2::new((bar.width() * fill).max(8.0), bar.height()));
        p.rect_filled(fr, CornerRadius::same(5), if busy { SECONDARY } else { bar_col });
    }

    // button
    let btn = Rect::from_min_size(Pos2::new(c.left() + 24.0, c.top() + 174.0), Vec2::new(168.0, 36.0));
    let bh = ui.rect_contains_pointer(btn) && !busy;
    p.rect_filled(btn, CornerRadius::same(8), if busy { Color32::from_rgb(52, 52, 58) } else if bh { Color32::from_rgb(28, 118, 220) } else { BLUE });
    p.text(
        btn.center(),
        Align2::CENTER_CENTER,
        if busy { "Checking…" } else { "Check my mic" },
        FontId::new(13.0, fam_semi()),
        if busy { SECONDARY } else { Color32::WHITE },
    );
    if ui.interact(btn, ui.scope_id().with("check"), Sense::click()).clicked() && !busy {
        app.start_check();
    }

    body(
        p,
        Pos2::new(c.left() + 204.0, c.top() + 192.0),
        "About 12 seconds · protection pauses for half of it",
        12.0,
        TERTIARY,
    );

    let c2 = Rect::from_min_size(Pos2::new(x, y + 312.0), Vec2::new(w, 110.0));
    card(p, c2);
    body(p, Pos2::new(c2.left() + 18.0, c2.top() + 20.0), "For the best result", 11.5, TERTIARY);
    para(
        p,
        Pos2::new(c2.left() + 18.0, c2.top() + 40.0),
        "Stay quiet during the check and let the room noise be normal - keys, fans, whatever is there.",
        12.0,
        FontFamily::Proportional,
        SECONDARY,
        c2.width() - 36.0,
    );
    body(
        p,
        Pos2::new(c2.left() + 18.0, c2.top() + 84.0),
        "The number is how much quieter the mic gets with protection on.",
        12.0,
        TERTIARY,
    );
}

fn page_setup(app: &mut App, ui: &mut egui::Ui, p: &egui::Painter, x: f32, y: f32, w: f32) {
    display(p, Pos2::new(x, y + 8.0), "Setup", 24.0, LABEL);
    body(
        p,
        Pos2::new(x, y + 34.0),
        "Everything Mic Shield needs, checked live.",
        12.5,
        SECONDARY,
    );

    let apo = app.installed;
    let dfn = vst_present(Filter::Dfn);
    let rnn = vst_present(Filter::Rnnoise);
    let perm = app.writable;

    let rows: [(&str, &str, bool, &str, Option<&str>); 4] = [
        (
            "Equalizer APO",
            if apo { "Installed" } else { "Not installed" },
            apo,
            "get",
            Some("https://sourceforge.net/projects/equalizerapo/"),
        ),
        (
            "DeepFilterNet3 filter",
            if dfn { "Ready" } else { "Missing" },
            dfn,
            "get",
            Some("https://github.com/Rygtx/DeepFilterNet-VST/releases/latest"),
        ),
        (
            "RNNoise filter",
            if rnn { "Ready" } else { "Missing" },
            rnn,
            "get",
            Some("https://github.com/werman/noise-suppression-for-voice/releases/latest"),
        ),
        (
            "Write permission",
            if perm { "Granted" } else { "Needed" },
            perm,
            "grant",
            None,
        ),
    ];

    let c = Rect::from_min_size(Pos2::new(x, y + 62.0), Vec2::new(w, 232.0));
    card(p, c);

    for (i, (label, detail, ok, action, url)) in rows.iter().enumerate() {
        let ry = c.top() + 12.0 + i as f32 * 52.0;
        semi(p, Pos2::new(c.left() + 18.0, ry + 13.0), label, 13.0, LABEL);
        body(
            p,
            Pos2::new(c.left() + 18.0, ry + 31.0),
            detail,
            12.0,
            if *ok { GREEN } else { ORANGE },
        );
        let b = Rect::from_min_size(Pos2::new(c.right() - 18.0 - 74.0, ry + 12.0), Vec2::new(74.0, 27.0));
        let hot = ui.rect_contains_pointer(b);
        p.rect_filled(b, CornerRadius::same(7), if hot { Color32::from_rgb(64, 64, 70) } else { Color32::from_rgb(50, 50, 56) });
        p.text(
            b.center(),
            Align2::CENTER_CENTER,
            if *action == "grant" { "Grant" } else { "Get" },
            FontId::new(12.0, fam_semi()),
            LABEL,
        );
        if ui.interact(b, ui.scope_id().with(("setup", i)), Sense::click()).clicked() {
            match *action {
                "grant" => app.grant(),
                _ => {
                    if let Some(u) = url {
                        open_url(u);
                    }
                }
            }
        }
        if i < 3 {
            p.line_segment(
                [Pos2::new(c.left() + 18.0, ry + 46.0), Pos2::new(c.right() - 18.0, ry + 46.0)],
                Stroke::new(1.0, SEP),
            );
        }
    }

    let c2 = Rect::from_min_size(Pos2::new(x, y + 308.0), Vec2::new(w, 104.0));
    card(p, c2);
    body(p, Pos2::new(c2.left() + 18.0, c2.top() + 22.0), "One more thing", 11.5, TERTIARY);
    para(
        p,
        Pos2::new(c2.left() + 18.0, c2.top() + 42.0),
        "Equalizer APO only loads at boot. After installing it, restart Windows once - Mic Shield will pick everything up on its own.",
        12.0,
        FontFamily::Proportional,
        SECONDARY,
        c2.width() - 36.0,
    );
}

fn page_about(app: &mut App, ui: &mut egui::Ui, p: &egui::Painter, x: f32, y: f32, w: f32) {
    display(p, Pos2::new(x, y + 8.0), "About", 24.0, LABEL);
    body(p, Pos2::new(x, y + 34.0), "Mic Shield 1.0", 12.5, SECONDARY);

    let c = Rect::from_min_size(Pos2::new(x, y + 62.0), Vec2::new(w, 212.0));
    card(p, c);
    let dev = app.meter.device.lock().map(|g| g.clone()).unwrap_or_default();
    let rate = app.meter.rate.load(Ordering::Relaxed);
    let rows = [
        ("Microphone", dev),
        ("Format", format!("{} Hz · mono", rate)),
        ("Engine", app.filter.name().to_string()),
        ("Config", config_path().display().to_string()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let ry = c.top() + 26.0 + i as f32 * 36.0;
        body(p, Pos2::new(c.left() + 18.0, ry), k, 12.5, SECONDARY);
        let short: String = if v.chars().count() > 56 {
            format!("{}…", v.chars().take(55).collect::<String>())
        } else {
            v.clone()
        };
        p.text(
            Pos2::new(c.right() - 18.0, ry),
            Align2::RIGHT_CENTER,
            &short,
            FontId::new(12.0, FontFamily::Proportional),
            LABEL,
        );
    }

    // start with Windows
    let auto_y = c.top() + 26.0 + 4.0 * 36.0 + 6.0;
    p.line_segment(
        [Pos2::new(c.left() + 18.0, auto_y - 16.0), Pos2::new(c.right() - 18.0, auto_y - 16.0)],
        Stroke::new(1.0, SEP),
    );
    body(p, Pos2::new(c.left() + 18.0, auto_y), "Start with Windows", 12.5, SECONDARY);
    let on = autostart_enabled();
    let tsw = Rect::from_min_size(Pos2::new(c.right() - 18.0 - 44.0, auto_y - 13.0), Vec2::new(44.0, 26.0));
    let tresp = ui.interact(tsw, ui.scope_id().with("autostart"), Sense::click());
    toggle(p, tsw, if on { 1.0 } else { 0.0 }, true);
    if tresp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if tresp.clicked() {
        set_autostart(!on);
    }

    let by = c.bottom() + 18.0;
    let buttons = [
        ("Open Equalizer APO", 168.0),
        ("Re-read config", 128.0),
    ];
    let mut bx = x;
    for (i, (label, bw)) in buttons.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(*bw, 34.0));
        p.rect_filled(r, CornerRadius::same(8), if ui.rect_contains_pointer(r) { Color32::from_rgb(58, 58, 64) } else { Color32::from_rgb(48, 48, 52) });
        p.text(r.center(), Align2::CENTER_CENTER, *label, FontId::new(12.5, fam_semi()), LABEL);
        if ui.interact(r, ui.scope_id().with(("about_btn", i)), Sense::click()).clicked() {
            if i == 0 {
                let _ = std::process::Command::new(r"C:\Program Files\EqualizerAPO\Editor.exe").spawn();
                app.note("Opened Equalizer APO editor");
            } else {
                app.last_sync = Instant::now() - Duration::from_secs(5);
                app.note("Config re-read");
            }
        }
        bx += bw + 10.0;
    }

    let foot = Rect::from_min_size(Pos2::new(x, by + 62.0), Vec2::new(w, 90.0));
    card(p, foot);
    body(p, Pos2::new(foot.left() + 18.0, foot.top() + 22.0), "About this build", 11.5, TERTIARY);
    para(
        p,
        Pos2::new(foot.left() + 18.0, foot.top() + 42.0),
        "Native Rust application, no background service. Typeface: Inter. Audio chain via Equalizer APO 1.4.2 and the selected VST filter.",
        12.0,
        FontFamily::Proportional,
        SECONDARY,
        foot.width() - 36.0,
    );

    if !app.writable {
        let r = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(160.0, 34.0));
        p.rect_filled(r, CornerRadius::same(8), ORANGE);
        p.text(r.center(), Align2::CENTER_CENTER, "Grant access", FontId::new(12.5, fam_semi()), Color32::from_rgb(20, 14, 0));
        if ui.interact(r, ui.scope_id().with("grant"), Sense::click()).clicked() {
            app.grant();
        }
    }
}

fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let reg: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
    let med: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
    let sem: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
    let dsp: &[u8] = include_bytes!("../assets/fonts/InterDisplay-Bold.ttf");

    fonts
        .font_data
        .insert("inter".to_owned(), Arc::new(egui::FontData::from_static(reg)));
    fonts
        .font_data
        .insert("inter-med".to_owned(), Arc::new(egui::FontData::from_static(med)));
    fonts
        .font_data
        .insert("inter-sem".to_owned(), Arc::new(egui::FontData::from_static(sem)));
    fonts
        .font_data
        .insert("inter-dsp".to_owned(), Arc::new(egui::FontData::from_static(dsp)));

    let base: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut body_list = vec!["inter".to_owned()];
    body_list.extend(base.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, body_list);

    let mk = |first: &str| {
        let mut v = vec![first.to_owned()];
        v.extend(base.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Name("medium".into()), mk("inter-med"));
    fonts.families.insert(FontFamily::Name("semibold".into()), mk("inter-sem"));
    fonts.families.insert(FontFamily::Name("display".into()), mk("inter-dsp"));

    ctx.set_fonts(fonts);
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = WINDOW;
    v.window_fill = WINDOW;
    ctx.set_visuals(v);
}

const ICON: &[u8] = include_bytes!("../assets/icon-256.rgba");

thread_local! {
    static PAGE_OVERRIDE: std::cell::RefCell<Option<Page>> = const { std::cell::RefCell::new(None) };
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--set" {
        let f = match args[2].to_lowercase().as_str() {
            "dfn" | "deepfilternet" | "deepfilternet3" => Filter::Dfn,
            "rnnoise" => Filter::Rnnoise,
            "bypass" | "off" => Filter::Bypass,
            other => {
                println!("unknown filter: {other}");
                std::process::exit(2);
            }
        };
        match write_config(f) {
            Ok(()) => {
                println!("ok: {}", f.name());
                use std::io::Write;
                let _ = std::io::stdout().flush();
                std::process::exit(0);
            }
            Err(e) => {
                println!("write failed: {e}");
                std::process::exit(1);
            }
        }
    }
    if args.len() >= 3 && args[1] == "--page" {
        let pg = match args[2].to_lowercase().as_str() {
            "check" => Page::Check,
            "setup" => Page::Setup,
            "about" => Page::About,
            _ => Page::Protect,
        };
        PAGE_OVERRIDE.with(|c| *c.borrow_mut() = Some(pg));
    }
    if args.len() >= 3 && args[1] == "--level" {
        let secs: u64 = args[2].parse().unwrap_or(3);
        let meter = start_meter();
        std::thread::sleep(Duration::from_millis(2000));
        let online = meter.online.load(Ordering::Relaxed);
        let (v, n) = meter.sample_rms(Duration::from_secs(secs));
        let line = format!("rms={:.5} samples={} online={}", v, n, online);
        let _ = std::fs::write(std::env::temp_dir().join("micshield-level.txt"), &line);
        println!("{}", line);
        use std::io::Write;
        let _ = std::io::stdout().flush();
        std::process::exit(0);
    }
    if args.len() >= 2 && args[1] == "--check" {
        let meter = start_meter();
        let state = Arc::new(Mutex::new(MeasureState::default()));
        let disk = std::fs::read_to_string(config_path()).unwrap_or_default();
        let f = parse_config(&disk);
        let target = if f == Filter::Bypass { Filter::Dfn } else { f };
        spawn_measure(meter.clone(), state.clone(), target);
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let snapshot = state.lock().map(|s| s.clone()).unwrap_or_default();
            if !snapshot.running {
                if let Some(r) = snapshot.result {
                    let line = format!("{:.0}% quieter ({:.1} dB)", r.percent, r.db);
                    let _ = std::fs::write(
                        std::env::temp_dir().join("micshield-check.txt"),
                        &line,
                    );
                    println!("{}", line);
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                    std::process::exit(0);
                }
            }
        }
    }
    if args.len() >= 2 && args[1] == "--status" {
        let disk = std::fs::read_to_string(config_path()).unwrap_or_default();
        println!(
            "{} installed={} writable={}",
            parse_config(&disk).name(),
            apo_installed(),
            config_writable()
        );
        use std::io::Write;
        let _ = std::io::stdout().flush();
        std::process::exit(0);
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1060.0, 620.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_title("Mic Shield")
            .with_icon(egui::IconData {
                rgba: ICON.to_vec(),
                width: 256,
                height: 256,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "mic-shield",
        options,
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
}
