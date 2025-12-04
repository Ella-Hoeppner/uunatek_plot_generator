use std::f64::consts::TAU;

use rand::Rng;

use crate::geometry::Pos;

// #[derive(Debug, Clone, Copy)]
// pub struct NoiseFieldParams {
//   pub layers: usize,
//   pub max_frequency: f64,
//   pub min_frequency: f64,
//   pub max_amplitude: f64,
//   pub min_amplitude: f64,
//   pub feedback: f64,
// }

// impl Default for NoiseFieldParams {
//   fn default() -> Self {
//     Self {
//       layers: 10,
//       max_frequency: 10.,
//       min_frequency: 3.,
//       max_amplitude: 0.2,
//       min_amplitude: 0.025,
//       feedback: 0.0,
//     }
//   }
// }

#[derive(Debug, Clone, Copy)]
pub struct NoiseLayerCharacteristics {
  pub frequency: f64,
  pub amplitude: f64,
  pub feedback: f64,
}

pub fn noise_field<R: Rng, F: Fn(f64, &mut R) -> NoiseLayerCharacteristics>(
  layers: usize,
  layer_characteristic_picker: F,
  rng: &mut R,
) -> impl Fn(Pos) -> Pos + use<R, F> {
  let (phases, characteristics, alignment_dirs, offset_dirs): (
    Vec<f64>,
    Vec<NoiseLayerCharacteristics>,
    Vec<Pos>,
    Vec<Pos>,
  ) = (0..layers)
    .map(|i| {
      (
        rng.random::<f64>() * TAU,
        layer_characteristic_picker(i as f64 / (layers - 1) as f64, rng),
        Pos::random_dir(rng),
        Pos::random_dir(rng),
      )
    })
    .collect();
  move |pos| {
    let mut seed = pos;
    let mut current_pos = pos;
    for i in 0..layers {
      let characteristics = characteristics[i];
      let offset = offset_dirs[i]
        * (((alignment_dirs[i].dot(seed) * characteristics.frequency)
          + phases[i])
          .sin()
          * characteristics.amplitude);
      current_pos = current_pos + offset;
      seed = seed + offset * characteristics.feedback;
    }
    current_pos - pos
  }
}
