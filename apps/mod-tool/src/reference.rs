//! Reference pages: every line, function, rule, item and model there is, as the
//! game's own tables have them. They are written anew whenever they are wanted
//! and kept nowhere, so they always fit the game they come from.

use earth_composition::mods::rules_in_force;
use ow_inventory::{BUILT_IN_ITEMS, Catalogue, Effect};
use ow_mods::{LINES, OTHER_BLOCKS, Permission, kit, may_be};
use ow_props::Prop;
use ow_runtime::play::{
    HAPPENINGS, HOST_FUNCTIONS, MOD_CALLED, MOD_FUNCTIONS, OF_SCENARIOS, permission_for,
};
use ow_session::PlayerActivity;
use ow_weather::WeatherKind;
use std::fmt::Write;

/// Words as they may stand in a table.
fn cell(words: &str) -> String {
    words.replace('|', "\\|")
}

/// A table with these headings.
fn table<const N: usize>(
    headings: [&str; N],
    rows: impl IntoIterator<Item = [String; N]>,
) -> String {
    let mut text = format!("| {} |\n|{}\n", headings.join(" | "), " --- |".repeat(N));
    for row in rows {
        // Writing to text does not fail.
        let _ = writeln!(text, "| {} |", row.map(|words| cell(&words)).join(" | "));
    }
    text
}

fn code(words: &str) -> String {
    format!("`{words}`")
}

/// A sentence of what is written in the code: with a capital and a full stop.
fn sentence(words: &str) -> String {
    let words = words.trim().trim_end_matches('.');
    let mut letters = words.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).chain(['.']).collect()
}

/// Every page: the name of its file, and what is in it.
pub(crate) fn pages() -> Vec<(&'static str, String)> {
    vec![
        ("index.md", index()),
        ("lines.md", lines()),
        ("scripts.md", scripts()),
        ("rules.md", rules()),
        ("items.md", items()),
        ("models.md", models()),
    ]
}

fn index() -> String {
    "# Reference for mods

Written by `earth-mod reference` from the game's own tables. The guide is
`docs/modding.md`.

- [Lines](lines.md): what a mod file may have in it
- [Scripts](scripts.md): what is called, and what may be called
- [Rules](rules.md): every rule, what it is and what a mod may make of it
- [Items](items.md): what the world has, and how each is written
- [Models](models.md): what is there to place without making it
"
    .to_owned()
}

fn lines() -> String {
    let mut text = "# Lines of a mod\n\nWords in lower case stand as they are, and in capitals is \
                    what goes there. What is in square brackets may be left out, and `a|b` is one \
                    of them. Lengths are in metres, places in degrees and colours from 0 to 1. A \
                    line that starts with `#` is a comment.\n"
        .to_owned();
    for group in LINES {
        let _ = write!(text, "\n## {}\n\n", group.title);
        if !group.block.is_empty() {
            let word = group.block.split(' ').next().unwrap_or_default();
            let _ = write!(text, "Between `{}` and `end {word}`.\n\n", group.block);
        }
        let rows = group.lines.iter();
        text.push_str(&table(
            ["Line", "What it says"],
            rows.map(|line| [code(line.form), sentence(line.says)]),
        ));
    }
    text.push_str("\n## Other blocks\n\n");
    let rows = OTHER_BLOCKS.iter();
    text.push_str(&table(
        ["Block", "What is in it"],
        rows.map(|(word, what)| [code(word), sentence(what)]),
    ));
    text
}

fn scripts() -> String {
    let mut text = "# Scripts of mods\n\nA script is in [Rhai](https://rhai.rs/book/), or a \
                    WebAssembly module in its text format.\n\n## What is called\n\nWhere the \
                    script has it. \"The player\" is the one it is called for.\n\n"
        .to_owned();
    let called = MOD_CALLED.iter();
    text.push_str(&table(
        ["Function", "When"],
        called.map(|(form, when)| [code(&format!("fn {form}")), sentence(when)]),
    ));
    text.push_str("\n`happened(what)` is called with one of these:\n\n");
    let what = HAPPENINGS.iter();
    text.push_str(&table(
        ["What", "When"],
        what.map(|(word, when)| [code(word), sentence(when)]),
    ));
    let listed = |words: Vec<&str>| {
        let all: Vec<String> = words.into_iter().map(code).collect();
        all.join(", ")
    };
    let doing = PlayerActivity::ALL.iter().map(|it| it.words()).collect();
    let weathers = WeatherKind::ALL.iter().map(|it| it.words()).collect();
    let _ = write!(
        text,
        "\n`activity()` gives one of {}.\n\n`weather()` gives, and `set_weather(words)` and the \
         `weather` line of an event take, one of {}.\n",
        listed(doing),
        listed(weathers)
    );
    let bare = |form: &str| form.split('(').next().unwrap_or_default().to_owned();
    let asks = [None].into_iter().chain(Permission::ALL.map(Some));
    for permission in asks {
        let _ = match permission {
            None => write!(text, "\n## What it may always call\n\n"),
            Some(it) => write!(
                text,
                "\n## With `may {}`\n\nIt may then {}.\n\n",
                it.word(),
                it.allows()
            ),
        };
        let all = HOST_FUNCTIONS.iter().chain(&MOD_FUNCTIONS);
        let these = all.filter(|(form, _)| {
            let name = bare(form);
            !OF_SCENARIOS.contains(&name.as_str()) && permission_for(&name) == permission
        });
        text.push_str(&table(
            ["Function", "What it does"],
            these.map(|(form, what)| [code(form), sentence(what)]),
        ));
    }
    text
}

