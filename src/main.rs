//! onekm: one square kilometre of procedural valley.

mod app;
mod atmosphere;
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
mod audio;
mod beasts;
mod build;
mod cache;
mod capture;
mod cliff;
mod gfx;
mod plan;
mod masonry;
mod seen;
mod shapes;
mod stats;
mod studio;
mod terrain;
#[cfg(test)]
mod tests;
mod flora;
mod history;
mod trace;
mod trees;
mod undergrowth;
mod ways;
mod util;
mod views;
mod world;

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "onekm", version, about = "One square kilometre of procedural Aveyron forest in early October")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    #[command(flatten)]
    view: ViewArgs,
}

#[derive(Args, Clone)]
pub struct ViewArgs {
    /// World seed
    #[arg(long, default_value_t = 1, global = true)]
    pub seed: u64,
    /// low, medium, high or ultra (default: high on a discrete GPU, low otherwise)
    #[arg(long, global = true)]
    pub quality: Option<String>,
    /// Local solar time, 0 to 24
    #[arg(long, default_value_t = 10.2, global = true)]
    pub hour: f32,
    /// Rain, 0 to 1
    #[arg(long, default_value_t = 0.0, global = true)]
    pub rain: f32,
    /// Water left on the ground by the last days, 0 to 1
    #[arg(long, default_value_t = 0.6, global = true)]
    pub damp: f32,
    /// Wind, 0 to 1
    #[arg(long, default_value_t = 0.35, global = true)]
    pub wind: f32,
    /// Output size of captures and bench, or window size
    #[arg(long, default_value = "1920x1080", global = true)]
    pub size: String,
}

#[derive(Subcommand)]
enum Cmd {
    /// Open a window (default)
    Run,
    /// Render one camera to a PNG, without a window
    Shot {
        /// Camera name, or `all`. See `onekm cams`
        #[arg(long, default_value = "aerial")]
        cam: String,
        /// Explicit camera instead: x,height above ground,z,yaw,pitch in metres and degrees
        #[arg(long, allow_hyphen_values = true)]
        at: Option<String>,
        /// File, or folder with `--cam all`
        #[arg(long, default_value = "out/shot.png")]
        out: PathBuf,
        /// Jittered frames accumulated in the still
        #[arg(long, default_value_t = 24)]
        frames: u32,
        /// Vertical field of view in degrees
        #[arg(long)]
        fov: Option<f32>,
        /// Print the GPU time of each pass
        #[arg(long)]
        profile: bool,
    },
    /// Off-screen render at maximum quality, in tiles, minutes per image
    Still {
        /// Camera names, `new` for the twelve of the forest and countryside, or `all`
        #[arg(long, default_value = "new")]
        cam: String,
        /// Explicit camera instead: x,height above ground,z,yaw,pitch in metres and degrees
        #[arg(long, allow_hyphen_values = true)]
        at: Option<String>,
        /// Random eye-level positions instead of cameras
        #[arg(long)]
        random: Option<u32>,
        /// What random positions stand for: `eye`, a walker looking ahead, `ground`, 35 cm up, or
        /// `mixed`, seven of the first for three of the second
        #[arg(long, default_value = "mixed")]
        series: String,
        /// Write the random positions to this file, unseen: nothing is printed or rendered
        #[arg(long)]
        hide: Option<PathBuf>,
        /// Render the positions of such a file that belong to `--seed`
        #[arg(long)]
        places: Option<PathBuf>,
        /// Changes the draw of random positions
        #[arg(long, default_value_t = 0)]
        draw: u64,
        /// Take an interrupted random series up again at this image
        #[arg(long, default_value_t = 0)]
        from: u32,
        /// Look at objects of the catalogue, by name or `all`, instead of cameras
        #[arg(long)]
        thing: Option<String>,
        /// Follow the two-kilometre loop, one image every so many metres: `step` or `step,from,to`
        #[arg(long)]
        walk: Option<String>,
        #[arg(long, default_value = "out/still")]
        out: PathBuf,
        /// Accumulated frames: noise falls with their square root
        #[arg(long, default_value_t = 48)]
        frames: u32,
        /// Vertical field of view in degrees
        #[arg(long)]
        fov: Option<f32>,
        /// Also list what each camera sees, object by object
        #[arg(long)]
        what: bool,
    },
    /// One element on plain ground, in the sun and in the shade, without the valley
    Studio {
        /// Elements separated by commas: wall_schist, wall_lime, cliff, stream, pond, floor, moss,
        /// row, tree:<species>[:<form>], trunk:<species>, branch:<species>
        what: String,
        #[arg(long, default_value = "out/studio")]
        out: PathBuf,
        #[arg(long, default_value_t = 8)]
        frames: u32,
        /// Only the views whose name contains this
        #[arg(long, default_value = "")]
        only: String,
    },
    /// The twelve frozen views that judge a change, whatever their seed
    Views {
        /// Names separated by commas, all by default
        #[arg(long, default_value = "")]
        only: String,
        #[arg(long, default_value = "out/views")]
        out: PathBuf,
        #[arg(long, default_value_t = 8)]
        frames: u32,
    },
    /// Random spots, camera 20 cm above the ground
    Probe {
        #[arg(long, default_value_t = 20)]
        count: u32,
        #[arg(long, default_value = "out/probe")]
        out: PathBuf,
        #[arg(long, default_value_t = 16)]
        frames: u32,
        /// Changes the draw of positions, not the world
        #[arg(long, default_value_t = 0)]
        draw: u64,
    },
    /// Fall from 600 m to 20 cm, in pairs of close frames, to catch popping
    Descent {
        #[arg(long, default_value_t = 32)]
        steps: u32,
        #[arg(long, default_value = "out/descent")]
        out: PathBuf,
        #[arg(long, default_value_t = 4)]
        frames: u32,
    },
    /// Fixed flight: average fps, 1% low, GPU passes, memory
    Bench {
        #[arg(long, default_value_t = 20.0)]
        seconds: f32,
    },
    /// Print the hash of all placement data
    Hash,
    /// Count species, plants, objects, paths and land use
    Stats,
    /// Walk the two-kilometre loop and measure which finds are really seen from the path
    Loop {
        /// Metres between two looks ahead, then from and to
        #[arg(long, default_value = "7")]
        step: String,
    },
    /// List the fixed cameras
    Cams,
    /// Plan view of the generated kilometre
    Map {
        #[arg(long, default_value = "out/map.png")]
        out: PathBuf,
    },
}

