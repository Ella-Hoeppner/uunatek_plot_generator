use bytemuck::NoUninit;
use easl::compile_easl_source_to_wgsl;
use hollow::{
  sketch::{FrameData, Sketch},
  wgpu::{
    bind::BindGroupWithLayout,
    buffer::{ArrayBuffer, Buffer, VectorBuffer},
    controller::WGPUController,
  },
};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64;
use wgpu::{RenderPipeline, ShaderModuleDescriptor, TextureView};

use crate::{
  geometry::{Pos, mix},
  noise::{NoiseLayerCharacteristics, noise_field},
  path::{ConvergenceFailure, Path, PathMethods},
  plot::{
    PAPER_DIMENSIONS, paper_outline_gcode, paper_paths_to_watercolor_gcode,
  },
};

#[repr(C)]
#[derive(Clone, Debug, Copy, Default, NoUninit)]
pub struct RenderPos {
  pub x: f32,
  pub y: f32,
}

impl From<Pos> for RenderPos {
  fn from(pos: Pos) -> Self {
    Self {
      x: pos.x as f32,
      y: pos.y as f32,
    }
  }
}

fn filter_paths_to_inside_paper(paths: Vec<Path>, buffer: f64) -> Vec<Path> {
  paths
    .into_iter()
    .map(|path| {
      path.filter_points(|pos| {
        pos.x.abs() < PAPER_DIMENSIONS[0] - buffer
          && pos.y.abs() < PAPER_DIMENSIONS[1] - buffer
      })
    })
    .flatten()
    .collect()
}

pub struct WatercolorInner {
  point_dot_render_pipeline: RenderPipeline,
  segment_render_pipeline: RenderPipeline,
  paper_render_pipeline: RenderPipeline,
  primary_bind_group: BindGroupWithLayout,
  dimensions_buffer: Buffer<[f32; 2]>,
  paper_rect_buffer: Buffer<[f32; 4]>,
  corner_vertex_buffer: ArrayBuffer<[f32; 2]>,
  paths: Vec<Path>,
  points_buffer: VectorBuffer<RenderPos>,
  segment_indices_buffer: VectorBuffer<[u32; 2]>,
}

pub enum Watercolor {
  Uninitialized,
  Initialized(WatercolorInner),
}

impl Watercolor {
  pub fn new() -> Self {
    Self::Uninitialized
  }
}
const SEED_FILE: &str = "seed.txt";
const GCODE_PLOT_FILE: &str = "plot.gcode";
const GCODE_PAPER_OUTLINE_FILE: &str = "paper_outline.gcode";

fn save_seed(seed: u64) {
  std::fs::write(SEED_FILE, seed.to_string()).unwrap()
}

fn load_seed() -> Option<u64> {
  std::fs::read_to_string(SEED_FILE).ok()?.trim().parse().ok()
}

fn clear_seed() {
  let _ = std::fs::remove_file(SEED_FILE);
}

fn generate_and_save_new_seed() -> u64 {
  let new_seed = rand::random::<u64>();
  save_seed(new_seed);
  new_seed
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
  let x = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
  x * x * (3.0 - 2.0 * x)
}

fn horizontal_circle_offset_paths(rng: &mut impl Rng) -> Option<Vec<Path>> {
  let lines: usize = 40;
  let noise = noise_field(
    20,
    |p, _rng| NoiseLayerCharacteristics {
      frequency: 3. * (8f64).powf(p),
      amplitude: 0.05 * (0.2f64).powf(p),
      feedback: mix(0.0, 0.1, p),
    },
    rng,
  );
  (0..lines)
    .map(|i| {
      let y = i as f64 / (lines - 1) as f64;
      Path::parametric(
        &|p| {
          let mut pos = Pos::new(((p * 2.) - 1.) * 1.3, ((y * 2.) - 1.) * 0.9);
          pos = pos + noise(pos) * smoothstep(0.95, 0.8, pos.mag());
          Ok(pos)
        },
        0.02,
      )
    })
    .collect::<Result<Vec<Path>, ConvergenceFailure>>()
    .ok()
}

