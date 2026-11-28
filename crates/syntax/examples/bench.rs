//! Native S1 benchmark: `cargo xtask bench-syntax` (runs this in release mode).
//!
//! For each file: 5 warm-up runs, then 50 timed runs of parse+extract+serialize, reporting
//! p50/p95 in milliseconds.

use std::time::Instant;

use oxidoscope_ir::ViewKind;
use oxidoscope_syntax::analyze_file;

const WARMUP: usize = 5;
const RUNS: usize = 50;

fn main() {
    println!(
        "{:<20} {:>7} {:>9} {:>7} {:>9} {:>9}",
        "file", "lines", "bytes", "nodes", "p50 ms", "p95 ms"
    );
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).expect("read corpus file");
        let mut nodes = 0;
        let mut samples = Vec::with_capacity(RUNS);
        for i in 0..WARMUP + RUNS {
            let start = Instant::now();
            let graph = analyze_file(&text, ViewKind::FileMap);
            let json = serde_json::to_string(&graph).unwrap();
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            std::hint::black_box(json);
            nodes = graph.nodes.len();
            if i >= WARMUP {
                samples.push(elapsed);
            }
        }
        samples.sort_by(f64::total_cmp);
        let name = std::path::Path::new(&path)
            .file_name()
            .unwrap()
            .to_string_lossy();
        println!(
            "{:<20} {:>7} {:>9} {:>7} {:>9.2} {:>9.2}",
            name,
            text.lines().count(),
            text.len(),
            nodes,
            percentile(&samples, 0.50),
            percentile(&samples, 0.95),
        );
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let index = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[index]
}
