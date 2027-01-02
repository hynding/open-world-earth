//! Some of the squares of a survey.

/// Some of the squares of a survey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// Its first column from the west and its first row from the south.
    pub from: (i64, i64),
    /// How many columns and rows it has.
    pub size: (i64, i64),
}

impl Window {
    /// Whether a square is in it.
    pub fn contains(&self, square: (i64, i64)) -> bool {
        self.place(square).is_some()
    }

    /// The place of a square in a list of all of them, row by row.
    pub fn place(&self, (x, y): (i64, i64)) -> Option<usize> {
        let (x, y) = (x - self.from.0, y - self.from.1);
        ((0..self.size.0).contains(&x) && (0..self.size.1).contains(&y))
            .then(|| (y * self.size.0 + x) as usize)
    }

    /// The square at a place of that list.
    pub fn square(&self, place: usize) -> (i64, i64) {
        let (place, columns) = (place as i64, self.size.0.max(1));
        (self.from.0 + place % columns, self.from.1 + place / columns)
    }

    /// How many squares it has.
    pub fn count(&self) -> usize {
        (self.size.0 * self.size.1).max(0) as usize
    }

    /// Its squares, row by row from the south.
    pub fn squares(&self) -> impl Iterator<Item = (i64, i64)> + use<> {
        let Self { from, size } = *self;
        (from.1..from.1 + size.1).flat_map(move |y| (from.0..from.0 + size.0).map(move |x| (x, y)))
    }

    /// The same with so many more on each side.
    pub fn wider(&self, by: i64) -> Self {
        Self {
            from: (self.from.0 - by, self.from.1 - by),
            size: (self.size.0 + 2 * by, self.size.1 + 2 * by),
        }
    }

    /// What of it is in another one.
    pub(super) fn within(&self, other: &Self) -> Self {
        let cut = |from: i64, size: i64, low: i64, long: i64| {
            let (first, end) = (from.max(low), (from + size).min(low + long));
            (first, (end - first).max(0))
        };
        let (x, columns) = cut(self.from.0, self.size.0, other.from.0, other.size.0);
        let (y, rows) = cut(self.from.1, self.size.1, other.from.1, other.size.1);
        Self {
            from: (x, y),
            size: (columns, rows),
        }
    }

    /// The pieces it is cut into, so many squares to each side at the most, row by row.
    pub(super) fn pieces(&self, side: i64) -> impl Iterator<Item = Self> + use<> {
        let whole = *self;
        let starts = move |from: i64, size: i64| (from..from + size).step_by(side.max(1) as usize);
        starts(self.from.1, self.size.1).flat_map(move |y| {
            starts(whole.from.0, whole.size.0).map(move |x| {
                let piece = Self {
                    from: (x, y),
                    size: (side, side),
                };
                piece.within(&whole)
            })
        })
    }
}
