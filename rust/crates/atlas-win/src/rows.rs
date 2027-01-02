//! # Lists on screen, changed in place
//!
//! Slint keeps a list's elements as long as the list is the same object, and throws every one of them away when it is
//! given a new one. A button that is replaced between your press and your release never sees a click (REVIEW.md P7-R8,
//! R8-R7), so a list with buttons in it must be the same object for the life of the window. [`Rows`] is that: it
//! compares what should be shown with what is, by each row's own name, and touches only the rows that differ.

use std::rc::Rc;

use slint::{Model, ModelRc, VecModel};

/// The rows of one list: what each was made from, and the model the window shows.
pub struct Rows<S, T: 'static> {
    have: Vec<S>,
    model: Rc<VecModel<T>>,
}

impl<S, T: Clone + 'static> Default for Rows<S, T> {
    fn default() -> Self {
        Self { have: Vec::new(), model: Rc::new(VecModel::default()) }
    }
}

impl<S: PartialEq, T: Clone + 'static> Rows<S, T> {
    /// The list for the window. Set it once.
    #[must_use]
    pub fn model(&self) -> ModelRc<T> {
        ModelRc::from(self.model.clone())
    }

    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.have.len()
    }

    /// No rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.have.is_empty()
    }

    /// Makes the list show `want`. `same`: two sources are the same row (its name, not its contents). `show`: a
    /// source, as the window takes it, given what the row shows now (a list inside it should stay the same object
    /// too: [`keep`]).
    pub fn set(&mut self, want: Vec<S>, same: impl Fn(&S, &S) -> bool, show: impl Fn(&S, Option<&T>) -> T) {
        for i in (0..self.have.len()).rev() {
            if !want.iter().any(|w| same(w, &self.have[i])) {
                self.take(i);
            }
        }
        let count = want.len();
        for (i, w) in want.into_iter().enumerate() {
            // a row that moved up leaves its old place; rows that keep their order are never touched
            if let Some(from) = (i..self.have.len()).find(|&j| same(&w, &self.have[j]))
                && from > i
            {
                self.take(from);
            }
            if self.have.get(i).is_some_and(|h| same(&w, h)) {
                if self.have[i] != w {
                    self.model.set_row_data(i, show(&w, self.model.row_data(i).as_ref()));
                    self.have[i] = w;
                }
            } else {
                self.model.insert(i, show(&w, None));
                self.have.insert(i, w);
            }
        }
        // two rows with one name can leave one behind
        while self.have.len() > count {
            self.take(count);
        }
    }

    fn take(&mut self, i: usize) {
        self.have.remove(i);
        self.model.remove(i);
    }
}

/// A list inside a row, or one that rarely changes: the one that is shown if it says the same, a new one otherwise.
#[must_use]
pub fn keep<T: Clone + PartialEq + 'static>(shown: Option<ModelRc<T>>, want: Vec<T>) -> ModelRc<T> {
    match shown {
        Some(m) if m.row_count() == want.len() && m.iter().zip(&want).all(|(a, b)| a == *b) => m,
        _ => ModelRc::new(VecModel::from(want)),
    }
}

