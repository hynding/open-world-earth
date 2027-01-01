//! Makes a mod of a model or a map that was made for another program.
//!
//! An adapter reads the file, and [`ow_mod_maker`] makes the mod. A VRM becomes
//! a mod with somebody to play as, made light enough for the game.

use earth_codec_image::{ImageCodec, encode_texture};
use earth_import_maps::{CityModels, GltfFiles, MapTiles, TileSets};
use earth_import_points::PointClouds;
use earth_import_usd::UsdScenes;
use earth_models_gltf::{GltfModels, Picture, write_model};
use ow_mod_maker::{Making, make_mod};
use ow_mods::{MOST_FILE_BYTES, Mod};
use ow_port_import::{Around, ImportAsk, ImportPort, Imported, Origin, SourceError, SourceFiles};
use ow_port_models::{ModelData, ModelLimits};
use ow_port_render::{TextureData, TextureFormat};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// How much is taken in of a file: much more than a mod may hold, for it is cut
/// in parts and made lighter.
const TAKEN: ModelLimits = ModelLimits {
    max_vertices: 4_000_000,
    max_texture_size: 8_192,
    max_textures: 1_024,
    max_materials: 4_096,
    max_nodes: 100_000,
    blocks: None,
};
/// What the game lets somebody to play as have: corners, pictures, and bytes of
/// pictures where they are drawn.
const MOST_CORNERS_OF_ONE: usize = 80_000;
const MOST_PICTURES_OF_ONE: usize = 16;
const MOST_PICTURE_BYTES_OF_ONE: usize = 24 * 1024 * 1024;
/// How wide and high pictures are at most where nobody says, and the smallest
/// that they are made for a file to be short enough, in pixels.
const USUAL_PICTURE_SIZE: u32 = 512;
const LARGEST_PICTURE_SIZE: u32 = 1_024;
const SMALLEST_PICTURE_SIZE: u32 = 64;
/// The longest name of a mod that is made from that of a file, in characters.
const LONGEST_NAME: usize = 24;

/// What is wanted of a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Wish {
    /// What the mod is known by. Empty for a name made from that of the file.
    pub name: String,
    /// What players see. Empty for one made from the name.
    pub title: String,
    /// What it is made of, for it to break. Empty for what nothing breaks.
    pub made_of: String,
    /// The part of a map that is wanted: latitude and longitude in degrees, and
    /// how far round it in metres.
    pub around: Option<[f64; 3]>,
    /// Where it is put: latitude and longitude in degrees.
    pub at: Option<[f64; 2]>,
    /// How many degrees clockwise from north its front is turned, with `at`.
    pub facing_deg: f64,
    /// How many times its size it is made.
    pub scale: f64,
    /// How fine it is to be, in metres. 0 leaves it to the format.
    pub detail_m: f64,
    /// How wide and high pictures are at most, in pixels.
    pub picture_size: u32,
}

impl Default for Wish {
    fn default() -> Self {
        Self {
            name: String::new(),
            title: String::new(),
            made_of: String::new(),
            around: None,
            at: None,
            facing_deg: 0.0,
            scale: 1.0,
            detail_m: 0.0,
            picture_size: USUAL_PICTURE_SIZE,
        }
    }
}

/// A mod that was made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Made {
    /// What it is known by.
    pub name: String,
    /// The text of it.
    pub text: String,
    /// The files that lie beside it: their names and what is in them.
    pub files: Vec<(String, Vec<u8>)>,
    /// What there is to say of it.
    pub notes: Vec<String>,
}

/// The files of one folder and of those in it, and of no other.
struct Folder(PathBuf);

impl Folder {
    fn open(&self, name: &str) -> Result<File, SourceError> {
        let missing = || SourceError::NotThere(name.to_owned());
        let path = Path::new(name);
        let mut parts = path.components();
        if !parts.all(|part| matches!(part, Component::Normal(_))) {
            return Err(missing());
        }
        // A link in the folder may lead out of it as well.
        let path = self.0.join(path).canonicalize().map_err(|_| missing())?;
        let folder = self.0.canonicalize().map_err(|_| missing())?;
        if !path.starts_with(folder) || !path.is_file() {
            return Err(missing());
        }
        File::open(path).map_err(|error| SourceError::Failed(format!("{name}: {error}")))
    }
}

