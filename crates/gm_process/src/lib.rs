//! Runs one program to its end. Another thread can stop it, together with every program
//! that it has started itself, such as the compilers below a build.

use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("{program} could not be started: {source}")]
    Start {
        program: String,
        source: std::io::Error,
    },
    #[error("stopped")]
    Stopped,
    /// What it said about errors went to `listen`; some programs print them instead.
    #[error("the program ended with an error")]
    Failed { printed: String },
}

/// Runs `command` and returns what it printed. Each line of its error output goes to
/// `listen` as it comes; a progress line that is written over itself counts as a new one.
pub fn run(
    command: &mut Command,
    stop: &AtomicBool,
    listen: &mut dyn FnMut(&str),
) -> Result<String, ProcessError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // A group of its own, so that all of it can be stopped.
        command.process_group(0);
    }
    let program = command.get_program().to_string_lossy().into_owned();
    let failed = |source| ProcessError::Start {
        program: program.clone(),
        source,
    };
    if stop.load(Ordering::Relaxed) {
        return Err(ProcessError::Stopped);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return Err(failed(error)),
    };
    let (output, errors) = (child.stdout.take(), child.stderr.take());
    std::thread::scope(|scope| {
        let printed = scope.spawn(move || {
            let mut printed = Vec::new();
            if let Some(mut output) = output {
                // A pipe that breaks ends the text; the exit code tells the rest.
                let _ = output.read_to_end(&mut printed);
            }
            String::from_utf8_lossy(&printed).into_owned()
        });
        let (send, lines) = mpsc::channel();
        scope.spawn(move || {
            if let Some(errors) = errors {
                read_lines(errors, |line| send.send(line).is_ok());
            }
        });
        let status = loop {
            if stop.load(Ordering::Relaxed) {
                end(&mut child);
                return Err(ProcessError::Stopped);
            }
            match lines.recv_timeout(Duration::from_millis(20)) {
                Ok(line) => {
                    listen(&line);
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                // Without this the loop would spin until the program ends.
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {}
                Err(error) => return Err(failed(error)),
            }
        };
        for line in lines {
            listen(&line);
        }
        let printed = printed.join().unwrap_or_default();
        if status.success() {
            Ok(printed)
        } else {
            Err(ProcessError::Failed { printed })
        }
    })
}

/// It may have ended by itself just now, so nothing here can fail in a way that matters.
fn end(child: &mut Child) {
    #[cfg(unix)]
    if let Some(group) = i32::try_from(child.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    {
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn read_lines(errors: impl Read, mut send: impl FnMut(String) -> bool) {
    let mut line = Vec::new();
    for byte in BufReader::new(errors).bytes() {
        let Ok(byte) = byte else { break };
        if byte != b'\r' && byte != b'\n' {
            line.push(byte);
            continue;
        }
        let text = String::from_utf8_lossy(&line).trim().to_owned();
        line.clear();
        if !text.is_empty() && !send(text) {
            return;
        }
    }
    if !line.is_empty() {
        send(String::from_utf8_lossy(&line).trim().to_owned());
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Instant;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn returns_what_is_printed_and_passes_on_what_is_said() {
        let mut said = Vec::new();
        let stop = AtomicBool::new(false);
        let script = "echo out; printf '1%%\\r2%%\\n' >&2; printf end >&2";
        let printed = run(&mut shell(script), &stop, &mut |line| {
            said.push(line.to_owned())
        });
        assert_eq!(printed.unwrap(), "out\n");
        assert_eq!(said, ["1%", "2%", "end"]);
    }

    #[test]
    fn tells_a_failure_from_a_missing_program() {
        let stop = AtomicBool::new(false);
        let failed = run(&mut shell("exit 3"), &stop, &mut |_| {});
        assert!(matches!(failed, Err(ProcessError::Failed { .. })));
        let missing = run(&mut Command::new("/no/such/program"), &stop, &mut |_| {});
        assert!(matches!(missing, Err(ProcessError::Start { .. })));
    }

    #[test]
    fn stopping_ends_the_programs_below_it_too() {
        let stop = AtomicBool::new(false);
        let start = Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(200));
                stop.store(true, Ordering::Relaxed);
            });
            // The inner program keeps the pipes open, so a leftover would block the end.
            let stopped = run(&mut shell("sleep 30 & sleep 30"), &stop, &mut |_| {});
            assert!(matches!(stopped, Err(ProcessError::Stopped)));
        });
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