pub fn quality(name: Option<&str>, integrated: bool) -> Result<gfx::Quality> {
    let name = name.unwrap_or(if integrated { "low" } else { "high" });
    match gfx::PRESETS.iter().find(|q| q.name == name) {
        Some(q) => Ok(*q),
        None => bail!("unknown quality `{name}`: use low, medium, high, ultra or still"),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let v = cli.view;
    match cli.cmd.unwrap_or(Cmd::Run) {
        Cmd::Run => app::run(v),
        Cmd::Shot { cam, at, out, frames, fov, profile } => {
            capture::shot(&v, &cam, at.as_deref(), &out, frames, fov, profile, false)
        }
        Cmd::Still { thing: Some(n), out, frames, .. } => capture::things(&v, &n, &out, frames),
        Cmd::Still { walk: Some(n), out, frames, .. } => capture::walk(&v, &n, &out, frames),
        Cmd::Still { places: Some(f), out, frames, .. } => capture::places(&v, &f, &out, frames),
        Cmd::Still { random: Some(n), draw, series, hide: Some(f), .. } => capture::hide(&v, n, &series, draw, &f),
        Cmd::Still { cam, at, random: None, out, frames, fov, what, .. } => {
            let v = ViewArgs { quality: v.quality.or(Some("still".into())), ..v };
            capture::shot(&v, &cam, at.as_deref(), &out, frames, fov, false, what)
        }
        Cmd::Still { random: Some(n), draw, from, series, out, frames, .. } => {
            capture::random(&v, n, from, &out, frames, draw, &series)
        }
        Cmd::Studio { what, out, frames, only } => capture::studio(&v, &what, &only, &out, frames),
        Cmd::Views { only, out, frames } => capture::views(&v, &only, &out, frames),
        Cmd::Probe { count, out, frames, draw } => capture::probe(&v, count, &out, frames, draw),
        Cmd::Descent { steps, out, frames } => capture::descent(&v, steps, &out, frames),
        Cmd::Bench { seconds } => capture::bench(&v, seconds),
        Cmd::Hash => {
            println!("{}", world::World::generate(v.seed, &trees::grow_library()).hash);
            Ok(())
        }
        Cmd::Loop { step } => capture::loop_seen(&v, &step),
        Cmd::Stats => {
            stats::print(&world::World::open(v.seed, &trees::grow_library()));
            Ok(())
        }
        Cmd::Cams => {
            let w = world::World::open(v.seed, &trees::grow_library());
            for (n, c) in capture::cameras(&w) {
                println!("{n:<12} --at {}", capture::at(&w, &c));
            }
            Ok(())
        }
        Cmd::Map { out } => capture::map(&world::World::open(v.seed, &trees::grow_library()), &out),
    }
}
