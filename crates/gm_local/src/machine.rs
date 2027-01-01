//! What this computer can carry.

use std::path::Path;
use std::time::{Duration, Instant};

use gm_ai::RunOn;

use crate::Program;

/// A graphics card that the second engine can use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    pub memory: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    pub processor: String,
    /// Cores without their second threads, which do not help a model.
    pub cores: usize,
    pub memory: u64,
    /// Bytes a second that all cores together read from memory. Zero when not measured.
    pub memory_speed: u64,
    /// llama.cpp, if it is installed.
    pub llama: Option<Program>,
    pub card: Option<Card>,
}

/// Larger than the caches of any desktop processor, for all threads together.
const MEASURED: usize = 256 << 20;

impl Machine {
    /// Looks at the computer. Takes about a tenth of a second.
    pub fn detect() -> Self {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        system.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let cores = sysinfo::System::physical_core_count().unwrap_or(threads);
        let name = system.cpus().first().map(|core| core.brand().trim());
        let cores = cores.clamp(1, threads);
        Self {
            processor: name.unwrap_or("Processor").to_owned(),
            cores,
            memory: system.total_memory(),
            memory_speed: memory_speed(cores),
            llama: None,
            card: None,
        }
    }

    /// Looks for llama.cpp and a card as well, which takes another moment.
    #[must_use]
    pub fn with_llama(mut self, named: Option<&Path>, run_on: RunOn) -> Self {
        if let Some((program, card)) = Program::find(named) {
            self.llama = Some(program);
            // The cards of Macs with Intel processors are not what llama.cpp is made for, so
            // they are used only when the learner asks for it.
            let trusted = cfg!(not(all(target_os = "macos", target_arch = "x86_64")));
            self.card = card.filter(|_| match run_on {
                RunOn::Auto => trusted,
                RunOn::Card => true,
                RunOn::Processor => false,
            });
        }
        self
    }

    /// The part of the memory that a model may take, so that the editor, Lean and a browser
    /// still have room.
    pub fn share(&self) -> u64 {
        self.memory / 20 * 13
    }
}

fn memory_speed(threads: usize) -> u64 {
    let part = vec![1_u64; MEASURED / 8 / threads];
    let parts: Vec<Vec<u64>> = (0..threads).map(|_| part.clone()).collect();
    let start_of_all = Instant::now();
    let best = (0..8)
        .map_while(|round| {
            // Something else may keep the computer busy, and then a slower model would be
            // advised for good. So a slow result is measured again a little later.
            if round >= 3 {
                if start_of_all.elapsed() < Duration::from_millis(200) {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let start = Instant::now();
            std::thread::scope(|scope| {
                for part in &parts {
                    scope.spawn(|| {
                        let sum = part
                            .iter()
                            .fold(0_u64, |sum, value| sum.wrapping_add(*value));
                        std::hint::black_box(sum);
                    });
                }
            });
            Some(start.elapsed())
        })
        .min()
        .unwrap_or(Duration::MAX);
    let bytes = (parts.len() * part.len() * 8) as u128;
    u64::try_from(bytes * 1_000_000_000 / best.as_nanos().max(1)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_has_memory_and_cores() {
        let machine = Machine::detect();
        assert!(machine.cores >= 1 && machine.memory > 1 << 30);
        assert!(machine.memory_speed > 100_000_000, "{machine:?}");
    }
}
