//! The client's command line.

use crate::script::{Stroke, parse_script};
use earth_composition::EarthOptions;

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Options {
    /// Save a frame here and close.
    pub(crate) capture_path: Option<String>,
    /// The frame to save, counted from the first drawn.
    pub(crate) frames: u32,
    /// Window width in logical pixels.
    pub(crate) width_px: u32,
    /// Window height in logical pixels.
    pub(crate) height_px: u32,
    /// The length of every frame of a capture, in seconds.
    pub(crate) frame_seconds: f64,
    /// Key presses to make by themselves, by frame.
    pub(crate) script: Vec<Stroke>,
    /// The folder the tileset is read from.
    pub(crate) tiles: String,
    /// Show the phase 0 test scene instead of the Earth.
    pub(crate) test_scene: bool,
    /// Where to look from, when, and how finely.
    pub(crate) earth: EarthOptions,
}

impl Options {
    /// How to call the program.
    pub(crate) const USAGE: &'static str = "\
usage: earth-client [options]
  --tiles FOLDER                             the tileset to draw (data/tiles)
  --capture FILE.png                         save a frame and close
  --frames N                                 the frame to save (300)
  --frame-seconds S                          how long each frame of a capture
                                             stands for (1/60)
  --script 'F:+KEY F:-KEY F:KEY ...'         press (+), let go (-) or tap keys
                                             on frame F: w a s d e v m space
                                             shift left right up down
  --size WIDTHxHEIGHT                        the window size (1280x720)
  --test-scene                               show the phase 0 test scene
and, each with -- in front:";
    /// The folder tiles are read from unless `--tiles` says otherwise: where
    /// the pipeline writes them.
    const DEFAULT_TILES: &'static str = "data/tiles";
    /// Frames drawn before a capture unless `--frames` says otherwise; long
    /// enough for shaders to compile and the terrain in view to load.
    const DEFAULT_CAPTURE_FRAMES: u32 = 300;
    /// The default window size in logical pixels.
    const DEFAULT_SIZE_PX: (u32, u32) = (1280, 720);

    /// Reads the options from the arguments after the program name.
    pub(crate) fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            capture_path: None,
            frames: Self::DEFAULT_CAPTURE_FRAMES,
            width_px: Self::DEFAULT_SIZE_PX.0,
            height_px: Self::DEFAULT_SIZE_PX.1,
            frame_seconds: 1.0 / earth_composition::TICK_RATE_HZ,
            script: Vec::new(),
            tiles: Self::DEFAULT_TILES.to_owned(),
            test_scene: false,
            earth: EarthOptions::default(),
        };
        let mut rest = arguments.iter();
        while let Some(argument) = rest.next() {
            let mut value = || {
                rest.next()
                    .ok_or_else(|| format!("{argument} needs a value"))
            };
            match argument.as_str() {
                "--capture" => options.capture_path = Some(value()?.clone()),
                "--frames" => {
                    let text = value()?;
                    options.frames = text
                        .parse()
                        .map_err(|_| format!("--frames: {text} is not a whole number"))?;
                }
                "--frame-seconds" => {
                    let text = value()?;
                    options.frame_seconds = text
                        .parse::<f64>()
                        .ok()
                        .filter(|seconds| (0.001..=1.0).contains(seconds))
                        .ok_or_else(|| {
                            format!("--frame-seconds: {text} is not between 0.001 and 1")
                        })?;
                }
                "--script" => {
                    options.script =
                        parse_script(value()?).map_err(|problem| format!("--script: {problem}"))?;
                }
                "--size" => {
                    let text = value()?;
                    let (width, height) = text
                        .split_once('x')
                        .and_then(|(width, height)| {
                            Some((width.parse().ok()?, height.parse().ok()?))
                        })
                        .filter(|(width, height)| *width > 0 && *height > 0)
                        .ok_or_else(|| format!("--size: {text} is not WIDTHxHEIGHT"))?;
                    options.width_px = width;
                    options.height_px = height;
                }
                "--tiles" => options.tiles = value()?.clone(),
                "--test-scene" => options.test_scene = true,
                other => {
                    let name = other
                        .strip_prefix("--")
                        .ok_or_else(|| format!("unknown option {other}"))?;
                    let text = if EarthOptions::is_switch(name) {
                        String::new()
                    } else {
                        value()?.clone()
                    };
                    options
                        .earth
                        .set(name, &text)
                        .map_err(|problem| format!("--{name}: {problem}"))?;
                }
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(list: &[&str]) -> Result<Options, String> {
        Options::parse(
            &list
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn defaults_open_a_window_without_capturing() {
        let options = parse(&[]).unwrap();
        assert_eq!(options.capture_path, None);
        assert_eq!((options.width_px, options.height_px), (1280, 720));
        assert_eq!(options.tiles, "data/tiles");
        assert!(!options.test_scene);
        assert_eq!(options.earth, EarthOptions::default());
    }

    #[test]
    fn earth_options_pass_through_by_name() {
        let options = parse(&[
            "--tiles",
            "/srv/tiles",
            "--view",
            "pier",
            "--quality",
            "high",
            "--tour",
            "--fixed-detail",
            "--time",
            "2024-09-04T23:00Z",
        ])
        .unwrap();
        assert_eq!(options.tiles, "/srv/tiles");
        assert!(options.earth.tour && !options.earth.adaptive_detail);
        assert!((options.earth.view.position.height_m - 350.0).abs() < 1e-9);
        assert!(parse(&["--view", "nowhere"]).is_err());
        assert!(parse(&["--quality"]).is_err());
        assert!(parse(&["stray"]).is_err());
    }

    #[test]
    fn capture_frames_and_size_are_read() {
        let options =
            parse(&["--capture", "a.png", "--frames", "30", "--size", "640x360"]).unwrap();
        assert_eq!(options.capture_path.as_deref(), Some("a.png"));
        assert_eq!(options.frames, 30);
        assert_eq!((options.width_px, options.height_px), (640, 360));
    }

    #[test]
    fn a_scripted_capture_of_play_is_read() {
        let options = parse(&[
            "--play",
            "beach",
            "--scenario",
            "tutorial-swimming",
            "--arcade",
            "--frame-seconds",
            "0.1",
            "--script",
            "200:+w 200:+shift",
        ])
        .unwrap();
        assert!(options.earth.play.is_some() && options.earth.arcade);
        assert_eq!(options.frame_seconds, 0.1);
        assert_eq!(options.script.len(), 2);
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(parse(&["--size", "640"]).is_err());
        assert!(parse(&["--frame-seconds", "0"]).is_err());
        assert!(parse(&["--script", "soon:+w"]).is_err());
        assert!(parse(&["--size", "0x10"]).is_err());
        assert!(parse(&["--frames"]).is_err());
        assert!(parse(&["--what"]).is_err());
    }
}
