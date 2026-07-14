use crate::{geometry::Pos, path::Path};

pub const RAW_PAPER_DIMENSIONS: [f64; 2] = [145., 145.];
pub const PAPER_DIMENSIONS: [f64; 2] = [
  RAW_PAPER_DIMENSIONS[0]
    / RAW_PAPER_DIMENSIONS[0].min(RAW_PAPER_DIMENSIONS[1]),
  RAW_PAPER_DIMENSIONS[1]
    / RAW_PAPER_DIMENSIONS[0].min(RAW_PAPER_DIMENSIONS[1]),
];
pub const PLOTTER_AREA_DIMENSIONS: (f64, f64) = (420., 297.);

pub const PAPER_PAINT_Z: f64 = 12.;
pub const PAPER_OFFSET: [f64; 2] = [10., 35.];

pub const MAIN_PAINT_COORDS: [f64; 2] = [200., 30.];
pub const MAIN_PAINT_DOWN_Z: f64 = 10.;
pub const MAIN_PAINT_DOWN_DURATION: f64 = 0.25;

impl Pos {
  fn paper_space_to_plotter_space(self) -> Self {
    (((self / Pos::from(PAPER_DIMENSIONS)) + 1.) * 0.5)
      * Pos::from(RAW_PAPER_DIMENSIONS)
      + Pos::from(PAPER_OFFSET)
  }
}

// Builds a gcode string while tracking modal state (G0/G1 motion mode and
// feed rate), so G and F words are only emitted when they change.
// G90 (absolute positioning) is set once in the header and never repeated.
// Coordinates are rounded to 2 decimal places (~0.01mm, well within the
// machine's mechanical precision).
struct GCodeWriter {
  buf: String,
  motion: Option<u8>, // Some(0) = G0, Some(1) = G1, None = not yet set
  feed: Option<u32>,  // current feed rate, None = not yet set
}

impl GCodeWriter {
  fn new() -> Self {
    GCodeWriter {
      buf: "G21\nG90\n".to_string(),
      motion: None,
      feed: None,
    }
  }

  fn finish(self) -> String {
    self.buf
  }

  // Emit a controlled (G1) Z-axis move at the given feed rate.
  // Only emits "G1" and/or "F{feed}" if the modal state has changed.
  fn g1_z(&mut self, feed: u32, z: f64) {
    let mut line = String::new();
    if self.motion != Some(1) {
      line += "G1";
      self.motion = Some(1);
    }
    if self.feed != Some(feed) {
      if !line.is_empty() {
        line += " ";
      }
      line += &format!("F{feed}");
      self.feed = Some(feed);
    }
    if !line.is_empty() {
      line += " ";
    }
    line += &format!("Z{z:.2}");
    self.buf += &line;
    self.buf += "\n";
  }

  fn pen_up(&mut self) {
    self.g1_z(2000, 0.0);
  }

  fn pen_down(&mut self, z: f64) {
    self.g1_z(2000, z);
  }

  fn pause(&mut self, d: f64) {
    self.buf += &format!("G4 P{d}\n");
  }

  fn move_to(&mut self, x: f64, y: f64, fast: bool) {
    let mut line = String::new();
    if fast {
      // G0 uses the machine's rapid rate; GRBL ignores F for G0 moves.
      if self.motion != Some(0) {
        line += "G0";
        self.motion = Some(0);
      }
    } else {
      // G1 drawing move at F2500.
      const DRAW_FEED: u32 = 2500;
      if self.motion != Some(1) {
        line += "G1";
        self.motion = Some(1);
      }
      if self.feed != Some(DRAW_FEED) {
        if !line.is_empty() {
          line += " ";
        }
        line += &format!("F{DRAW_FEED}");
        self.feed = Some(DRAW_FEED);
      }
    }
    if !line.is_empty() {
      line += " ";
    }
    line += &format!("X{x:.2} Y{y:.2}");
    self.buf += &line;
    self.buf += "\n";
  }

  fn move_to_paper_pos(&mut self, pos: Pos, fast: bool) {
    let plotter_pos = pos.paper_space_to_plotter_space();
    self.move_to(plotter_pos.x, plotter_pos.y, fast);
  }

  fn dip_in_main_paint(&mut self) {
    self.pen_up();
    self.move_to(MAIN_PAINT_COORDS[0], MAIN_PAINT_COORDS[1], true);
    self.pen_down(MAIN_PAINT_DOWN_Z);
    self.pause(MAIN_PAINT_DOWN_DURATION);
    self.pen_up();
  }

  fn home(&mut self) {
    self.pen_up();
    self.move_to(0., 0., true);
  }

  fn stroke_paper_path(&mut self, path: Path) {
    let mut path = path.into_iter();
    if let Some(first_pos) = path.next() {
      self.move_to_paper_pos(first_pos, true);
      self.pen_down(PAPER_PAINT_Z);
      for pos in path {
        self.move_to_paper_pos(pos, false);
      }
    }
  }
}

pub fn paper_paths_to_watercolor_gcode(paths: Vec<Path>) -> String {
  let mut w = GCodeWriter::new();
  for path in paths {
    w.dip_in_main_paint();
    w.stroke_paper_path(path);
  }
  w.home();
  w.finish()
}

pub fn paper_outline_gcode() -> String {
  let mut w = GCodeWriter::new();
  for [x, y] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
    w.move_to_paper_pos(
      Pos::new(PAPER_DIMENSIONS[0] * x, PAPER_DIMENSIONS[1] * y),
      true,
    );
    w.pause(2.);
  }
  w.home();
  w.finish()
}
