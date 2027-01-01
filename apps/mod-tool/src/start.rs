//! New mods, each from a pattern that works as it is.

use crate::work::write;
use ow_mods::{LONGEST_TITLE, Mod, fit_to_show};
use std::path::{Path, PathBuf};

/// The kinds of pattern, with their text. In capitals between two `@` is what
/// [`Start`] puts there.
const PATTERNS: [(&str, &str); 6] = [
    ("stand", include_str!("../templates/stand.mod")),
    ("place", include_str!("../templates/place.mod")),
    ("item", include_str!("../templates/item.mod")),
    ("rules", include_str!("../templates/rules.mod")),
    ("event", include_str!("../templates/event.mod")),
    ("change", include_str!("../templates/change.mod")),
];

/// Where a new mod puts its things unless it is told: on the sand beside the
/// skate plaza that ships. Latitude and longitude in degrees, and where the
/// front looks, in degrees clockwise from north.
const SPOT: (f64, f64, f64) = (34.01077, -118.49796, 135.0);
/// How far before the front of its things a player begins, in degrees of
/// latitude: about 8 m.
const BEFORE_DEG: f64 = 0.000_07;

/// What a new mod is to be.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Start {
    name: String,
    title: String,
    by: String,
    pattern: &'static str,
    at: (f64, f64, f64),
}

/// A name as a title: words instead of hyphens, and the first letter large.
fn as_title(name: &str) -> String {
    let words = name.replace('-', " ");
    let mut letters = words.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

/// A place as `LATITUDE,LONGITUDE` with degrees from north after it or not.
fn place(text: &str) -> Result<(f64, f64, f64), String> {
    let numbers: Option<Vec<f64>> = text
        .split(',')
        .map(|word| word.trim().parse().ok().filter(|it: &f64| it.is_finite()))
        .collect();
    match numbers.as_deref() {
        Some(&[latitude, longitude]) => Ok((latitude, longitude, SPOT.2)),
        Some(&[latitude, longitude, degrees]) => Ok((latitude, longitude, degrees)),
        _ => Err(format!(
            "--at is LATITUDE,LONGITUDE or LATITUDE,LONGITUDE,DEGREES, not {text:?}"
        )),
    }
}

impl Start {
    /// Reads what somebody asked for: the name, and what `option` gives for
    /// `kind`, `title`, `by` and `at`.
    pub(crate) fn read<'a>(
        name: &str,
        option: impl Fn(&str) -> Option<&'a str>,
    ) -> Result<Self, String> {
        let title = option("title").map_or_else(|| as_title(name), str::to_owned);
        if !fit_to_show(name, &title) {
            return Err(format!(
                "a mod is called by lower-case letters, digits and hyphens, and its title has at \
                 most {LONGEST_TITLE} letters: not {name:?}, {title:?}"
            ));
        }
        let kind = option("kind").unwrap_or("stand");
        let pattern = PATTERNS.iter().find(|(known, _)| *known == kind);
        let (_, pattern) = pattern.ok_or_else(|| {
            let kinds: Vec<&str> = PATTERNS.iter().map(|(kind, _)| *kind).collect();
            format!("a kind is {}, not {kind:?}", kinds.join(", "))
        })?;
        Ok(Self {
            name: name.to_owned(),
            title,
            by: option("by").unwrap_or("somebody").to_owned(),
            pattern,
            at: option("at").map_or(Ok(SPOT), place)?,
        })
    }

    /// The text of the mod.
    pub(crate) fn text(&self) -> String {
        let (latitude, longitude, degrees) = self.at;
        self.pattern
            .replace("@NAME@", &self.name)
            .replace("@TITLE@", &self.title)
            .replace("@BY@", &self.by)
            .replace("@LAT@", &latitude.to_string())
            .replace("@LON@", &longitude.to_string())
            .replace("@DEG@", &degrees.to_string())
    }

    /// Writes it into a folder of its own in `folder`, unless there is one
    /// already. Gives the path of the file.
    pub(crate) fn write(&self, folder: &Path) -> Result<PathBuf, String> {
        let text = self.text();
        // A title or a maker may have what no line of a mod can.
        Mod::parse(&text).map_err(|error| error.to_string())?;
        let file = folder.join(&self.name).join(format!("{}.mod", self.name));
        if file.exists() {
            return Err(format!("{} is there already", file.display()));
        }
        write(&file, text.as_bytes())?;
        Ok(file)
    }

    /// Where to start a game to have it before one, as `--play` takes it.
    pub(crate) fn beside(&self) -> String {
        let (latitude, longitude, degrees) = self.at;
        let (sin, cos) = degrees.to_radians().sin_cos();
        let wide = latitude.to_radians().cos().max(0.01);
        format!(
            "{:.6},{:.6},{}",
            latitude + cos * BEFORE_DEG,
            longitude + sin * BEFORE_DEG / wide,
            (degrees + 180.0).rem_euclid(360.0)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use earth_composition::mods::tell_of_mods;

    fn none(_: &str) -> Option<&'static str> {
        None
    }

    #[test]
    fn a_mod_of_every_kind_works_as_it_is_begun() {
        for (kind, _) in PATTERNS {
            let option = |name: &str| (name == "kind").then_some(kind);
            let start = Start::read("corner-shop", option).unwrap();
            let text = start.text();
            assert!(!text.contains('@'), "{text}");
            assert!(text.contains("title Corner shop\nby somebody\n"), "{text}");
            let named = ["there/corner-shop".to_owned()];
            let read = |path: &Path| match path.to_str() {
                Some("there/corner-shop/corner-shop.mod") => Ok(text.clone().into_bytes()),
                _ => Err(std::io::ErrorKind::NotFound.into()),
            };
            let (about, outcome) = tell_of_mods(&named, read, None);
            assert_eq!(outcome, Ok(()), "{kind}: {about}");
        }
    }

    #[test]
    fn what_cannot_be_is_said() {
        assert!(Start::read("Corner Shop", none).is_err());
        assert!(Start::read("a", |name| (name == "kind").then_some("car")).is_err());
        assert!(Start::read("a", |name| (name == "at").then_some("34")).is_err());
        let start = Start::read("a", |name| (name == "at").then_some("34,-118,90")).unwrap();
        assert_eq!(start.at, (34.0, -118.0, 90.0));
        // Before its front, which looks east, and with the eyes on it.
        assert_eq!(start.beside(), "34.000000,-117.999916,270");
    }
}