fn distorted_circle_isolines(rng: &mut impl Rng) -> Option<Vec<Path>> {
  let lines: usize = 60;
  let radius_range = (0.05, 1.98);
  let noise_fade_in_range = (0.125, 0.35);
  let noise_fade_out_range = (1.25, 1.5);
  let page_edge_buffer = 0.1;
  let max_segment_length = 0.5;
  //
  let noise = noise_field(
    30,
    |p, _rng| NoiseLayerCharacteristics {
      frequency: 3. * (16f64).powf(p),
      amplitude: 0.2 * (0.03f64).powf(p),
      feedback: mix(0.2, 0.5, p),
    },
    rng,
  );
  (0..lines)
    .map(|i| {
      let p = (i as f64) / ((lines - 1) as f64);
      Path::isoline(
        |x: Pos| {
          let radius = mix(radius_range.0, radius_range.1, p);
          let noise_mangitude = 0.6
            * smoothstep(noise_fade_in_range.0, noise_fade_in_range.1, radius)
            * smoothstep(
              noise_fade_out_range.1,
              noise_fade_out_range.0,
              radius,
            );
          let offset_pos = x + noise(x) * noise_mangitude;
          offset_pos.mag() - radius
        },
        0.25,
        0.02,
      )
    })
    .collect::<Result<Vec<Path>, ConvergenceFailure>>()
    .ok()
    .map(|paths| {
      filter_paths_to_inside_paper(paths, page_edge_buffer)
        .into_iter()
        .map(|path| path.split_into_segments(max_segment_length))
        .flatten()
        .collect()
    })
}

fn flow_field(rng: &mut impl Rng) -> Option<Vec<Path>> {
  let lines: usize = 90;
  let page_edge_buffer = 0.1;
  let max_segment_length = 0.6;
  //
  let noise = noise_field(
    30,
    |p, _rng| NoiseLayerCharacteristics {
      frequency: 0.8 * (48f64).powf(p),
      amplitude: 1.2 * (0.01f64).powf(p),
      feedback: mix(0.2, 0.5, p),
    },
    rng,
  );
  (0..lines)
    .map(|i| {
      let p = (i as f64) / ((lines - 1) as f64);
      let x = ((p * 2.) - 1.) * PAPER_DIMENSIONS[0] * 1.5;
      Path::parametric(
        |p| {
          let y = ((p * 2.) - 1.) * PAPER_DIMENSIONS[1] * 1.5;
          let base_pos = Pos::new(x, y);
          Ok(base_pos + noise(base_pos) * 0.4)
        },
        0.01,
      )
      /*Path::isoline(
        |x: Pos| {
          let radius = mix(radius_range.0, radius_range.1, p);
          let noise_mangitude = 0.6
            * smoothstep(noise_fade_in_range.0, noise_fade_in_range.1, radius)
            * smoothstep(
              noise_fade_out_range.1,
              noise_fade_out_range.0,
              radius,
            );
          let offset_pos = x + noise(x) * noise_mangitude;
          offset_pos.mag() - radius
        },
        0.25,
        0.02,
      )*/
    })
    .collect::<Result<Vec<Path>, ConvergenceFailure>>()
    .ok()
    .map(|paths| {
      filter_paths_to_inside_paper(paths, page_edge_buffer)
        .into_iter()
        .map(|path| path.split_into_segments(max_segment_length))
        .flatten()
        .collect()
    })
}

