//! `ui-tech-analyze <run dir>...`: prints each run's numbers and verdict against design.md.

use std::path::Path;

use ui_tech_core::analysis::{
    FRAME_LIMIT_MS, KEY_LIMIT_MS, KEY_REQUIRED_PRESSES, Rendered, match_presses, percentile,
};
use ui_tech_core::keyboard::Press;

fn rows(path: &Path) -> Option<Vec<Vec<String>>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(
        text.lines()
            .skip(1)
            .map(|l| l.split(',').map(str::to_string).collect())
            .collect(),
    )
}

fn stat(dir: &Path, key: &str) -> Option<f64> {
    let text = std::fs::read_to_string(dir.join("stats.txt")).ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?
        .parse()
        .ok()
}

fn line(name: &str, values: &[f64]) {
    let p = |q| percentile(values, q).unwrap_or(f64::NAN);
    println!(
        "  {name:<22} p50 {:>6.2}   p95 {:>6.2}   p99 {:>6.2}   max {:>6.2}  ms",
        p(50.0),
        p(95.0),
        p(99.0),
        p(100.0)
    );
}

fn keys(dir: &Path, rate: u32) -> Option<()> {
    let presses: Vec<Press> = rows(&dir.join("presses.csv"))?
        .iter()
        .map(|r| Press { t_ns: r[0].parse().unwrap(), code: r[1].parse().unwrap() })
        .collect();
    let rendered: Vec<Rendered> = rows(&dir.join("rendered.csv"))?
        .iter()
        .map(|r| Rendered {
            midi: r[0].parse().unwrap(),
            t_rust_ns: r[1].parse().unwrap(),
            t_callback_ns: r[2].parse().unwrap(),
            latency_frames: r[3].parse().unwrap(),
            buffer: r[4].parse().unwrap(),
        })
        .collect();
    if rendered.is_empty() {
        return None;
    }
    let m = match_presses(&presses, &rendered, rate);
    println!(
        "  presses {}, notes {}, matched {}, unmatched notes {}, unanswered presses {}",
        presses.len(),
        rendered.len(),
        m.latencies.len(),
        m.unmatched_notes,
        m.unanswered_presses
    );
    let of = |f: fn(&ui_tech_core::analysis::Latency) -> f64| -> Vec<f64> {
        m.latencies.iter().map(f).collect()
    };
    let totals = of(|l| l.total_ms());
    line("press to sound", &totals);
    line("  press to Rust (UI)", &of(|l| l.ui_ms));
    line("  wait for period", &of(|l| l.wait_ms));
    line("  reported output", &of(|l| l.output_ms));
    let p95 = percentile(&totals, 95.0).unwrap_or(f64::INFINITY);
    let enough = totals.len() >= KEY_REQUIRED_PRESSES;
    let verdict = match (enough, p95 <= KEY_LIMIT_MS) {
        (false, _) => format!("INCOMPLETE ({} of {KEY_REQUIRED_PRESSES} presses)", totals.len()),
        (true, true) => "PASS".to_string(),
        (true, false) => "FAIL".to_string(),
    };
    println!("  key press to sound (<= {KEY_LIMIT_MS} ms p95): {p95:.2} ms: {verdict}");
    Some(())
}

fn frames(dir: &Path) -> Option<()> {
    let rows = rows(&dir.join("frames.csv"))?;
    let intervals: Vec<f64> = rows.iter().map(|r| r[0].parse().unwrap()).collect();
    let draws: Vec<f64> = rows.iter().map(|r| r[1].parse().unwrap()).collect();
    println!("  frames {}", intervals.len());
    line("frame interval", &intervals);
    line("draw time in script", &draws);
    let p95 = percentile(&intervals, 95.0)?;
    let xruns = stat(dir, "xruns_measured").unwrap_or(f64::NAN);
    let verdict = if p95 <= FRAME_LIMIT_MS && xruns == 0.0 { "PASS" } else { "FAIL" };
    println!(
        "  timeline (>= 55 fps p95, no dropouts): {:.1} fps, {xruns} dropouts: {verdict}",
        1000.0 / p95
    );
    Some(())
}

fn main() {
    let dirs: Vec<String> = std::env::args().skip(1).collect();
    if dirs.is_empty() {
        eprintln!("usage: ui-tech-analyze <run dir>...");
        std::process::exit(2);
    }
    for dir in &dirs {
        let dir = Path::new(dir);
        println!("{}", dir.display());
        let rate = stat(dir, "rate").unwrap_or(48_000.0) as u32;
        let has_keys = keys(dir, rate).is_some();
        let has_frames = frames(dir).is_some();
        if !has_keys && !has_frames {
            println!("  no measurements in this run");
        }
        for key in ["buffer", "latency_frames", "xruns_total", "callback_mean_us", "callback_max_us", "peak"] {
            if let Some(v) = stat(dir, key) {
                println!("  {key} {v}");
            }
        }
    }
}
