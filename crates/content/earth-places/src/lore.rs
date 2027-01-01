//! What guides, teachers and books tell of Santa Monica and Pacific Palisades.

use ow_agents::{Lore, QuizQuestion};

/// What guides tell those they show round. All of it is true of the coast.
const GUIDE_LINES: [&str; 12] = [
    "The pier has stood here since 1909. The first one was built to carry a sewer pipe!",
    "The bluffs are made of sand and stones that streams brought down from the hills.",
    "Route 66 ends in this town, more than two thousand miles from Chicago.",
    "The carousel on the pier dates from 1922, and every horse on it was carved by hand.",
    "Gray whales swim past here every winter on their way to Mexico.",
    "The big wheel on the pier runs on the power of the sun.",
    "Those tall palms are not from here. Their kind grows wild in the deserts of Mexico.",
    "Beach volleyball for two was first played on this sand, around 1930.",
    "The mountains over there go on under the sea and come up again as islands.",
    "Most afternoons the wind comes off the sea, because the land warms up faster.",
    "The path along the beach goes on for more than twenty miles.",
    "In early summer the morning is often grey here. We call it June gloom.",
];

/// What guides, teachers and books tell.
pub fn lore() -> Lore {
    Lore {
        guide_lines: GUIDE_LINES.map(str::to_owned).to_vec(),
        questions: vec![
            QuizQuestion::new(
                "In which year did the Santa Monica Pier open?",
                ["1889", "1909", "1949"],
                1,
                "The Santa Monica Pier opened on 9 September 1909, to carry a sewer pipe out over the water.",
            ),
            QuizQuestion::new(
                "In which year was the carousel building on the pier put up?",
                ["1916", "1936", "1956"],
                0,
                "The building of the carousel on the pier has stood there since 1916.",
            ),
            QuizQuestion::new(
                "In which year was Pacific Palisades founded?",
                ["1822", "1872", "1922"],
                2,
                "Pacific Palisades was founded in January 1922 by a group of Methodists led by the Reverend Charles Scott.",
            ),
            QuizQuestion::new(
                "In which year did the ranch of Will Rogers become a state park?",
                ["1944", "1964", "1984"],
                0,
                "The ranch of Will Rogers became a state park in 1944.",
            ),
            QuizQuestion::new(
                "In which year did the Getty Villa open to the public?",
                ["1934", "1974", "2014"],
                1,
                "The Getty Villa opened in 1974, built like a Roman country house.",
            ),
            QuizQuestion::new(
                "In which year was the Eames House finished?",
                ["1909", "1929", "1949"],
                2,
                "Charles and Ray Eames finished their house over the ocean in 1949.",
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn books_know_the_answers() {
        for question in lore().questions {
            let right = &question.answers[question.right];
            assert!(question.fact.contains(right.as_str()), "{question:?}");
        }
    }
}