fn easl_paths(_rng: &mut impl Rng) -> Option<Vec<Path>> {
  let contents = std::fs::read_to_string("easl_outputs/5.txt").ok()?;
  let mut lines = contents.lines();

  let header = lines.next()?.trim().strip_prefix('[')?.strip_suffix(']')?;
  let mut header_parts = header.split_whitespace();
  let path_len: usize = header_parts.next()?.strip_suffix('u')?.parse().ok()?;
  let num_paths: usize =
    header_parts.next()?.strip_suffix('u')?.parse().ok()?;

  let data_line = lines.next()?.trim().strip_prefix('[')?.strip_suffix(']')?;

  let mut points = Vec::with_capacity(path_len * num_paths);
  let mut rest = data_line.trim();
  while let Some(after_open) = rest.strip_prefix("(vec2f ") {
    let close = after_open.find(')')?;
    let coords = &after_open[..close];
    let mut parts = coords.split_whitespace();
    let x: f64 = parts.next()?.parse().ok()?;
    let y: f64 = parts.next()?.parse().ok()?;
    points.push(Pos::new(x, y));
    rest = after_open[close + 1..].trim_start();
  }

  let paths = points
    .chunks(path_len)
    .filter(|chunk| chunk.len() == path_len)
    .filter_map(|chunk| {
      let path: Vec<Pos> = chunk
        .iter()
        .copied()
        .filter(|p| {
          !(p.x == -100. && p.y == -100.) && !(p.x == 0. && p.y == 0.)
        })
        .collect();
      if path.is_empty() { None } else { Some(path) }
    })
    .collect();
  Some(paths)
}

fn trimmed_easl_paths(rng: &mut impl Rng) -> Option<Vec<Path>> {
  let p = easl_paths(rng).unwrap();
  Some(vec![p[0].clone(), p[6].clone()])
  //Some(easl_paths(rng).unwrap().into_iter().skip(253).collect())
}

fn test_paths(_rng: &mut impl Rng) -> Option<Vec<Path>> {
  Some(vec![
    vec![(-1., -1.).into(), (1., 1.).into()],
    vec![(-1., 1.).into(), (1., -1.).into()],
  ])
}

fn sd_box(pos: Pos, size: Pos) -> f64 {
  let d = Pos::new(pos.x.abs() - size.x, pos.y.abs() - size.y);
  Pos::new(d.x.max(0.), d.y.max(0.)).mag() + d.x.max(d.y).min(0.)
}

fn distorted_rect_isolines(rng: &mut impl Rng) -> Option<Vec<Path>> {
  let lines: usize = 60;
  let radius_range = (0.05, 1.98);
  let rounding_range = (0.025, 0.5);
  let rotation_range = (1., 1.75);
  let noise_fade_in_range = (0.125, 0.35);
  let noise_fade_out_range = (1.25, 1.5);
  let page_edge_buffer = 0.1;
  let max_segment_length = 0.5;
  //
  let noise = noise_field(
    30,
    |p, _rng| NoiseLayerCharacteristics {
      frequency: 3. * (16f64).powf(p),
      amplitude: 0.2 * (0.03f64).powf(p),
      feedback: mix(0.2, 0.5, p),
    },
    rng,
  );
  (0..lines)
    .map(|i| {
      let p = (i as f64) / ((lines - 1) as f64);
      Path::isoline(
        |x: Pos| {
          let radius = mix(radius_range.0, radius_range.1, p);
          let rounding = mix(rounding_range.0, rounding_range.1, p);
          let rotation = mix(rotation_range.0, rotation_range.1, p);
          let noise_mangitude = 0.35
            * smoothstep(noise_fade_in_range.0, noise_fade_in_range.1, radius)
            * smoothstep(
              noise_fade_out_range.1,
              noise_fade_out_range.0,
              radius,
            );
          let offset_pos = x.rot(rotation) + noise(x) * noise_mangitude;
          // offset_pos.mag() - radius
          sd_box(offset_pos, Pos::new(radius, radius)) - rounding
        },
        0.25,
        0.02,
      )
    })
    .collect::<Result<Vec<Path>, ConvergenceFailure>>()
    .ok()
    .map(|paths| {
      filter_paths_to_inside_paper(paths, page_edge_buffer)
        .into_iter()
        .map(|path| path.split_into_segments(max_segment_length))
        .flatten()
        .collect()
    })
}

