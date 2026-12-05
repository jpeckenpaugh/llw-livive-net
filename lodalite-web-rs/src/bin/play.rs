//! std host harness for the no_std LodaLiteWeb state machine.
//!
//! This binary only handles filesystem output. All state transitions and text
//! rendering come from the no_std library.

use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use lodalite_web::{render_view, Machine, TextSink, SCENARIO};

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("lodalite-web-out"));
    let text_dir = out_dir.join("text");
    let state_dir = out_dir.join("state");
    fs::create_dir_all(&text_dir)?;
    fs::create_dir_all(&state_dir)?;

    for view in SCENARIO.views {
        let mut sink = TextSink::<16_384>::new();
        render_view(&SCENARIO, view, &mut sink)?;

        let text_path = text_dir.join(format!("{}.txt", view.name));
        fs::write(&text_path, sink.as_str())?;

        let mut machine = Machine::new(&SCENARIO);
        for event in view.events {
            machine.step(*event);
        }
        let state_path = state_dir.join(format!("{}.txt", view.name));
        fs::write(&state_path, format!("{:#?}\n", machine.state()))?;

        println!("wrote {}", text_path.display());
        println!("wrote {}", state_path.display());
    }

    Ok(())
}
