use crate::{path::Path, render::Color};

#[derive(Debug, Clone, Copy)]
pub struct Brush {
  pub color: Color,
  pub width: f64,
}

impl Brush {
  pub fn thick() -> Self {
    Self {
      color: Color::black(),
      width: 0.01175,
    }
  }
  pub fn thin() -> Self {
    Self {
      color: Color::black(),
      width: 0.0045,
    }
  }
  pub fn with_color<C: Into<Color>>(mut self, color: C) -> Self {
    self.color = color.into();
    self
  }
}

pub struct PlotLayer {
  pub paths: Vec<Path>,
  pub brush: Brush,
}
