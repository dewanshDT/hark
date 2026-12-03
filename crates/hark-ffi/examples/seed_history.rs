//! Fills `<data dir>/history.db` with dictations so the Dart tests have something to page.
//! Usage: `seed_history <data dir> <count>`; entry `i` starts `i` x 100 minutes after 2026-01-01 UTC.

use hark_core::Segment;
use hark_store::{NewDictation, Store};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().ok_or("data dir")?;
    let count: i64 = args.next().ok_or("count")?.parse()?;
    let store = Store::open(std::path::Path::new(&dir).join("history.db"))?;
    for i in 0..count {
        let id = store.begin_dictation(&NewDictation {
            started_at: 1_767_225_600_000 + i * 6_000_000,
            app: Some(if i % 2 == 0 { "Mail" } else { "Notes" }.into()),
            engine: "moonshine-base".into(),
        })?;
        store.add_segment(
            id,
            &Segment::new(0.0, 1.5, format!("hello number {i}"), "moonshine-base"),
        )?;
    }
    Ok(())
}