/// Brings a list that is shown in line with `want`, row by row, and gives it back: the same object, so no button in it is
/// made anew. `same`: two rows are the same thing (by its id). A list Slint made itself (the empty one a window starts
/// with) is replaced, once.
#[must_use]
pub fn arrange<T: Clone + PartialEq + 'static>(
    shown: ModelRc<T>,
    want: Vec<T>,
    same: impl Fn(&T, &T) -> bool,
) -> ModelRc<T> {
    let Some(model) = shown.as_any().downcast_ref::<VecModel<T>>() else {
        return ModelRc::new(VecModel::from(want));
    };
    for i in (0..model.row_count()).rev() {
        if model.row_data(i).is_some_and(|h| !want.iter().any(|w| same(w, &h))) {
            model.remove(i);
        }
    }
    let count = want.len();
    for (i, w) in want.into_iter().enumerate() {
        let at = (i..model.row_count()).find(|&j| model.row_data(j).is_some_and(|h| same(&w, &h)));
        match at {
            Some(j) if j == i => {
                if model.row_data(i).as_ref() != Some(&w) {
                    model.set_row_data(i, w);
                }
            }
            // a row that moved up leaves its old place
            Some(j) => {
                model.remove(j);
                model.insert(i, w);
            }
            None => model.insert(i, w),
        }
    }
    while model.row_count() > count {
        model.remove(count);
    }
    shown
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// (name, words)
    type Source = (&'static str, u32);

    /// Sets the rows and says which ones had to be drawn.
    fn set(rows: &mut Rows<Source, u32>, want: &[Source]) -> Vec<&'static str> {
        let drawn = RefCell::new(Vec::new());
        rows.set(
            want.to_vec(),
            |a, b| a.0 == b.0,
            |s, _| {
                drawn.borrow_mut().push(s.0);
                s.1
            },
        );
        let shown: Vec<u32> = rows.model().iter().collect();
        assert_eq!(shown, want.iter().map(|w| w.1).collect::<Vec<_>>(), "the list shows what was asked");
        drawn.into_inner()
    }

    #[test]
    fn only_rows_that_differ_are_touched_and_the_list_stays_the_same_object() {
        let mut r = Rows::<Source, u32>::default();
        let model = r.model();
        assert_eq!(set(&mut r, &[("a", 1), ("b", 2), ("c", 3)]), ["a", "b", "c"]);
        assert_eq!(set(&mut r, &[("a", 1), ("b", 2), ("c", 3)]), [""; 0], "nothing changed, nothing drawn");
        assert_eq!(set(&mut r, &[("a", 1), ("b", 9), ("c", 3)]), ["b"]);
        assert_eq!(set(&mut r, &[("b", 9), ("c", 3)]), [""; 0], "a row that goes leaves the others alone");
        assert_eq!(set(&mut r, &[("d", 4), ("b", 9), ("c", 3)]), ["d"]);
        assert_eq!(set(&mut r, &[("c", 3), ("d", 4), ("b", 9)]), ["c"], "only the one that moved up");
        assert_eq!(set(&mut r, &[]), [""; 0]);
        assert!(r.is_empty() && model == r.model());
    }

    #[test]
    fn a_list_that_says_the_same_stays_the_same_object() {
        let shown = keep(None, vec![1, 2]);
        assert_eq!(keep(Some(shown.clone()), vec![1, 2]), shown);
        assert_ne!(keep(Some(shown.clone()), vec![1, 3]), shown);
        assert_ne!(keep(Some(shown.clone()), vec![1]), shown);
    }

    #[test]
    fn a_shown_list_is_arranged_in_place() {
        let list = |v: &[(u8, u8)]| v.to_vec();
        let same = |a: &(u8, u8), b: &(u8, u8)| a.0 == b.0;
        let shown = ModelRc::new(VecModel::from(list(&[(1, 0), (2, 0), (3, 0)])));
        for want in [&[(1, 0), (2, 7), (3, 0)][..], &[(3, 0), (1, 0)], &[], &[(4, 1), (4, 2)], &[(4, 2)]] {
            let after = arrange(shown.clone(), list(want), same);
            assert_eq!(after, shown, "the same object");
            assert_eq!(after.iter().collect::<Vec<_>>(), want);
        }
        assert_eq!(arrange(ModelRc::default(), list(&[(1, 1)]), same).row_count(), 1);
    }

    #[test]
    fn two_rows_with_one_name_still_show_right() {
        let mut r = Rows::<Source, u32>::default();
        set(&mut r, &[("a", 1), ("a", 2), ("b", 3)]);
        set(&mut r, &[("b", 3), ("a", 2)]);
        set(&mut r, &[("a", 5)]);
        set(&mut r, &[("a", 5), ("a", 5)]);
        assert_eq!(r.len(), 2);
    }
}
