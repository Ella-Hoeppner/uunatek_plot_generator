use bytemuck::{NoUninit, Zeroable};

use crate::geometry::Pos;

#[repr(C)]
#[derive(Clone, Copy, Debug, NoUninit, Default, Zeroable)]
pub struct Color {
  pub r: f32,
  pub g: f32,
  pub b: f32,
}
impl Color {
  pub fn gray(brightness: f32) -> Self {
    Self {
      r: brightness,
      g: brightness,
      b: brightness,
    }
  }
  pub fn white() -> Self {
    Self::gray(1.)
  }
  pub fn black() -> Self {
    Self::gray(0.)
  }
}

impl From<(f32, f32, f32)> for Color {
  fn from((r, g, b): (f32, f32, f32)) -> Self {
    Color { r, g, b }
  }
}

#[repr(C)]
#[derive(Clone, Debug, Copy, NoUninit, Default, Zeroable)]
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