impl Watercolor {
  fn regenerate(&mut self, wgpu: &WGPUController) {
    //
    // let path_generator = horizontal_circle_offset_paths;
    // let path_generator = distorted_circle_isolines;
    // let path_generator = distorted_rect_isolines;
    let path_generator = trimmed_easl_paths;
    //

    let paths = loop {
      let seed = load_seed().unwrap_or_else(|| generate_and_save_new_seed());
      let mut rng = Pcg64::seed_from_u64(seed);

      if let Some(paths) = path_generator(&mut rng) {
        break paths;
      } else {
        clear_seed();
        println!("seed was rejected, retrying generation...")
      }
    };

    let dimensions_buffer = wgpu.buffer([1., 1.]);
    let paper_rect_buffer = wgpu.buffer([0.; 4]);
    let mut points_buffer: VectorBuffer<RenderPos> = wgpu.vector_buffer();
    points_buffer.overwrite(
      wgpu,
      &paths
        .iter()
        .flatten()
        .map(|p: &Pos| RenderPos {
          x: (p.x / PAPER_DIMENSIONS[0]) as f32,
          y: (p.y / PAPER_DIMENSIONS[1]) as f32,
        })
        .collect::<Vec<RenderPos>>(),
    );
    let corner_vertex_buffer = wgpu.array_buffer(&[
      [1., 1.],
      [-1., -1.],
      [1., -1.],
      [-1., -1.],
      [1., 1.],
      [-1., 1.],
    ]);
    let mut segment_indices_buffer = wgpu.vector_buffer();
    segment_indices_buffer.overwrite(
      wgpu,
      &paths
        .iter()
        .fold((0, vec![]), |(prior_point_count, segments), path| {
          (
            prior_point_count + path.len(),
            segments
              .into_iter()
              .chain((0..(path.len() - 1)).map(|i| {
                [
                  prior_point_count as u32 + i as u32,
                  prior_point_count as u32 + i as u32 + 1,
                ]
              }))
              .collect(),
          )
        })
        .1,
    );
    let primary_bind_group = wgpu
      .build_bind_group_with_layout()
      .with_uniform_buffer_entry(&dimensions_buffer)
      .with_uniform_buffer_entry(&paper_rect_buffer)
      .with_read_only_storage_buffer_entry(&points_buffer)
      .build();
    let shader = wgpu.shader(ShaderModuleDescriptor {
      label: None,
      source: wgpu::ShaderSource::Wgsl({
        let wgsl = compile_easl_source_to_wgsl(include_str!("render.easl"))
          .unwrap()
          .unwrap()
          .into();
        wgsl
      }),
    });
    let segment_render_pipeline = wgpu
      .build_render_pipeline()
      .add_bind_group_layout(&primary_bind_group.layout)
      .add_vertex_buffer_layout(
        corner_vertex_buffer
          .vertex_layout(&wgpu::vertex_attr_array![0 => Float32x2]),
      )
      .add_vertex_buffer_layout(
        segment_indices_buffer
          .instance_layout(&wgpu::vertex_attr_array![1 => Uint32x2]),
      )
      .build_with_shader_entry_points(
        &shader,
        Some("segment_vertex"),
        Some(Some("segment_fragment")),
      );
    let point_dot_render_pipeline = wgpu
      .build_render_pipeline()
      .add_bind_group_layout(&primary_bind_group.layout)
      .add_vertex_buffer_layout(
        corner_vertex_buffer
          .vertex_layout(&wgpu::vertex_attr_array![0 => Float32x2]),
      )
      .build_with_shader_entry_points(
        &shader,
        Some("point_dot_vertex"),
        Some(Some("point_dot_fragment")),
      );
    let paper_render_pipeline = wgpu
      .build_render_pipeline()
      .add_bind_group_layout(&primary_bind_group.layout)
      .add_vertex_buffer_layout(
        corner_vertex_buffer
          .vertex_layout(&wgpu::vertex_attr_array![0 => Float32x2]),
      )
      .build_with_shader_entry_points(
        &shader,
        Some("paper_vertex"),
        Some(Some("paper_fragment")),
      );
    *self = Watercolor::Initialized(WatercolorInner {
      paths,
      segment_render_pipeline,
      point_dot_render_pipeline,
      paper_render_pipeline,
      dimensions_buffer,
      paper_rect_buffer,
      segment_indices_buffer,
      primary_bind_group,
      corner_vertex_buffer,
      points_buffer,
    });
  }
}

