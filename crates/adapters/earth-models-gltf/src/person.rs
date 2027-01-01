//! Who is in a VRM file: which node is which bone, and what its maker allows.
//!
//! There are two kinds. The first, VRM 0.x, calls its part of the file `VRM`
//! and has people look along -Z. The second, VRM 1.0, calls it `VRMC_vrm` and
//! has them look along +Z.

use crate::malformed;
use gltf::json::Value;
use ow_port_models::{CharacterNotes, HumanBone, ModelCharacter, ModelError};
use std::collections::BTreeMap;

/// The longest word of a file that is kept, in characters.
const LONGEST_WORD: usize = 200;
/// The most makers that are kept.
const MOST_AUTHORS: usize = 16;

/// The words of a file under a name, without what does not show.
fn words(from: &Value, name: &str) -> String {
    plain(from.get(name).and_then(Value::as_str).unwrap_or_default())
}

fn plain(word: &str) -> String {
    let shown = word.chars().filter(|it| !it.is_control());
    shown
        .take(LONGEST_WORD)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Whether one of the licences that the first kind names lets a file be passed
/// on as it is.
fn lets_it_be_passed_on(licence: &str) -> bool {
    licence == "CC0" || licence.starts_with("CC_BY")
}

/// Who a file shows, if anybody. `nodes` says where each node of the file is
/// in the model.
pub(crate) fn person(
    extensions: impl Fn(&str) -> Option<Value>,
    nodes: &BTreeMap<usize, usize>,
) -> Result<Option<ModelCharacter>, ModelError> {
    let (about, is_first_kind) = match (extensions("VRMC_vrm"), extensions("VRM")) {
        (Some(about), _) => (about, false),
        (None, Some(about)) => (about, true),
        (None, None) => return Ok(None),
    };
    let listed = about.get("humanoid").and_then(|it| it.get("humanBones"));
    let listed: Vec<(&str, &Value)> = match listed {
        Some(Value::Array(bones)) => bones
            .iter()
            .filter_map(|bone| Some((bone.get("bone")?.as_str()?, bone)))
            .collect(),
        Some(Value::Object(bones)) => bones.iter().map(|(name, it)| (name.as_str(), it)).collect(),
        _ => Vec::new(),
    };
    let mut bones = BTreeMap::new();
    for (word, bone) in listed {
        let Some(name) = HumanBone::of(word) else {
            // Fingers, eyes and a jaw, which stay as they are.
            continue;
        };
        let node = bone.get("node").and_then(Value::as_u64);
        let node = node.and_then(|it| nodes.get(&usize::try_from(it).ok()?));
        let node = *node.ok_or_else(|| malformed(&format!("its {word} is nowhere")))?;
        if bones.insert(name, node).is_some() {
            return Err(malformed(&format!("it has its {word} twice")));
        }
    }
    let mut needed = HumanBone::ALL.iter().filter(|bone| bone.is_needed());
    if let Some(bone) = needed.find(|bone| !bones.contains_key(bone)) {
        return Err(malformed(&format!("it has no {}", bone.word())));
    }

    let nothing = Value::Null;
    let meta = about.get("meta").unwrap_or(&nothing);
    let notes = if is_first_kind {
        let licence = words(meta, "licenseName");
        let address = words(meta, "otherLicenseUrl");
        let author = words(meta, "author");
        CharacterNotes {
            title: words(meta, "title"),
            authors: (!author.is_empty()).then_some(author).into_iter().collect(),
            for_everybody: words(meta, "allowedUserName") == "Everyone",
            may_be_passed_on: lets_it_be_passed_on(&licence),
            licence: if address.is_empty() { licence } else { address },
        }
    } else {
        let authors = meta.get("authors").and_then(Value::as_array);
        CharacterNotes {
            title: words(meta, "name"),
            authors: (authors.into_iter().flatten())
                .filter_map(Value::as_str)
                .map(plain)
                .filter(|author| !author.is_empty())
                .take(MOST_AUTHORS)
                .collect(),
            licence: words(meta, "licenseUrl"),
            for_everybody: words(meta, "avatarPermission") == "everyone",
            may_be_passed_on: meta.get("allowRedistribution") == Some(&Value::Bool(true)),
        }
    };
    Ok(Some(ModelCharacter {
        bones: bones.into_iter().collect(),
        looks_along_minus_z: is_first_kind,
        notes,
    }))
}
