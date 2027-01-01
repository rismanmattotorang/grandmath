//! Which device gets a job. Each one is timed twice, a line is fitted, and the cheapest wins
//! (`GM-CMP-1`, theorems `pick_optimal` and `offload_iff` in `proofs/`).

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{Backend, ComputeError, Cpu, Job, Wave};

/// Time as a line: `fixed + work * per_item`, in picoseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cost {
    pub fixed: u64,
    pub per_item: u64,
}

impl Cost {
    /// The line through two measurements, the second with more work.
    fn through(small: (u64, Duration), large: (u64, Duration)) -> Self {
        let picoseconds = |time: Duration| {
            u64::try_from(time.as_nanos().saturating_mul(1000)).unwrap_or(u64::MAX)
        };
        let (low, high) = (picoseconds(small.1), picoseconds(large.1));
        let per_item = (high.saturating_sub(low) / (large.0 - small.0).max(1)).max(1);
        Self {
            fixed: low.saturating_sub(per_item.saturating_mul(small.0)),
            per_item,
        }
    }

    pub fn of(self, work: u64) -> u64 {
        self.fixed
            .saturating_add(self.per_item.saturating_mul(work))
    }
}

/// What was measured on this computer. Keep it, and measure again when a device changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calibration {
    /// By the name of the device.
    pub costs: Vec<(String, Cost)>,
}

/// Gives each job to the device that should finish first.
pub struct Dispatcher {
    /// The processor is the first.
    backends: Vec<Box<dyn Backend>>,
    costs: Vec<Cost>,
}

impl Dispatcher {
    /// Only the processor, without measuring.
    pub fn processor() -> Self {
        let cost = Cost {
            fixed: 0,
            per_item: 1,
        };
        Self {
            backends: vec![Box::new(Cpu)],
            costs: vec![cost],
        }
    }

    /// The processor and `others`. Devices that `known` does not name are measured, which
    /// takes some tens of milliseconds; a device that fails is left out.
    pub fn new(others: Vec<Box<dyn Backend>>, known: &Calibration) -> Self {
        let mut this = Self {
            backends: Vec::new(),
            costs: Vec::new(),
        };
        let all = std::iter::once(Box::new(Cpu) as Box<dyn Backend>).chain(others);
        for (at, backend) in all.enumerate() {
            let stored = known.costs.iter().find(|(name, _)| name == backend.name());
            let cost = stored.map_or_else(|| measure(backend.as_ref()), |(_, cost)| Ok(*cost));
            match cost {
                Ok(cost) => {
                    this.backends.push(backend);
                    this.costs.push(cost);
                }
                Err(error) if at > 0 => log::warn!("{} is not used: {error}", backend.name()),
                Err(_) => return Self::processor(),
            }
        }
        this
    }

    pub fn calibration(&self) -> Calibration {
        let names = self
            .backends
            .iter()
            .map(|backend| backend.name().to_owned());
        Calibration {
            costs: names.zip(self.costs.iter().copied()).collect(),
        }
    }

    /// The device that `job` would go to.
    pub fn choice(&self, job: &Job) -> &str {
        self.backends[self.pick(job)].name()
    }

    fn pick(&self, job: &Job) -> usize {
        let work = job.work();
        (0..self.costs.len())
            .min_by_key(|at| self.costs[*at].of(work))
            .unwrap_or(0)
    }

    /// The sums of `job`. If its device fails, the processor does it (`GM-CMP-2`).
    pub fn run(&self, job: &Job) -> Result<Vec<i32>, ComputeError> {
        let backend = &self.backends[self.pick(job)];
        match backend.run(job) {
            Err(ComputeError::Device(error)) => {
                log::warn!(
                    "{} failed, so the processor takes over: {error}",
                    backend.name()
                );
                Cpu.run(job)
            }
            result => result,
        }
    }
}

fn measure(backend: &dyn Backend) -> Result<Cost, ComputeError> {
    let job = |columns, waves: u32| Job {
        waves: (0..waves)
            .map(|at| Wave {
                amplitude: 1000,
                phase: at << 20,
                across: at * 40_503,
                down: 0,
            })
            .collect(),
        columns,
        rows: 1,
    };
    let time = |job: &Job| -> Result<(u64, Duration), ComputeError> {
        let mut best = Duration::MAX;
        // The first run also compiles the kernel or wakes the threads.
        for _ in 0..4 {
            let start = Instant::now();
            backend.run(job)?;
            best = best.min(start.elapsed());
        }
        Ok((job.work(), best))
    };
    Ok(Cost::through(time(&job(256, 16))?, time(&job(4096, 256))?))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Broken;
    impl Backend for Broken {
        fn name(&self) -> &str {
            "broken"
        }
        fn run(&self, _: &Job) -> Result<Vec<i32>, ComputeError> {
            Err(ComputeError::Device("unplugged".into()))
        }
    }

    fn job(columns: u32) -> Job {
        let wave = Wave {
            amplitude: 32_768,
            phase: 0,
            across: 1 << 30,
            down: 0,
        };
        Job {
            waves: vec![wave],
            columns,
            rows: 1,
        }
    }

    #[test]
    fn a_line_goes_through_its_two_measurements() {
        let cost = Cost::through(
            (10, Duration::from_nanos(30)),
            (110, Duration::from_nanos(130)),
        );
        assert_eq!(
            cost,
            Cost {
                fixed: 20_000,
                per_item: 1000
            }
        );
    }

    #[test]
    fn a_device_is_used_only_above_the_size_where_it_pays() {
        let known = Calibration {
            costs: vec![
                (
                    "processor".into(),
                    Cost {
                        fixed: 0,
                        per_item: 10,
                    },
                ),
                (
                    "broken".into(),
                    Cost {
                        fixed: 1000,
                        per_item: 1,
                    },
                ),
            ],
        };
        let dispatcher = Dispatcher::new(vec![Box::new(Broken)], &known);
        assert_eq!(dispatcher.choice(&job(100)), "processor");
        assert_eq!(dispatcher.choice(&job(1000)), "broken");
        // It fails, and the learner still gets the picture.
        assert_eq!(
            dispatcher.run(&job(1000)).unwrap()[..4],
            [32_768, 0, -32_768, 0]
        );
    }

    #[test]
    fn a_device_that_cannot_be_measured_is_left_out() {
        let dispatcher = Dispatcher::new(vec![Box::new(Broken)], &Calibration::default());
        assert_eq!(dispatcher.calibration().costs.len(), 1);
    }

    #[test]
    fn a_sum_that_could_overflow_is_refused() {
        let mut large = job(1);
        large.waves = vec![large.waves[0]; crate::MOST_WAVES + 1];
        assert_eq!(
            Dispatcher::processor().run(&large),
            Err(ComputeError::TooLarge)
        );
        large.waves.truncate(crate::MOST_WAVES);
        assert_eq!(Dispatcher::processor().run(&large), Ok(vec![1 << 30]));
    }
}
