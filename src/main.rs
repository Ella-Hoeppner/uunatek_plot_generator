pub mod app;
pub mod geometry;
pub mod noise;
pub mod path;
pub mod plot;
pub mod render;

use app::Watercolor;
use hollow::sketch::Sketch;

fn main() {
  Watercolor::new().run();
}
