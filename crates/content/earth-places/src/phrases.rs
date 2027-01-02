//! What the missions, the challenges, the guides and the places say in other languages.

use ow_runtime::Language;

/// The phrases in Spanish.
const SPANISH: &str = include_str!("phrases/es.phrases");
/// The phrases in Arabic.
const ARABIC: &str = include_str!("phrases/ar.phrases");

/// The phrases to add to the game's own books, by language.
pub const PHRASES: [(Language, &str); 2] =
    [(Language::Spanish, SPANISH), (Language::Arabic, ARABIC)];

#[cfg(test)]
mod tests {
    use super::*;
    use ow_runtime::Phrasebooks;
    use std::collections::BTreeSet;

    fn books() -> Phrasebooks {
        let add = |books: Phrasebooks, (language, phrases)| books.with(language, phrases);
        PHRASES.into_iter().fold(Phrasebooks::default(), add)
    }

    fn phrases(book: &str) -> impl Iterator<Item = (&str, &str)> {
        let lines = book.lines();
        lines
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.split_once(" = ").expect(line))
    }

    #[test]
    fn every_phrase_is_there_once_in_every_book_and_can_be_reached() {
        let books = books();
        let mut before: Option<BTreeSet<&str>> = None;
        for (language, book) in PHRASES {
            let mut seen = BTreeSet::new();
            for (phrase, said) in phrases(book) {
                assert!(seen.insert(phrase), "twice: {phrase}");
                assert_eq!(books.line(language, phrase), said);
                // Alone, the game's own book leaves it in English or puts only a part of it.
                assert_ne!(
                    language.line(phrase),
                    said,
                    "the game's own book has it too"
                );
            }
            assert!(before.is_none_or(|before| before == seen), "{language:?}");
            before = Some(seen);
        }
    }

    #[test]
    fn what_guides_and_books_tell_is_in_every_book() {
        let (books, lore) = (books(), crate::lore::lore());
        let asked = lore.questions.iter().flat_map(|it| [&it.asks, &it.fact]);
        for line in lore.guide_lines.iter().chain(asked) {
            for (language, _) in PHRASES {
                assert_ne!(&books.line(language, line), line, "{language:?}");
            }
        }
    }

    #[test]
    fn every_word_of_a_mission_is_in_every_book() {
        let books = books();
        let practice = ("practice", crate::scenarios::PRACTICE);
        for (name, text) in crate::missions::MISSIONS.into_iter().chain([practice]) {
            let words = text.lines().filter_map(|line| {
                let plain = ["title ", "hail ", "say ", "answer ", "do tell "];
                let plain = plain.iter().find_map(|word| line.strip_prefix(word));
                // What somebody writes comes after who it is.
                let written = line.strip_prefix("do message ");
                let plain = plain.or(written.and_then(|it| Some(it.split_once(' ')?.1)));
                // People keep their names.
                let named = line.split_once(" | ").map(|(_, words)| words);
                let named = named.filter(|_| !line.starts_with("cast "));
                let told = plain.or(named)?;
                // What lies about is told of in the words that say how to pick it up.
                let is_thing = line.starts_with("thing ");
                let before = if is_thing { "Press E to pick up " } else { "" };
                Some((told, format!("{before}{told}")))
            });
            for (told, words) in words {
                for (language, _) in PHRASES {
                    let said = books.line(language, &words);
                    assert!(!said.contains(told), "{name}, {language:?}: {said}");
                }
            }
        }
    }

    #[test]
    fn missions_and_outings_are_told_in_spanish() {
        let books = books();
        for (text, said) in [
            ("8 Jobs", "8 Encargos"),
            ("Wait. Do you smell that?", "Espera. ¿Hueles eso?"),
            (
                "Rosa Delmar: You there! Have you got good eyes?",
                "Rosa Delmar: ¡Eh, tú! ¿Tienes buena vista?",
            ),
            (
                "2 Here it is. Keep your money.",
                "2 Aquí está. Guárdate el dinero.",
            ),
            (
                "1 The ring in the sand: done, do it again",
                "1 El anillo en la arena: hecho, repetir",
            ),
            (
                "3 Where does Theo go?: 120 m to the north",
                "3 ¿Adónde va Theo?: 120 m al norte",
            ),
            (
                "Go after Theo. Stay out of his sight, and do not lose him. (30 m north-west)",
                "Sigue a Theo. Que no te vea, y no lo pierdas. (30 m al noroeste)",
            ),
            (
                "Press E to pick up the ring",
                "Pulsa E para recoger: anillo",
            ),
            (
                "You are on this: Down from the ridge",
                "Estás en esto: Bajar de la loma",
            ),
            ("You hurt Theo Ashby.", "Has hecho daño a Theo Ashby."),
            (
                "A marker shows where Nell Okada is.",
                "Una marca muestra dónde está Nell Okada.",
            ),
            (
                "4 Rides on the pier: 210 m",
                "4 Atracciones del muelle: 210 m",
            ),
            (
                "You have arrived at Rosa, who lost a ring in the sand",
                "Has llegado a Rosa, que perdió un anillo en la arena",
            ),
        ] {
            assert_eq!(books.line(Language::Spanish, text), said);
        }
    }
}
