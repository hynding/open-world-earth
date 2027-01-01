//! Lists of what players are and did, the banned, the moderators, the challenges
//! they share and the places they put up, what they told of
//! each other and where nobody can be harmed, kept in files from one run to the next.

use earth_composition::{BanList, ChallengeList, ModeratorList, PlaceList, ReportList, SafePlaces};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// A list that can be kept in a file.
pub(crate) trait KeptList: Clone + Default + PartialEq {
    /// What the list is of, for messages.
    const WHAT: &'static str;

    /// Reads a list, or says what is wrong with it.
    fn read(text: &str) -> Result<Self, String>;

    /// The list as text.
    fn written(&self) -> String;
}

impl KeptList for BanList {
    const WHAT: &'static str = "bans";

    fn read(text: &str) -> Result<Self, String> {
        Self::parse(text).map_err(|error| error.to_string())
    }

    fn written(&self) -> String {
        self.to_text()
    }
}

impl KeptList for ModeratorList {
    const WHAT: &'static str = "moderators";

    fn read(text: &str) -> Result<Self, String> {
        Self::parse(text).map_err(|error| error.to_string())
    }

    fn written(&self) -> String {
        self.to_text()
    }
}

/// The file a server keeps a list in, and what it holds.
#[derive(Debug)]
pub(crate) struct Kept<L> {
    file: PathBuf,
    written: L,
}

impl KeptList for ChallengeList {
    const WHAT: &'static str = "challenges";

    fn read(text: &str) -> Result<Self, String> {
        Self::parse(text).map_err(|error| error.to_string())
    }

    fn written(&self) -> String {
        self.to_text()
    }
}

impl KeptList for PlaceList {
    const WHAT: &'static str = "places";

    fn read(text: &str) -> Result<Self, String> {
        Self::parse(text).map_err(|error| error.to_string())
    }

    fn written(&self) -> String {
        self.to_text()
    }
}

impl KeptList for ReportList {
    const WHAT: &'static str = "reports";

    fn read(text: &str) -> Result<Self, String> {
        Self::parse(text).map_err(|error| error.to_string())
    }

    fn written(&self) -> String {
        self.to_text()
    }
}

impl KeptList for SafePlaces {
    const WHAT: &'static str = "safe places";

    fn read(text: &str) -> Result<Self, String> {
        Self::parse(text).map_err(|error| error.to_string())
    }

    fn written(&self) -> String {
        self.to_text()
    }
}

impl<L: KeptList> Kept<L> {
    /// Reads the list in a file; a file that is not there yet is an empty
    /// list. One that does not read is an error, so that a server never
    /// starts with its door open by mistake.
    pub(crate) fn open(file: &Path) -> Result<Self, String> {
        let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", file.display());
        let written = match std::fs::read_to_string(file) {
            Ok(text) => L::read(&text).map_err(|error| problem(&error))?,
            Err(error) if error.kind() == ErrorKind::NotFound => L::default(),
            Err(error) => return Err(problem(&error)),
        };
        Ok(Self {
            file: file.to_owned(),
            written,
        })
    }

    /// The list as the file has it.
    pub(crate) fn list(&self) -> &L {
        &self.written
    }

    /// Writes the list if it is not what the file has. It is written
    /// beside the file and moved into its place, so that a server stopped
    /// half way leaves the old list whole. A list that could not be
    /// written is told of once, and tried again when it next changes.
    pub(crate) fn keep(&mut self, now: &L) -> Result<(), String> {
        if *now == self.written {
            return Ok(());
        }
        self.written = now.clone();
        let mut partial = self.file.clone().into_os_string();
        partial.push(".partial");
        std::fs::write(&partial, now.written())
            .and_then(|()| std::fs::rename(&partial, &self.file))
            .map_err(|error| {
                format!(
                    "{}: the {} were not kept: {error}",
                    self.file.display(),
                    L::WHAT
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for one test.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("earth-bans-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_ban_is_there_when_the_file_is_opened_again() {
        let folder = folder("again");
        let file = folder.join("bans.txt");
        let mut kept = Kept::<BanList>::open(&file).unwrap();
        assert!(kept.list().is_empty());
        let list = BanList::parse("beef Bo\n- Cy\n").unwrap();
        kept.keep(&list).unwrap();
        assert_eq!(Kept::<BanList>::open(&file).unwrap().list(), &list);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn moderators_are_kept_the_same_way() {
        let folder = folder("moderators");
        let file = folder.join("moderators.txt");
        let mut kept = Kept::<ModeratorList>::open(&file).unwrap();
        let mut list = ModeratorList::default();
        list.appoint(0xbeef, "Bo");
        kept.keep(&list).unwrap();
        assert!(
            Kept::<ModeratorList>::open(&file)
                .unwrap()
                .list()
                .holds(0xbeef)
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn shared_challenges_are_kept_the_same_way() {
        let folder = folder("challenges");
        let file = folder.join("challenges.txt");
        let list = ChallengeList::default();
        let mut kept = Kept::<ChallengeList>::open(&file).unwrap();
        kept.keep(&list).unwrap();
        // Nothing has changed, so there is nothing to write.
        assert!(!file.exists());
        std::fs::write(&file, list.written()).unwrap();
        assert_eq!(Kept::<ChallengeList>::open(&file).unwrap().list(), &list);
        std::fs::write(&file, "something else\n").unwrap();
        assert!(Kept::<ChallengeList>::open(&file).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn places_are_kept_the_same_way() {
        let folder = folder("places");
        let file = folder.join("places.txt");
        let text = "place up 1 48879 Bo\nmod yard\ntitle Yard\nversion 1.0.0\nfor 1\n\
                    place shed-1 house 34.01 -118.5 90\nend place up\n";
        let list = PlaceList::parse(text).unwrap();
        let mut kept = Kept::<PlaceList>::open(&file).unwrap();
        kept.keep(&list).unwrap();
        let again = Kept::<PlaceList>::open(&file).unwrap();
        assert_eq!(again.list().iter().count(), 1);
        assert_eq!(again.list().to_text(), list.to_text());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_does_not_read_is_an_error_and_is_left_alone() {
        let folder = folder("broken");
        let file = folder.join("bans.txt");
        std::fs::write(&file, "not a ban list\n").unwrap();
        let problem = Kept::<BanList>::open(&file).unwrap_err();
        assert!(problem.contains("line 1"), "{problem}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not a ban list\n");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
