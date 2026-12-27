//! Headless local replay for development. Prints one independent session per line.
use dnf_runtime::{Media, Scenario, Session};
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let media = Arc::new(Media::embedded()?);
    let keys: Vec<_> = std::env::args().skip(1).collect();
    for row in Scenario::all() {
        let scene = row?;
        if !keys.is_empty() && !keys.iter().any(|k| scene.key.to_string() == *k) {
            continue;
        }
        let mut session = Session::new(media.clone(), scene)?;
        session.replay();
        println!("{}", serde_json::to_string(&session.report())?);
    }
    Ok(())
}