impl SourceFiles for Folder {
    fn size(&self, name: &str) -> Result<u64, SourceError> {
        let about = self.open(name)?.metadata();
        let about = about.map_err(|error| SourceError::Failed(format!("{name}: {error}")))?;
        Ok(about.len())
    }

    fn read(&self, name: &str, from: u64, most: usize) -> Result<Vec<u8>, SourceError> {
        let mut file = self.open(name)?;
        let mut bytes = Vec::new();
        file.seek(SeekFrom::Start(from))
            .and_then(|_| file.take(most as u64).read_to_end(&mut bytes))
            .map_err(|error| SourceError::Failed(format!("{name}: {error}")))?;
        Ok(bytes)
    }
}

/// The adapter for a file. Two formats end in `.json`, so that one is looked
/// into.
fn adapter(folder: &Folder, name: &str) -> Result<Box<dyn ImportPort>, String> {
    let models = || Arc::new(GltfModels::new(Arc::new(ImageCodec)));
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    let ending = ending.unwrap_or_default().to_lowercase();
    if ending == "json" {
        let text = folder.whole(name, CITY_BYTES);
        let text = text.map_err(|error| format!("{name}: {error}"))?;
        let is_city = text.windows(CITY.len()).any(|it| it == CITY);
        return Ok(if is_city {
            Box::new(CityModels)
        } else {
            Box::new(TileSets::new(models()))
        });
    }
    let all: [Box<dyn ImportPort>; 5] = [
        Box::new(GltfFiles::new(models())),
        Box::new(UsdScenes::new(Arc::new(ImageCodec))),
        Box::new(CityModels),
        Box::new(MapTiles),
        Box::new(PointClouds),
    ];
    let mut known = Vec::new();
    for port in all {
        for format in port.formats() {
            if format.extensions.contains(&ending) {
                return Ok(port);
            }
            known.push(format!(
                "{} (.{})",
                format.name,
                format.extensions.join(", .")
            ));
        }
    }
    Err(format!(
        "{name} is of no kind that is known here. These are: {}, 3D Tiles (.json)",
        known.join(", ")
    ))
}

/// What only a CityJSON file says of itself, and how long one may be, in bytes.
const CITY: &[u8] = b"\"CityJSON\"";
const CITY_BYTES: usize = 768 * 1024 * 1024;

/// A name for a mod out of that of a file.
fn named(file: &str) -> String {
    let stem = file.split('.').next().unwrap_or_default().to_lowercase();
    let plain = |it: char| {
        if it.is_ascii_alphanumeric() { it } else { '-' }
    };
    let name: String = stem.chars().map(plain).collect();
    let words: Vec<&str> = name.split('-').filter(|it| !it.is_empty()).collect();
    let name: String = words.join("-").chars().take(LONGEST_NAME).collect();
    match name.trim_end_matches('-') {
        "" => "imported".to_owned(),
        name => name.to_owned(),
    }
}

/// Writes a model as a file, with pictures up to a size.
fn written(model: &ModelData, picture_size: u32) -> Result<Vec<u8>, String> {
    let pictures = |picture: &TextureData| {
        let is_exact = picture.format == TextureFormat::Rgba8Linear;
        let (bytes, kind) =
            encode_texture(picture, picture_size, is_exact).map_err(|it| it.to_string())?;
        Ok(Picture { bytes, kind })
    };
    write_model(model, &pictures).map_err(|error| error.to_string())
}

/// Writes a model with pictures as large as its file has room for.
fn written_short(model: &ModelData, wish: &Wish) -> Result<Vec<u8>, String> {
    let most = wish
        .picture_size
        .clamp(SMALLEST_PICTURE_SIZE, LARGEST_PICTURE_SIZE);
    let mut size = most;
    loop {
        let bytes = written(model, size)?;
        if bytes.len() <= MOST_FILE_BYTES
            || size <= SMALLEST_PICTURE_SIZE
            || model.textures.is_empty()
        {
            return Ok(bytes);
        }
        size /= 2;
    }
}

/// How many bytes the pictures of a model take where they are drawn, with the
/// smaller copies of each, once none is larger than `most` pixels.
fn drawn_bytes(model: &ModelData, most: u32) -> usize {
    let sizes = model.textures.iter().map(|it| {
        let (mut width, mut height) = (it.width, it.height);
        while width.max(height) > most {
            (width, height) = ((width / 2).max(1), (height / 2).max(1));
        }
        width as usize * height as usize * 4 * 4 / 3
    });
    sizes.sum()
}

