//! `hark-agent --report`: summarises the budget lines in the agent log.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Values collected per metric.
#[derive(Debug, Default, PartialEq)]
pub struct Samples {
    ms: BTreeMap<String, Vec<f64>>,
    rss_mb: Vec<f64>,
    lines: usize,
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace()
        .find_map(|t| t.strip_prefix(key)?.strip_prefix('='))
        .map(|v| v.trim_matches('"'))
}

/// Reads the budget lines out of log text.
pub fn parse(text: &str) -> Samples {
    let mut out = Samples::default();
    for line in text.lines() {
        let Some((_, rest)) = line.split_once("budget: ") else {
            continue;
        };
        let Some(metric) = field(rest, "metric") else {
            continue;
        };
        out.lines += 1;
        if metric == "idle_rss" {
            if let Some(v) = field(rest, "mb").and_then(|v| v.parse().ok()) {
                out.rss_mb.push(v);
            }
            continue;
        }
        let Some(ms) = field(rest, "ms").and_then(|v| v.parse::<f64>().ok()) else {
            continue;
        };
        let name = match (metric, field(rest, "warm")) {
            ("first_partial", Some("true")) => "first_partial_warm".to_owned(),
            ("first_partial", Some("false")) => "first_partial_cold".to_owned(),
            _ => metric.to_owned(),
        };
        out.ms.entry(name).or_default().push(ms);
    }
    out
}

/// Nearest-rank percentile of `sorted` (ascending).
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

const ROWS: [(&str, &str, &str); 6] = [
    (
        "overlay_first_frame",
        "fn down -> first caption frame",
        "100 ms",
    ),
    (
        "first_partial_warm",
        "fn down -> first words (warm)",
        "400 ms",
    ),
    (
        "first_partial_cold",
        "fn down -> first words (cold)",
        "1500 ms",
    ),
    ("insert", "fn up -> text inserted", ""),
    ("worker_spawn", "worker start and connect", ""),
    ("worker_load", "worker model load", ""),
];

/// Renders the summary.
pub fn render(samples: &Samples, source: &str) -> String {
    let mut out = format!(
        "Hark budgets from {source} ({} measurements)\n\n",
        samples.lines
    );
    let _ = writeln!(
        out,
        "{:<34} {:>4} {:>8} {:>8} {:>8}  target",
        "", "n", "p50", "p95", "max"
    );
    for (key, label, target) in ROWS.iter() {
        match samples.ms.get(*key) {
            Some(v) => {
                let mut v = v.clone();
                v.sort_by(f64::total_cmp);
                let _ = writeln!(
                    out,
                    "{label:<34} {:>4} {:>6.0}ms {:>6.0}ms {:>6.0}ms  {}",
                    v.len(),
                    percentile(&v, 50.0),
                    percentile(&v, 95.0),
                    v[v.len() - 1],
                    if target.is_empty() { "-" } else { target }
                );
            }
            None => {
                let _ = writeln!(out, "{label:<34} {:>4} no data", 0);
            }
        }
    }
    if samples.rss_mb.is_empty() {
        let _ = writeln!(out, "{:<34} {:>4} no data", "agent memory at rest", 0);
    } else {
        let min = samples.rss_mb.iter().copied().fold(f64::MAX, f64::min);
        let max = samples.rss_mb.iter().copied().fold(f64::MIN, f64::max);
        let _ = writeln!(
            out,
            "{:<34} {:>4} min {min:.0} MB, max {max:.0} MB  (target 30 MB)",
            "agent memory at rest",
            samples.rss_mb.len()
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
2026-12-04T10:00:00Z  INFO hark_agent: started
2026-12-04T10:00:01Z  INFO budget: metric=overlay_first_frame ms=12
2026-12-04T10:00:02Z  INFO budget: metric=overlay_first_frame ms=40
2026-12-04T10:00:02Z  INFO budget: metric=first_partial ms=300 warm=true
2026-12-04T10:00:03Z  INFO budget: metric=first_partial ms=1200 warm=false
2026-12-04T10:00:04Z  INFO budget: metric=idle_rss mb=14
2026-12-04T10:01:04Z  INFO budget: metric=idle_rss mb=16
2026-12-04T10:01:05Z  INFO budget: metric=insert ms=oops
";

    #[test]
    fn parses_metrics_and_skips_noise() {
        let s = parse(LOG);
        assert_eq!(s.ms["overlay_first_frame"], vec![12.0, 40.0]);
        assert_eq!(s.ms["first_partial_warm"], vec![300.0]);
        assert_eq!(s.ms["first_partial_cold"], vec![1200.0]);
        assert_eq!(s.rss_mb, vec![14.0, 16.0]);
        assert!(!s.ms.contains_key("insert"));
    }

    #[test]
    fn nearest_rank_percentiles() {
        let v: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&v, 50.0), 50.0);
        assert_eq!(percentile(&v, 95.0), 95.0);
        assert_eq!(percentile(&[7.0], 95.0), 7.0);
        assert_eq!(percentile(&[], 50.0), 0.0);
    }

    #[test]
    fn report_text() {
        let out = render(&parse(LOG), "agent.log");
        assert!(out.contains("fn down -> first caption frame"));
        assert!(out.contains("min 14 MB, max 16 MB"));
        assert!(out.contains("worker model load"));
        assert!(out.contains("no data"));
    }
}
