//! `scene`: checking and evaluating scene files.

use std::io::{self, Write};

use gm_scene::Scene;

use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "scene",
    usage: "  grandmath-cli scene check <file>            check a scene
  grandmath-cli scene eval <file> <tick>...   print the animated values at each tick",
    run,
};

fn run(arguments: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    match arguments {
        ["check", file] => {
            let scene = load(file)?;
            Ok(writeln!(
                output,
                "ok: {} nodes={} tracks={} steps={}",
                scene.id,
                scene.nodes.len(),
                scene.tracks.len(),
                scene.steps.len()
            )?)
        }
        ["eval", file, ticks @ ..] if !ticks.is_empty() => {
            let ticks: Vec<i32> = ticks
                .iter()
                .map(|tick| {
                    tick.parse()
                        .map_err(|_| Failure::Usage(format!("{tick:?} is not a tick")))
                })
                .collect::<Result<_, _>>()?;
            let scene = load(file)?;
            for tick in ticks {
                print_values(&scene, tick, output)?;
            }
            Ok(())
        }
        _ => Err(Failure::unknown()),
    }
}

pub fn load(file: &str) -> Result<Scene, Failure> {
    let bytes = std::fs::read(file)
        .map_err(|error| Failure::Problem(format!("cannot read {file}: {error}")))?;
    Scene::from_json(&bytes)
        .map_err(|error| Failure::Problem(format!("{file} is not a valid scene\n{error}")))
}

/// One JSON object per line, as `spec/check_scene.py` prints it. Identifiers in a valid
/// scene need no escaping.
fn print_values(scene: &Scene, tick: i32, output: &mut dyn Write) -> io::Result<()> {
    write!(output, "{{\"t\":{tick},\"values\":{{")?;
    for (index, (track, value)) in scene.values_at(tick).enumerate() {
        let separator = if index == 0 { "" } else { "," };
        write!(
            output,
            "{separator}\"{}.{}\":{value}",
            track.node,
            track.prop.name()
        )?;
    }
    writeln!(output, "}}}}")
}