/// One line of text, without what would begin another.
fn on_a_line(words: &str, most: usize) -> String {
    let plain = words
        .chars()
        .map(|it| if it.is_control() { ' ' } else { it });
    let plain: String = plain.collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    words.join(" ").chars().take(most).collect()
}

/// Makes a mod with somebody to play as.
fn somebody(imported: Imported, name: String, wish: &Wish) -> Result<Made, String> {
    let Imported {
        model, mut notes, ..
    } = imported;
    let corners: usize = (model.nodes.iter().flat_map(|it| &it.primitives))
        .map(|it| it.mesh.positions.len())
        .sum();
    if corners > MOST_CORNERS_OF_ONE {
        return Err(format!(
            "they have {corners} corners, and somebody to play as may have \
             {MOST_CORNERS_OF_ONE}: make them simpler in the program they come from"
        ));
    }
    if model.textures.len() > MOST_PICTURES_OF_ONE {
        return Err(format!(
            "they have {} pictures, and somebody to play as may have {MOST_PICTURES_OF_ONE}: \
             put several on one in the program they come from",
            model.textures.len()
        ));
    }
    let mut wish = wish.clone();
    while wish.picture_size > SMALLEST_PICTURE_SIZE
        && drawn_bytes(&model, wish.picture_size) > MOST_PICTURE_BYTES_OF_ONE
    {
        wish.picture_size /= 2;
    }
    let file = written_short(&model, &wish)?;
    if file.len() > MOST_FILE_BYTES {
        return Err(format!(
            "they take {} KiB, and a file of a mod at most {}",
            file.len() / 1024,
            MOST_FILE_BYTES / 1024
        ));
    }
    let about = model.character.as_ref().map(|it| it.notes.clone());
    let about = about.unwrap_or_default();
    let title = match (wish.title.as_str(), about.title.as_str()) {
        ("", "") => name.replace('-', " "),
        ("", title) | (title, _) => title.to_owned(),
    };
    let mut text = format!(
        "# Somebody to play as, out of a VRM file. See docs/modding.md.\n\
         mod {name}\ntitle {}\n",
        on_a_line(&title, 48)
    );
    let authors = on_a_line(&about.authors.join(", "), 48);
    if !authors.is_empty() {
        let _ = writeln!(text, "by {authors}");
    }
    let _ = write!(
        text,
        "version 1.0\nfor 1\n\nfile {name}.vrm\ncharacter {name} {name}.vrm\n"
    );
    if !about.licence.is_empty() {
        notes.push(format!(
            "its maker's terms are at {}",
            on_a_line(&about.licence, 200)
        ));
    }
    if !about.for_everybody {
        notes.push("its maker says that not everybody may play as them".to_owned());
    }
    if !about.may_be_passed_on {
        notes.push(
            "its maker does not say that others may be given the file: keep the mod to yourself"
                .to_owned(),
        );
    }
    notes.push(format!(
        "{corners} corners, {} KiB",
        file.len().div_ceil(1024)
    ));
    let file_name = format!("{name}.vrm");
    let mut read = Mod::parse(&text).map_err(|error| format!("what was made is wrong: {error}"))?;
    read.bring([(file_name.clone(), file.clone().into())].into())
        .map_err(|error| format!("what was made is wrong: {error}"))?;
    Ok(Made {
        name,
        text,
        files: vec![(file_name, file)],
        notes,
    })
}

