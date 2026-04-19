use std::f64::consts::TAU;
use std::ops::Add;
use std::ops::Div;
use std::ops::Mul;
use std::ops::Sub;

use quadtree::Point;
use quadtree::Vec2;
use rand::Rng;

#[repr(C)]
#[derive(Clone, Debug, Copy, Default)]
pub struct Pos {
  pub x: f64,
  pub y: f64,
}

pub fn mix(a: f64, b: f64, p: f64) -> f64 {
  a * (1. - p) + b * p
}

pub fn unmix(a: f64, b: f64, x: f64) -> f64 {
  (x - a) / (b - a)
}

impl Pos {
  pub const fn new(x: f64, y: f64) -> Self {
    Self { x, y }
  }
  pub fn rot(&self, angle: f64) -> Self {
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    Self {
      x: self.x * cos_a - self.y * sin_a,
      y: self.x * sin_a + self.y * cos_a,
    }
  }
  pub fn mag(&self) -> f64 {
    (self.x * self.x + self.y * self.y).sqrt()
  }
  pub fn normalize(&self) -> Self {
    let m = self.mag();
    (self.x / m, self.y / m).into()
  }
  pub fn dot(&self, other: Self) -> f64 {
    self.x * other.x + self.y * other.y
  }
  pub fn dist(&self, other: Self) -> f64 {
    (*self - other).mag()
  }
  pub fn random_dir(rng: &mut impl Rng) -> Self {
    let angle = rng.random::<f64>() * TAU;
    Pos::new(angle.cos(), angle.sin())
  }
  pub fn random_circle(rng: &mut impl Rng) -> Self {
    Self::random_dir(rng) * rng.random::<f64>().sqrt()
  }
  pub fn perpendicular(&self) -> Self {
    Self {
      x: -self.y,
      y: self.x,
    }
  }
}

pub fn closest_t_along_line_segment(
  pos: Pos,
  line_start: Pos,
  line_end: Pos,
) -> f64 {
  let line_vec = line_end - line_start;
  let point_vec = pos - line_start;

  let line_length_sq = line_vec.dot(line_vec);
  if line_length_sq == 0.0 {
    return 0.;
  }

  point_vec.dot(line_vec) / line_length_sq
}

pub fn closest_point_on_line_segment(
  pos: Pos,
  line_start: Pos,
  line_end: Pos,
) -> Pos {
  let line_vec = line_end - line_start;
  let point_vec = pos - line_start;

  let line_length_sq = line_vec.dot(line_vec);
  if line_length_sq == 0.0 {
    return line_start;
  }

  let t = (point_vec.dot(line_vec) / line_length_sq).clamp(0.0, 1.0);
  line_start + line_vec * t
}

impl From<(f64, f64)> for Pos {
  fn from((x, y): (f64, f64)) -> Self {
    Pos::new(x, y)
  }
}

impl From<[f64; 2]> for Pos {
  fn from([x, y]: [f64; 2]) -> Self {
    Pos::new(x, y)
  }
}

impl Point for Pos {
  fn point(&self) -> Vec2 {
    Vec2 {
      x: self.x as f32,
      y: self.y as f32,
    }
  }
}

impl Mul<f64> for Pos {
  type Output = Pos;

  fn mul(self, scalar: f64) -> Self::Output {
    Pos {
      x: self.x * scalar,
      y: self.y * scalar,
    }
  }
}

impl Mul<Pos> for Pos {
  type Output = Pos;

  fn mul(self, other: Pos) -> Self::Output {
    Pos {
      x: self.x * other.x,
      y: self.y * other.y,
    }
  }
}

impl Div<f64> for Pos {
  type Output = Pos;

  fn div(self, scalar: f64) -> Self::Output {
    Pos {
      x: self.x / scalar,
      y: self.y / scalar,
    }
  }
}

impl Div<Pos> for Pos {
  type Output = Pos;

  fn div(self, other: Pos) -> Self::Output {
    Pos {
      x: self.x / other.x,
      y: self.y / other.y,
    }
  }
}

impl Sub for Pos {
  type Output = Pos;

  fn sub(self, rhs: Self) -> Self::Output {
    Pos {
      x: self.x - rhs.x,
      y: self.y - rhs.y,
    }
  }
}

impl Add for Pos {
  type Output = Pos;

  fn add(self, rhs: Self) -> Self::Output {
    Pos {
      x: self.x + rhs.x,
      y: self.y + rhs.y,
    }
  }
}

impl Add<f64> for Pos {
  type Output = Pos;

  fn add(self, scalar: f64) -> Self::Output {
    Pos {
      x: self.x + scalar,
      y: self.y + scalar,
    }
  }
}

impl From<Pos> for (f64, f64) {
  fn from(pos: Pos) -> Self {
    (pos.x, pos.y)
  }
}