impl Sketch for Watercolor {
  fn init(&mut self, _: &WGPUController) {}

  fn update(
    &mut self,
    wgpu: &WGPUController,
    surface_view: TextureView,
    data: FrameData,
  ) {
    if let Watercolor::Uninitialized = self {
      self.regenerate(wgpu);
    }
    if let Watercolor::Initialized(inner) = self {
      let paper_aspect = PAPER_DIMENSIONS[0] / PAPER_DIMENSIONS[1];
      let window_aspect = data.dimensions[0] as f64 / data.dimensions[1] as f64;
      let (scale_x, scale_y) = if paper_aspect <= window_aspect {
        (paper_aspect / window_aspect, 1.0)
      } else {
        (1.0, window_aspect / paper_aspect)
      };

      let min_dim = data.dimensions[0].min(data.dimensions[1]) as f32;
      let normalized_dimensions = (
        data.dimensions[0] as f32 / min_dim,
        data.dimensions[1] as f32 / min_dim,
      );
      wgpu
        .write_buffer(
          &inner.dimensions_buffer,
          [
            data.dimensions[0] as f32 / min_dim,
            data.dimensions[1] as f32 / min_dim,
          ],
        )
        .write_buffer(
          &inner.paper_rect_buffer,
          [0., 0., scale_x as f32, scale_y as f32],
        );
      wgpu.with_encoder(|encoder| {
        encoder
          .clearing_render_pass(
            &surface_view,
            wgpu::Color {
              r: 0.6,
              g: 0.6,
              b: 0.6,
              a: 1.,
            },
          )
          .with_bind_groups([&inner.primary_bind_group])
          .with_vertex_buffer(0, &inner.corner_vertex_buffer)
          .with_pipeline(&inner.paper_render_pipeline)
          .draw(0..6, 0..1);
        let paths_to_render = if data.mouse_down
          && let Some(mouse_pos) = data.mouse_pos
        {
          (inner.paths.len() as f32
            * (((mouse_pos.0 / normalized_dimensions.0) + 1.) * 0.5)
              .clamp(0., 1.)) as usize
        } else {
          inner.paths.len()
        };
        println!("{paths_to_render}");
        let segments_to_render: usize = (0..paths_to_render)
          .map(|i| inner.paths.get(i).map(|p| p.len() - 1).unwrap_or(0))
          .sum();
        encoder
          .simple_render_pass(&surface_view)
          .with_bind_groups([&inner.primary_bind_group])
          .with_vertex_buffer(0, &inner.corner_vertex_buffer)
          .with_vertex_buffer(1, &inner.segment_indices_buffer)
          .with_pipeline(&inner.segment_render_pipeline)
          .draw(0..6, 0..segments_to_render as u32);
        /*encoder
        .simple_render_pass(&surface_view)
        .with_bind_groups([&inner.primary_bind_group])
        .with_vertex_buffer(0, &inner.corner_vertex_buffer)
        .with_pipeline(&inner.point_dot_render_pipeline)
        .draw(0..6, 0..inner.points_buffer.len() as u32);*/
      });
    }
  }

  fn key_down(&mut self, key: &str, _data: FrameData) {
    if let Watercolor::Initialized(inner) = self {
      match key {
        "r" => {
          clear_seed();
          *self = Watercolor::Uninitialized;
        }
        "p" => {
          std::fs::write(
            GCODE_PLOT_FILE,
            paper_paths_to_watercolor_gcode(inner.paths.clone()),
          )
          .unwrap();
          println!("saved plot gcode file");
        }
        "o" => {
          std::fs::write(GCODE_PAPER_OUTLINE_FILE, paper_outline_gcode())
            .unwrap();
          println!("saved paper outline gcode file");
        }
        _ => {}
      }
    }
  }
}