/// Makes a mod of a file.
pub fn import(file: &Path, wish: &Wish) -> Result<Made, String> {
    let folder = match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder.to_owned(),
        _ => PathBuf::from("."),
    };
    let name = file.file_name().and_then(|it| it.to_str());
    let name = name.ok_or_else(|| format!("{} is no file", file.display()))?;
    let folder = Folder(folder);
    let port = adapter(&folder, name)?;
    let ask = ImportAsk {
        limits: TAKEN,
        around: wish
            .around
            .map(|[latitude_deg, longitude_deg, within_m]| Around {
                latitude_deg,
                longitude_deg,
                within_m,
            }),
        detail_m: wish.detail_m,
    };
    let imported = port.import(&folder, name, &ask);
    let imported = imported.map_err(|error| format!("{name}: {error}"))?;
    let called = match wish.name.as_str() {
        "" => named(name),
        name => name.to_owned(),
    };
    if imported.model.character.is_some() && wish.at.is_none() {
        return somebody(imported, called, wish);
    }
    let making = Making {
        name: called.clone(),
        title: wish.title.clone(),
        at: wish.at.map(|[latitude_deg, longitude_deg]| Origin {
            latitude_deg,
            longitude_deg,
        }),
        facing_deg: wish.facing_deg,
        scale: wish.scale,
        made_of: wish.made_of.clone(),
    };
    let made = make_mod(imported, &making, &|model| written_short(model, wish))?;
    Ok(Made {
        name: called,
        text: made.text,
        files: (made.files.iter())
            .map(|(name, bytes)| (name.clone(), bytes.to_vec()))
            .collect(),
        notes: made.notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_port_models::ModelPort;

    const ROBOT: &[u8] = include_bytes!("../../../mods/tin-robot/robot.vrm");
    const BLOCK: &str = "#usda 1.0\n(\n    metersPerUnit = 1\n    upAxis = \"Y\"\n)\n\
                         def Cube \"Block\" (\n    prepend references = @../secret.usda@\n)\n\
                         {\n    double size = 4\n}\n";

    /// A folder of its own for a test, without what an earlier run left.
    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("earth-import-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_block_of_another_program_becomes_a_mod() {
        let folder = folder("block");
        let file = folder.join("My Block (2).usda");
        std::fs::write(&file, BLOCK).unwrap();
        let wish = Wish {
            at: Some([34.0, -118.5]),
            facing_deg: 90.0,
            made_of: "wood".to_owned(),
            ..Wish::default()
        };
        let made = import(&file, &wish).unwrap();
        assert_eq!(made.name, "my-block-2");
        assert!(
            made.text
                .contains("solid box 0.00 2.00 0.00 4.00 4.00 4.00"),
            "{}",
            made.text
        );
        assert!(made.text.contains("made-of wood"));
        assert!(made.text.contains(" 34.0000000 -118.5000000 "));
        // It asked for a file outside of its folder, and did not get it.
        assert!(
            made.notes.iter().any(|it| it.contains("1 solids")),
            "{:?}",
            made.notes
        );
        // Without a place it goes nowhere.
        assert!(
            import(&file, &Wish::default())
                .unwrap_err()
                .contains("where to put it")
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn somebody_becomes_a_mod_to_play_as() {
        let folder = folder("somebody");
        let file = folder.join("robot.vrm");
        std::fs::write(&file, ROBOT).unwrap();
        let made = import(&file, &Wish::default()).unwrap();
        assert!(
            made.text.contains("character robot robot.vrm"),
            "{}",
            made.text
        );
        assert!(
            made.text
                .contains("title Tin robot\nby the makers of the game\n")
        );
        let (name, bytes) = &made.files[0];
        assert_eq!(name, "robot.vrm");
        assert!(bytes.len() < ROBOT.len(), "its numbers are in fewer bytes");
        let models = GltfModels::new(Arc::new(ImageCodec));
        let model = models.decode(bytes, TAKEN).unwrap();
        assert!(model.character.is_some());
        // As a statue it is a thing like any other.
        let statue = Wish {
            at: Some([34.0, -118.5]),
            ..Wish::default()
        };
        let statue = import(&file, &statue).unwrap();
        assert!(statue.text.contains("place part-1 "));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nothing_outside_the_folder_is_read() {
        let folder = folder("outside");
        let inner = folder.join("inner");
        std::fs::create_dir_all(inner.join("deep")).unwrap();
        std::fs::write(folder.join("secret"), "x").unwrap();
        std::fs::write(inner.join("deep/there"), "abcd").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(folder.join("secret"), inner.join("link")).unwrap();
        let files = Folder(inner.clone());
        for name in [
            "../secret",
            "/etc/hostname",
            "link",
            "deep",
            "deep/../../secret",
            "",
        ] {
            assert!(files.size(name).is_err(), "{name}");
            assert!(files.read(name, 0, 9).is_err(), "{name}");
        }
        assert_eq!(files.size("deep/there").unwrap(), 4);
        assert_eq!(files.read("deep/there", 1, 2).unwrap(), b"bc");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_no_model_is_told_what_is() {
        let folder = folder("none");
        let file = folder.join("letter.txt");
        std::fs::write(&file, "Dear").unwrap();
        let problem = import(&file, &Wish::default()).unwrap_err();
        for kind in ["OpenUSD", "CityGML", "PMTiles", "3D Tiles", ".laz"] {
            assert!(problem.contains(kind), "{problem}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
