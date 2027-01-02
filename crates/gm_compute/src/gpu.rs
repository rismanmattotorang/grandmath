//! The graphics card, through Metal, Vulkan or Direct3D 12. A failure is an error and never
//! a panic, so that the processor can take over (`GM-CMP-2`).

use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BindGroupDescriptor, BindGroupEntry, Buffer, BufferDescriptor, BufferUsages, ComputePipeline,
    Device, DeviceDescriptor, Instance, InstanceDescriptor, MapMode, PollType, Queue,
    RequestAdapterOptions,
};

use crate::{Backend, COSINE, ComputeError, Job};

const PATIENCE: Duration = Duration::from_secs(5);

pub struct Gpu {
    name: String,
    device: Device,
    queue: Queue,
    pipeline: ComputePipeline,
    cosine: Buffer,
    /// One job at a time, so that an error belongs to the job that made it.
    turn: Mutex<()>,
}

impl Gpu {
    /// The fastest graphics card, or why there is none. A program that only pretends to be
    /// one is refused, unless `software` asks for it, as tests do.
    pub fn new(software: bool) -> Result<Self, ComputeError> {
        let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let options = RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..RequestAdapterOptions::default()
        };
        let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(failed)?;
        let about = adapter.get_info();
        if about.device_type == wgpu::DeviceType::Cpu && !software {
            return Err(ComputeError::Device(format!(
                "{} is not a graphics card",
                about.name
            )));
        }
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))
                .map_err(failed)?;
        // The default handler ends the program. Errors are collected for each job instead.
        device.on_uncaptured_error(std::sync::Arc::new(|error| {
            log::error!("the graphics card reports: {error}");
        }));
        let module = device.create_shader_module(wgpu::include_wgsl!("gpu.wgsl"));
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("waves"),
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let cosine = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("cosine"),
            contents: bytemuck::cast_slice(COSINE.as_slice()),
            usage: BufferUsages::STORAGE,
        });
        Ok(Self {
            name: format!("{} ({})", about.name, about.backend),
            device,
            queue,
            pipeline,
            cosine,
            turn: Mutex::new(()),
        })
    }

    fn compute(&self, job: &Job) -> Result<Vec<i32>, ComputeError> {
        let samples = job.samples() as u32;
        let waves: Vec<[u32; 4]> = job
            .waves
            .iter()
            .map(|wave| {
                [
                    wave.amplitude.cast_unsigned(),
                    wave.phase,
                    wave.across,
                    wave.down,
                ]
            })
            .collect();
        let given = |label, contents: &[u8], usage| {
            self.device.create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let waves_buffer = given("waves", bytemuck::cast_slice(&waves), BufferUsages::STORAGE);
        let grid = [job.columns, samples, waves.len() as u32, 0];
        let grid = given("grid", bytemuck::cast_slice(&grid), BufferUsages::UNIFORM);
        let size = u64::from(samples) * 4;
        let empty = |label, usage| {
            self.device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let sums = empty("sums", BufferUsages::STORAGE | BufferUsages::COPY_SRC);
        let back = empty("back", BufferUsages::COPY_DST | BufferUsages::MAP_READ);
        let buffers = [&waves_buffer, &self.cosine, &grid, &sums];
        let entries: Vec<BindGroupEntry> = (0..)
            .zip(buffers)
            .map(|(binding, buffer)| BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        let group = self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("waves"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(samples.div_ceil(64), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&sums, 0, &back, 0, size);
        self.queue.submit([encoder.finish()]);

        let (send, receive) = mpsc::channel();
        back.map_async(MapMode::Read, .., move |result| {
            // Nobody listens any more when the job has been given up.
            let _ = send.send(result);
        });
        self.device
            .poll(PollType::Wait {
                submission_index: None,
                timeout: Some(PATIENCE),
            })
            .map_err(failed)?;
        receive.try_recv().map_err(failed)?.map_err(failed)?;
        let bytes = back.get_mapped_range(..).map_err(failed)?;
        Ok(bytemuck::pod_collect_to_vec(&bytes))
    }
}

impl Backend for Gpu {
    fn name(&self) -> &str {
        &self.name
    }

    fn run(&self, job: &Job) -> Result<Vec<i32>, ComputeError> {
        job.check()?;
        if job.work() == 0 {
            return Ok(vec![0; job.samples()]);
        }
        // A job that failed leaves nothing behind that the next one could trip over.
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let errors = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let sums = self.compute(job);
        if let Some(error) = pollster::block_on(errors.pop()) {
            return Err(failed(error));
        }
        sums
    }
}

fn failed(error: impl std::fmt::Display) -> ComputeError {
    ComputeError::Device(error.to_string())
}