fn rules() -> String {
    let rules = rules_in_force();
    let mut text =
        "# Rules\n\nEvery rule of the simulation with its value. A mod may also set each \
                    to 0. Those without a range are for whoever runs the world to set.\n"
            .to_owned();
    let mut family = "";
    for (name, value) in rules.iter() {
        let (of, _) = name.split_once('.').unwrap_or((name, ""));
        if of != family {
            family = of;
            let _ = write!(
                text,
                "\n## {family}\n\n{}",
                table(["Rule", "Value", "In a mod", "What it is"], [])
            );
        }
        let note = rules.note(name);
        // A model has its own ends, which a mod cannot go past either.
        let (least, most) = note
            .and_then(|note| note.range)
            .unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
        let range = may_be(name, value)
            .map(|(from, to)| format!("{} to {}", short(from.max(least)), short(to.min(most))));
        let about = note.map(|note| sentence(note.about)).unwrap_or_default();
        let row = [code(name), short(value), range.unwrap_or_default(), about];
        let _ = writeln!(text, "| {} |", row.map(|words| cell(&words)).join(" | "));
    }
    text
}

/// A number with at most four digits that tell something after the point.
fn short(number: f64) -> String {
    let digits = if number.abs() >= 1.0 || number == 0.0 {
        4.0
    } else {
        4.0 - number.abs().log10().floor()
    };
    let times = 10f64.powf(digits);
    format!("{}", (number * times).round() / times)
}

fn items() -> String {
    let mut text = "# Items\n\nWhat the world has. An item of a mod with one of these names takes \
                    its place.\n\n"
        .to_owned();
    let all = Catalogue::built_in();
    text.push_str(&table(
        ["Item", "Name", "Mass, kg", "Price, $", "Used up", "Sold by"],
        all.items().map(|item| {
            let is_gone = item.effect.is_used_up();
            [
                code(&item.id),
                item.name.clone(),
                short(item.mass_kg),
                format!("{}.{:02}", item.price_cents / 100, item.price_cents % 100),
                match item.effect {
                    Effect::None => String::new(),
                    _ => if is_gone { "yes" } else { "no" }.to_owned(),
                },
                item.sold_by.join(", "),
            ]
        }),
    ));
    let _ = write!(
        text,
        "\n## How each is written\n\nThe same lines stand in the `items` of a mod.\n\n```\n{}\n```\n",
        BUILT_IN_ITEMS.trim()
    );
    text
}

fn models() -> String {
    let mut text =
        "# Models\n\n## To place\n\n`place NAME MODEL ...` takes each of these without a \
                    model of yours, and \"Build a place\" in the game has them in this order.\n"
            .to_owned();
    for theme in kit() {
        let _ = write!(text, "\n### {}\n\n", theme.title);
        let all = theme.groups.iter();
        let rows = all.flat_map(|group| {
            let models = group.models.iter();
            models.map(|model| {
                [
                    code(model.word),
                    sentence(model.about),
                    group.title.to_owned(),
                ]
            })
        });
        text.push_str(&table(["Model", "What it is", "Group"], rows));
    }
    text.push_str(
        "\n## As a part\n\n`prop WORD ...` in a model and `look WORD ...` of an item take these, \
         each made in this size.\n\n",
    );
    text.push_str(&table(
        ["Model", "Width, m", "Height, m", "Length, m"],
        Prop::ALL.iter().map(|prop| {
            let size = prop.size_m();
            let [x, y, z] =
                [size.x, size.y, size.z].map(|it| short(f64::from((it * 1e4).round()) / 1e4));
            [code(prop.word()), x, y, z]
        }),
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str) -> String {
        let all = pages();
        all.into_iter().find(|(it, _)| *it == name).unwrap().1
    }

    #[test]
    fn nothing_is_left_out_of_the_pages() {
        let scripts = page("scripts.md");
        for (form, _) in HOST_FUNCTIONS.iter().chain(&MOD_FUNCTIONS) {
            let name = form.split('(').next().unwrap();
            let times = scripts.matches(&format!("| `{form}` |")).count();
            assert_eq!(times, usize::from(!OF_SCENARIOS.contains(&name)), "{form}");
        }
        let rules = page("rules.md");
        for (name, _) in rules_in_force().iter() {
            let row = rules
                .lines()
                .find(|line| line.contains(&format!("`{name}`")));
            let row = row.unwrap_or_else(|| panic!("{name} is not there"));
            assert!(!row.ends_with("|  |"), "nothing is said of {name}");
        }
        let items = page("items.md");
        assert!(
            Catalogue::built_in()
                .items()
                .all(|it| items.contains(&format!("| `{}` |", it.id)))
        );
        let models = page("models.md");
        assert!(
            Prop::ALL
                .iter()
                .all(|it| models.contains(&format!("| `{}` |", it.word())))
        );
        let index = page("index.md");
        for (name, text) in pages() {
            assert!(
                name == "index.md" || index.contains(&format!("({name})")),
                "{name}"
            );
            // Every row of a table has as many cells as its heading.
            let mut cells = 0;
            for line in text.lines() {
                let count = line.replace("\\|", "").matches('|').count();
                assert!(count == 0 || cells == 0 || count == cells, "{name}: {line}");
                cells = count;
            }
        }
    }

    #[test]
    fn numbers_are_short_and_still_right() {
        let all = [0.0, 30.0, 0.1 + 0.2, -0.000_012_345_67, 1e9].map(short);
        assert_eq!(all, ["0", "30", "0.3", "-0.000012346", "1000000000"]);
    }
}
