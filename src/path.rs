use std::f64::consts::TAU;

use take_mut::take;

use crate::geometry::Pos;

pub type Path = Vec<Pos>;

pub struct ConvergenceFailure;

pub trait PathMethods: Sized {
  fn path_length(&self) -> f64;
  fn perpendicular_offset(
    &self,
    offset_magnitude: &impl Fn(f64) -> f64,
  ) -> Self;
  fn bulge(
    &self,
    n: usize,
    offset_magnitude: &impl Fn(f64) -> f64,
  ) -> Vec<Self>;
  fn simplify(&self, point_removal_threshold: f64) -> Self;
  fn thicken(&self, n: usize, spread: f64) -> Vec<Self>;
  fn parametric(
    f: impl Fn(f64) -> Result<Pos, ConvergenceFailure>,
    segment_length: f64,
  ) -> Result<Self, ConvergenceFailure>;
  fn isoline(
    f: impl Fn(Pos) -> f64,
    seed_circle_radius: f64,
    segment_length: f64,
  ) -> Result<Self, ConvergenceFailure>;
  fn filter_points(self, p: impl Fn(Pos) -> bool) -> Vec<Self>;
  fn split_into_segments(self, max_length: f64) -> Vec<Self>;
}
impl PathMethods for Path {
  fn path_length(&self) -> f64 {
    self
      .windows(2)
      .map(|window| window[0].dist(window[1]))
      .sum()
  }
  fn perpendicular_offset(
    &self,
    offset_magnitude: &impl Fn(f64) -> f64,
  ) -> Self {
    let path_length = self.path_length();
    (0..self.len())
      .fold((0., vec![]), |(distance_travelled, mut new_path), i| {
        let current = self[i];
        let prev = self[i.checked_sub(1).unwrap_or(0)];
        let next = self[(i + 1).min(self.len() - 1)];
        let offset_pos = current
          + (next - prev).normalize().perpendicular()
            * offset_magnitude(distance_travelled / path_length);
        new_path.push(offset_pos);
        (distance_travelled + current.dist(next), new_path)
      })
      .1
  }
  fn simplify(&self, point_removal_threshold: f64) -> Self {
    let mut new_path = vec![self[0]];
    for i in 1..self.len() - 1 {
      let prev = *new_path.last().unwrap();
      let current = self[i];
      let next = self[i + 1];
      let straightness = -(next - current)
        .normalize()
        .dot((prev - current).normalize());
      if straightness < point_removal_threshold {
        new_path.push(current);
      }
    }
    new_path.push(*self.last().unwrap());
    new_path
  }
  fn bulge(
    &self,
    n: usize,
    offset_magnitude: &impl Fn(f64) -> f64,
  ) -> Vec<Self> {
    (0..n)
      .map(|i| {
        let p = ((i as f64) / (n - 1) as f64) * 2. - 1.;
        self.perpendicular_offset(&|x| p * offset_magnitude(x))
      })
      .collect()
  }
  fn thicken(&self, n: usize, spread: f64) -> Vec<Self> {
    self.bulge(n, &|_| spread)
  }
  fn parametric(
    f: impl Fn(f64) -> Result<Pos, ConvergenceFailure>,
    segment_length: f64,
  ) -> Result<Self, ConvergenceFailure> {
    let mut last_p = 0.;
    let mut points = vec![f(0.)?];
    const EPSILON: f64 = 0.0001f64;
    loop {
      let mut new_p = last_p + segment_length;
      let mut point = Pos::default();
      let mut min_p = last_p;
      let mut max_p: Option<f64> = None;
      let mut attempts = 0usize;
      loop {
        attempts += 1;
        if attempts > 1000 {
          return Err(ConvergenceFailure);
        }
        point = f(new_p)?;
        let dist = point.dist(*points.last().unwrap());
        let err = segment_length - dist;
        if err.abs() < EPSILON {
          break;
        }
        if let Some(max_p) = &mut max_p {
          if err > 0. {
            min_p = new_p;
          } else {
            *max_p = new_p;
          }
          new_p = (*max_p + min_p) * 0.5;
        } else {
          if err < 0. {
            max_p = Some(new_p);
            new_p = (new_p + min_p) * 0.5;
          } else {
            new_p += segment_length;
          }
        }
      }
      if new_p > 1. {
        break;
      }
      points.push(point);
      last_p = new_p;
    }
    points.push(f(1.)?);
    Ok(points)
  }
  fn isoline(
    f: impl Fn(Pos) -> f64,
    seed_circle_radius: f64,
    segment_length: f64,
  ) -> Result<Self, ConvergenceFailure> {
    Self::parametric(
      |p: f64| {
        let angle = p * TAU;
        const EPSILON: f64 = 0.0001f64;
        let mut radius = seed_circle_radius;
        let cis = Pos::new(angle.cos(), angle.sin());
        let mut pos = cis * radius;
        let mut step_factor = 0.8;
        let mut attempts = 0;
        loop {
          attempts += 1;
          if attempts >= 1000 {
            return Err(ConvergenceFailure);
          }
          let d = f(pos);
          if d.abs() < EPSILON {
            break;
          }
          radius -= d * step_factor;
          step_factor *= 0.995;
          pos = cis * radius;
        }
        Ok(pos)
      },
      segment_length,
    )
  }
  fn filter_points(self, p: impl Fn(Pos) -> bool) -> Vec<Self> {
    let mut complete_paths = vec![];
    let mut current_path: Option<Vec<Pos>> = None;
    for pos in self.into_iter() {
      if p(pos) {
        if let Some(current_path) = &mut current_path {
          current_path.push(pos);
        } else {
          current_path = Some(vec![pos]);
        }
      } else {
        if let Some(current_path) = current_path.take() {
          complete_paths.push(current_path);
        }
      }
    }
    if let Some(current_path) = current_path {
      complete_paths.push(current_path);
    }
    complete_paths
  }
  fn split_into_segments(self, max_length: f64) -> Vec<Self> {
    let mut complete_paths = vec![];
    let mut current_path = vec![self[0]];
    let mut current_path_length = 0.;
    for pos in self.into_iter().skip(1) {
      let last_pos = *current_path.last().unwrap();
      let dist = last_pos.dist(pos);
      current_path_length += dist;
      if current_path_length > max_length {
        take(&mut current_path, |current_path| {
          complete_paths.push(current_path);
          vec![last_pos, pos]
        });
        current_path_length = dist;
      } else {
        current_path.push(pos);
      }
    }
    if current_path.len() > 1 {
      complete_paths.push(current_path);
    }
    complete_paths
  }
}
