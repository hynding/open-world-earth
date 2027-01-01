//! The mod tool: begins a mod from a pattern, checks mods as the game would
//! use them, makes one file of a mod to pass on, and writes the reference pages.
//!
//! ```text
//! earth-mod new lemonade --kind stand
//! earth-mod check lemonade
//! earth-mod bundle lemonade
//! ```
//!
//! It is the game's own code that reads and judges the mods here, so what this
//! passes the game takes. `docs/modding.md` is the guide.

mod reference;
mod start;
mod work;

use earth_audio_kira::KiraAudio;
use earth_composition::mods::{SHIPPED, shipped_mod, tell_of_mods};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage:
  earth-mod new NAME [--kind KIND] [--title WORDS] [--by WORDS]
                [--at LATITUDE,LONGITUDE[,DEGREES]] [--out FOLDER]
      begin a mod: a folder NAME with NAME.mod in it, which works as it is and
      is there to be changed. The kinds are
        stand    a place to use, with an item and a script (if none is given)
        place    a model and somebody who sits there
        item     an item with a script
        rules    rules alone
        event    something that happens now and then, and a panel to choose from
        change   changes of another mod, and a model borrowed from it
      DEGREES is where its front looks, clockwise from north
  earth-mod check MOD...
      say what mods hold and what is wrong with them, alone and together. What
      they need is looked for among those that ship and beside them
  earth-mod show MOD
      the names of all it has, for a mod that changes it or needs it
  earth-mod bundle MOD [--out FILE]
      check it and make one file of it and the files it brings: NAME.zip
  earth-mod unpack FILE [--out FOLDER]
      the other way round
  earth-mod version MOD major|minor|patch|NUMBER
      raise its version, or set it
  earth-mod list
      the mods that ship with the game
  earth-mod reference [--out FOLDER]
      write pages on every line, function, rule, item and model there is
MOD is a mod file, a folder with one of its name, a bundle, or the name of a mod
that ships. The game takes the same after --mod.";

/// Where the reference pages go unless `--out` says otherwise.
const REFERENCE: &str = "target/reference";

fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

/// What follows a command: words, and options with a value each.
struct Given {
    words: Vec<String>,
    options: Vec<(String, String)>,
}

impl Given {
    fn read(arguments: &[String], known: &[&str]) -> Result<Self, String> {
        let (mut words, mut options) = (Vec::new(), Vec::new());
        let mut rest = arguments.iter();
        while let Some(word) = rest.next() {
            let Some(name) = word.strip_prefix("--") else {
                words.push(word.clone());
                continue;
            };
            if !known.contains(&name) {
                return Err(format!("unknown option {word}"));
            }
            let value = rest.next().ok_or_else(|| format!("{word} needs a value"))?;
            options.push((name.to_owned(), value.clone()));
        }
        Ok(Self { words, options })
    }

    /// The value of an option, the last one if it is given more than once.
    fn option(&self, name: &str) -> Option<&str> {
        let mut all = self.options.iter().rev();
        all.find(|(known, _)| known == name)
            .map(|(_, value)| value.as_str())
    }

    /// The one word there is to be.
    fn one(&self, what: &str) -> Result<&str, String> {
        match &self.words[..] {
            [word] => Ok(word),
            [] => Err(format!("{what} is missing")),
            _ => Err(format!("one {what} at a time")),
        }
    }
}

/// Does what the command line asks for. Gives what there is to say.
fn run(arguments: &[String]) -> Result<String, String> {
    let (command, rest) = arguments.split_first().ok_or("say what to do")?;
    match command.as_str() {
        "new" => {
            let given = Given::read(rest, &["kind", "title", "by", "at", "out"])?;
            let start =
                start::Start::read(given.one("the name of the mod")?, |name| given.option(name))?;
            let file = start.write(Path::new(given.option("out").unwrap_or(".")))?;
            let folder = file.parent().unwrap_or(Path::new("."));
            Ok(format!(
                "{} is begun. Change it as you like, and then\n  \
                 earth-mod check {folder}\n  \
                 earth-client --play {place} --mod {folder}\n  \
                 earth-mod bundle {folder}",
                file.display(),
                folder = folder.display(),
                place = start.beside(),
            ))
        }
        "check" => {
            let given = Given::read(rest, &[])?;
            if given.words.is_empty() {
                return Err("the mod to check is missing".to_owned());
            }
            let mut audio = KiraAudio::new();
            let (about, outcome) = tell_of_mods(&given.words, read, Some(&mut audio));
            say(&about);
            outcome.map(|()| String::new())
        }
        "show" => work::show(Given::read(rest, &[])?.one("the mod")?),
        "bundle" => {
            let given = Given::read(rest, &["out"])?;
            work::bundle(given.one("the mod")?, given.option("out"))
        }
        "unpack" => {
            let given = Given::read(rest, &["out"])?;
            work::unpack(
                given.one("the bundle")?,
                Path::new(given.option("out").unwrap_or(".")),
            )
        }
        "version" => match &Given::read(rest, &[])?.words[..] {
            [named, step] => work::raise(named, step),
            _ => Err("give a mod, and major, minor, patch or a number".to_owned()),
        },
        "list" => {
            let all = SHIPPED.iter().filter_map(|(name, _)| shipped_mod(name));
            let lines = all.map(|it| format!("{:<16}{}. {}", it.id, it.title, it.about));
            Ok(lines.collect::<Vec<_>>().join("\n"))
        }
        "reference" => {
            let given = Given::read(rest, &["out"])?;
            let folder = Path::new(given.option("out").unwrap_or(REFERENCE));
            for (name, text) in reference::pages() {
                work::write(&folder.join(name), text.as_bytes())?;
            }
            Ok(format!("The pages are in {}.", folder.display()))
        }
        "--help" | "-h" | "help" => Ok(USAGE.to_owned()),
        other => Err(format!(
            "there is no command {other}: earth-mod help tells what there is"
        )),
    }
}

fn say(words: &str) {
    // Nobody reads on where this cannot be written.
    let _ = writeln!(std::io::stdout(), "{words}");
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.is_empty() {
        say(USAGE);
        return ExitCode::FAILURE;
    }
    match run(&arguments) {
        Ok(words) => {
            if !words.is_empty() {
                say(&words);
            }
            ExitCode::SUCCESS
        }
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}
