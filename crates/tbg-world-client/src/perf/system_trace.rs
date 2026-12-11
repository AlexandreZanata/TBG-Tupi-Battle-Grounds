//! Diagnostic per-system wall time from Bevy's trace spans (`--features system-trace`).
//!
//! `TBG_SYSTEM_TRACE=FILE` writes one line per slow frame naming the spans that took longest
//! in it, and `FILE.summary` with every span's cost per frame. The spans exist only when
//! `RUST_LOG` lets `bevy_ecs=info` through; the fluidity lab adds that. Normal builds do not
//! compile this module: the feature turns on the ECS `trace` spans, which cost time on every
//! system. `TBG_SYSTEM_TRACE_STARTUP` also records the first 120 frames before the slow-frame
//! detector has a stable median.

use std::{
    cell::RefCell,
    collections::HashMap,
    fs::File,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use bevy::{
    log::{
        BoxedLayer,
        tracing::{
            Subscriber,
            field::{Field, Visit},
            span::{Attributes, Id},
        },
        tracing_subscriber::{Layer, layer::Context, registry::LookupSpan},
    },
    prelude::*,
};

/// Frames slower than this multiple of the running median are written with their top spans.
const SLOW_FACTOR: f32 = 1.5;
const TOP_SPANS: usize = 14;
const STARTUP_FRAMES: u32 = 120;
/// Frames between rewrites of the summary file.
const SUMMARY_EVERY: u32 = 300;

/// Labels with a timer of their own; spans named later are not timed.
const SLOTS: usize = 4096;

/// Nanoseconds per label in the frame being recorded. Span exits on every thread add here
/// without a lock, so timing a system does not make the threads wait for each other.
static FRAME: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

#[derive(Default)]
struct Totals {
    labels: Vec<String>,
    index: HashMap<String, u32>,
    /// Per label: every finished frame's milliseconds.
    history: Vec<Vec<f32>>,
    frames: u32,
}

static TOTALS: OnceLock<Mutex<Totals>> = OnceLock::new();

fn totals() -> &'static Mutex<Totals> {
    TOTALS.get_or_init(Mutex::default)
}

thread_local! {
    static OPEN: RefCell<Vec<(u32, Instant)>> = const { RefCell::new(Vec::new()) };
}

struct Label(u32);

#[derive(Default)]
struct NameVisitor(Option<String>);

impl Visit for NameVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "name" {
            self.0 = Some(format!("{value:?}").trim_matches('"').to_owned());
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "name" {
            self.0 = Some(value.to_owned());
        }
    }
}

struct SpanTimer;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for SpanTimer {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let mut visitor = NameVisitor::default();
        attrs.record(&mut visitor);
        let kind = attrs.metadata().name();
        let label = match visitor.0 {
            Some(name) => format!("{kind}:{name}"),
            None => kind.to_owned(),
        };
        let Ok(mut totals) = totals().lock() else {
            return;
        };
        let next = totals.labels.len() as u32;
        let slot = match totals.index.get(&label) {
            Some(slot) => *slot,
            None if (next as usize) < SLOTS => {
                totals.index.insert(label.clone(), next);
                totals.labels.push(label);
                totals.history.push(Vec::new());
                next
            }
            None => return,
        };
        if let Some(span) = ctx.span(id) {
            span.extensions_mut().insert(Label(slot));
        }
    }

    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(slot) = ctx
            .span(id)
            .and_then(|span| span.extensions().get::<Label>().map(|label| label.0))
        else {
            return;
        };
        OPEN.with_borrow_mut(|open| open.push((slot, Instant::now())));
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let label = ctx
            .span(id)
            .and_then(|span| span.extensions().get::<Label>().map(|label| label.0));
        let closed = OPEN.with_borrow_mut(|open| {
            (open.last().map(|(slot, _)| *slot) == label)
                .then(|| open.pop())
                .flatten()
        });
        let Some((slot, started)) = closed else {
            return;
        };
        let nanos = started.elapsed().as_nanos() as u64;
        FRAME[slot as usize].fetch_add(nanos, Ordering::Relaxed);
    }
}

/// The extra tracing layer for `LogPlugin::custom_layer`.
pub fn layer(_: &mut App) -> Option<BoxedLayer> {
    std::env::var_os("TBG_SYSTEM_TRACE").map(|_| Box::new(SpanTimer) as BoxedLayer)
}

#[derive(Resource)]
struct TraceOut {
    path: PathBuf,
    slow: BufWriter<File>,
    recent: Vec<f32>,
    trace_startup: bool,
}

