use crate::{geometry::Pos, path::Path};

pub const RAW_PAPER_DIMENSIONS: [f64; 2] = [210., 130.];
pub const PAPER_DIMENSIONS: [f64; 2] = [
  RAW_PAPER_DIMENSIONS[0]
    / RAW_PAPER_DIMENSIONS[0].min(RAW_PAPER_DIMENSIONS[1]),
  RAW_PAPER_DIMENSIONS[1]
    / RAW_PAPER_DIMENSIONS[0].min(RAW_PAPER_DIMENSIONS[1]),
];
pub const PLOTTER_AREA_DIMENSIONS: (f64, f64) = (420., 297.);

pub const PAPER_PAINT_Z: f64 = 12.;
pub const PAPER_OFFSET: [f64; 2] = [10., 35.];

pub const MAIN_PAINT_COORDS: [f64; 2] = [360., 30.];
pub const MAIN_PAINT_DOWN_Z: f64 = 10.;
pub const MAIN_PAINT_DOWN_DURATION: f64 = 0.25;

impl Pos {
  fn paper_space_to_plotter_space(self) -> Self {
    (((self / Pos::from(PAPER_DIMENSIONS)) + 1.) * 0.5)
      * Pos::from(RAW_PAPER_DIMENSIONS)
      + Pos::from(PAPER_OFFSET)
  }
}

trait GCodeMethods {
  fn pen_up(&mut self) -> &mut Self;
  fn pen_down(&mut self, z: f64) -> &mut Self;
  fn pause(&mut self, d: f64) -> &mut Self;
  fn move_to(&mut self, x: f64, y: f64, fast: bool) -> &mut Self;
  fn move_to_paper_pos(&mut self, pos: Pos, fast: bool) -> &mut Self;
  fn dip_in_main_paint(&mut self) -> &mut Self;
  fn home(&mut self) -> &mut Self;
  fn stroke_paper_path(&mut self, path: Path) -> &mut Self;
}

impl GCodeMethods for String {
  fn pen_up(&mut self) -> &mut Self {
    *self += &format!("G1G90 Z0 F2000\n");
    self
  }
  fn pen_down(&mut self, z: f64) -> &mut Self {
    *self += &format!("G1G90 Z{z} F2000\n");
    self
  }
  fn pause(&mut self, z: f64) -> &mut Self {
    *self += &format!("G4 P{z}\n");
    self
  }
  fn move_to(&mut self, x: f64, y: f64, fast: bool) -> &mut Self {
    *self += &format!(
      "G{}G90 X{x} Y{y} F{}\n",
      if fast { 0 } else { 1 },
      if fast { 5000 } else { 2500 }
    );
    self
  }
  fn move_to_paper_pos(&mut self, pos: Pos, fast: bool) -> &mut Self {
    let plotter_pos = pos.paper_space_to_plotter_space();
    self.move_to(plotter_pos.x, plotter_pos.y, fast)
  }
  fn dip_in_main_paint(&mut self) -> &mut Self {
    self.pen_up();
    self.move_to(MAIN_PAINT_COORDS[0], MAIN_PAINT_COORDS[1], true);
    self.pen_down(MAIN_PAINT_DOWN_Z);
    self.pause(MAIN_PAINT_DOWN_DURATION);
    self.pen_up();
    self
  }
  fn home(&mut self) -> &mut Self {
    self.pen_up();
    self.move_to(0., 0., true);
    self
  }
  fn stroke_paper_path(&mut self, path: Path) -> &mut Self {
    let mut path = path.into_iter();
    if let Some(first_pos) = path.next() {
      self.move_to_paper_pos(first_pos, true);
      self.pen_down(PAPER_PAINT_Z);
      for pos in path {
        self.move_to_paper_pos(pos, false);
      }
    }
    self
  }
}

pub fn paper_paths_to_watercolor_gcode(paths: Vec<Path>) -> String {
  let mut gcode = "G21\nG90\nF12000\n".to_string();
  for path in paths {
    gcode.dip_in_main_paint();
    gcode.stroke_paper_path(path);
  }
  gcode.home();
  gcode
}

pub fn paper_outline_gcode() -> String {
  let mut gcode = "G21\nG90\nF12000\n".to_string();
  for [x, y] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
    gcode.move_to_paper_pos(
      Pos::new(PAPER_DIMENSIONS[0] * x, PAPER_DIMENSIONS[1] * y),
      true,
    );
    gcode.pause(2.);
  }
  gcode.home();
  gcode
}
