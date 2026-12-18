//! The client's command line.

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Options {
    /// Save a frame here and close.
    pub(crate) capture_path: Option<String>,
    /// The frame to save, counted from the first drawn.
    pub(crate) frames: u32,
    /// Window width in logical pixels.
    pub(crate) width_px: u32,
    /// Window height in logical pixels.
    pub(crate) height_px: u32,
}

impl Options {
    /// How to call the program.
    pub(crate) const USAGE: &'static str =
        "usage: earth-client [--capture FILE.png] [--frames N] [--size WIDTHxHEIGHT]";
    /// Frames drawn before a capture unless `--frames` says otherwise; long
    /// enough for shaders to compile and the scene to settle.
    const DEFAULT_CAPTURE_FRAMES: u32 = 120;
    /// The default window size in logical pixels.
    const DEFAULT_SIZE_PX: (u32, u32) = (1280, 720);

    /// Reads the options from the arguments after the program name.
    pub(crate) fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            capture_path: None,
            frames: Self::DEFAULT_CAPTURE_FRAMES,
            width_px: Self::DEFAULT_SIZE_PX.0,
            height_px: Self::DEFAULT_SIZE_PX.1,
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
                other => return Err(format!("unknown option {other}")),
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
    fn bad_input_is_refused() {
        assert!(parse(&["--size", "640"]).is_err());
        assert!(parse(&["--size", "0x10"]).is_err());
        assert!(parse(&["--frames"]).is_err());
        assert!(parse(&["--what"]).is_err());
    }
}