/// Close each frame in `Last` and write the summary when the app exits.
pub(super) fn install(app: &mut App) {
    let Some(path) = std::env::var_os("TBG_SYSTEM_TRACE").map(PathBuf::from) else {
        return;
    };
    let Ok(file) = File::create(&path) else {
        warn!("Could not open the system trace");
        return;
    };
    app.insert_resource(TraceOut {
        path,
        slow: BufWriter::new(file),
        recent: Vec::new(),
        trace_startup: std::env::var_os("TBG_SYSTEM_TRACE_STARTUP").is_some(),
    })
    .add_systems(Last, end_frame);
}

fn end_frame(time: Res<Time<Real>>, mut out: ResMut<TraceOut>, exits: MessageReader<AppExit>) {
    let frame_ms = time.delta_secs() * 1000.0;
    let Ok(mut totals) = totals().lock() else {
        return;
    };
    let totals = &mut *totals;
    totals.frames += 1;
    let mut spans: Vec<(f32, u32)> = Vec::new();
    for (slot, history) in totals.history.iter_mut().enumerate() {
        let ms = FRAME[slot].swap(0, Ordering::Relaxed) as f32 / 1_000_000.0;
        history.push(ms);
        if ms > 0.05 {
            spans.push((ms, slot as u32));
        }
    }
    out.recent.push(frame_ms);
    if out.recent.len() > 240 {
        out.recent.remove(0);
    }
    let mut sorted = out.recent.clone();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[sorted.len() / 2];
    let startup = out.trace_startup && totals.frames <= STARTUP_FRAMES;
    if startup || (out.recent.len() >= 60 && frame_ms > median * SLOW_FACTOR) {
        spans.sort_by(|a, b| b.0.total_cmp(&a.0));
        let top = spans
            .iter()
            .filter(|(_, slot)| !totals.labels[*slot as usize].starts_with("schedule"))
            .take(TOP_SPANS)
            .map(|(ms, slot)| format!("{}={ms:.2}", totals.labels[*slot as usize]))
            .collect::<Vec<_>>()
            .join(" | ");
        let _ = writeln!(
            out.slow,
            "t={:.3} frame={frame_ms:.2} median={median:.2} :: {top}",
            time.elapsed_secs()
        );
    }
    // A profile run is stopped from outside, so the summary cannot wait for the exit.
    // Sorting every history takes tens of milliseconds: a copy is summarized off the frame.
    if !exits.is_empty() || totals.frames.is_multiple_of(SUMMARY_EVERY) {
        let _ = out.slow.flush();
        let copy = Totals {
            labels: totals.labels.clone(),
            index: HashMap::new(),
            history: totals.history.clone(),
            frames: totals.frames,
        };
        let path = out.path.clone();
        let writer = std::thread::spawn(move || write_summary(&path, &copy));
        if !exits.is_empty() {
            let _ = writer.join();
        }
    }
}

fn write_summary(path: &std::path::Path, totals: &Totals) {
    let mut name = path.as_os_str().to_owned();
    name.push(".summary");
    let Ok(file) = File::create(name) else {
        return;
    };
    let mut file = BufWriter::new(file);
    // Skip the loading frames: summarize the last two thirds.
    let skip = totals.frames as usize / 3;
    let mut rows: Vec<(f32, f32, f32, f32, &str)> = totals
        .labels
        .iter()
        .zip(&totals.history)
        .filter_map(|(label, history)| {
            // A label first seen mid-run has a shorter history, aligned to the newest frame.
            let from = skip.saturating_sub(totals.frames as usize - history.len());
            let mut tail = history.get(from..)?.to_vec();
            if tail.is_empty() {
                return None;
            }
            let mean = tail.iter().sum::<f32>() / (totals.frames as usize - skip).max(1) as f32;
            tail.sort_by(f32::total_cmp);
            let at = |p: f32| tail[((tail.len() - 1) as f32 * p) as usize];
            Some((
                mean,
                at(0.95),
                at(0.99),
                tail[tail.len() - 1],
                label.as_str(),
            ))
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let _ = writeln!(
        file,
        "frames={} (last {} summarized)\nmean_ms p95_ms p99_ms max_ms span",
        totals.frames,
        totals.frames as usize - skip
    );
    for (mean, p95, p99, max, label) in rows.iter().take(400) {
        let _ = writeln!(file, "{mean:8.4} {p95:8.3} {p99:8.3} {max:8.2} {label}");
    }
}
