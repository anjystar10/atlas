//! # Whose words are in a text box that answers something (ONE-R5)
//!
//! An answer to a bot's question can be a yes. So Enter in its box follows the rule of the yes buttons (`src/steady.rs`), and
//! the words have to be yours however they are sent, with Enter or with a click on Send:
//!
//! - **The keyboard** has to have come to the box by your own click in it or your own Tab. Anything else that puts it there,
//!   Windows giving it back after another window included, says nothing until you click in the box.
//! - **The words** have to be yours from the first letter to the last: each change was made by a key of yours, and it is what
//!   that key writes. Your own Ctrl+V counts, as in the app in use today; text that got there in any other way doesn't,
//!   and neither does anything you add to it. Empty the box, and what you type then is yours.
//!
//! Words that aren't yours in this sense may still be what you mean: dictation, the emoji panel, the touch keyboard and programs that
//! write Yoruba letters for you all send made-up keys (ONE-R8). An answer like that is shown on a card with an ordinary yes
//! button, and your click there says yes to what you have read.
//!
//! The chat's box and the HUD's line are followed in the same way (ONE-R7). Nothing is refused there: a message that isn't proven to be
//! yours goes without the mark that it is (`services::Whose`), and is never a yes.
//!
//! What is seen: the text before each key, and the text after the change that key made. If the text is another one when the
//! next key comes, or when it is sent, somebody else wrote in it. Whether a press is yours is asked elsewhere
//! (`src/presses.rs`); here it is told. So this can be tested alone.

use crate::steady::Place;

/// Where a box is in the window, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// How wide it is.
    pub w: f32,
    /// How high it is.
    pub h: f32,
}

impl Area {
    fn has(self, p: Place) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }
}

/// A press that can bring the keyboard somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Brings {
    /// Tab, with Shift or without.
    Tab,
    /// The left button or a finger, there.
    Click(Place),
}

/// The box that has the keyboard.
#[derive(Debug)]
struct Focused {
    field: String,
    area: Area,
    /// You brought it there.
    invited: bool,
}

/// A key is about to be handed to a box.
#[derive(Debug)]
struct Before {
    field: String,
    text: String,
    /// What the key writes.
    key: String,
    /// It may bring a whole text with it: your Ctrl+V, or a button of Atlas's you pressed.
    whole: bool,
}

/// What is known of the boxes that answer something.
#[derive(Debug, Default)]
pub struct Boxes {
    /// The last click or Tab of this pass of the event loop, if it was yours.
    last: Option<Brings>,
    focused: Option<Focused>,
    /// A press of yours opened this box, and the keyboard will come to it in a moment.
    opened: Option<String>,
    before: Option<Before>,
    /// The words that are yours, and in which box.
    yours: Option<(String, String)>,
}

impl Boxes {
    /// A click or a Tab arrives, before anything in the window hears of it.
    pub fn pressed(&mut self, what: Brings, yours: bool) {
        self.last = yours.then_some(what);
        self.opened = None;
        // the keyboard was there already: your click in the box says that you are
        if let (Some(f), Some(Brings::Click(p))) = (self.focused.as_mut(), self.last)
            && f.area.has(p)
        {
            f.invited = true;
        }
    }

    /// The event loop's pass is over, and with it every press.
    pub fn over(&mut self) {
        self.last = None;
        self.before = None;
    }

    /// A press of yours on something else brings the keyboard to this box: the HUD's TEXT, one of the chat's ideas.
    pub fn opens(&mut self, field: &str) {
        match self.focused.as_mut().filter(|f| f.field == field) {
            Some(f) => f.invited = true,
            None => self.opened = Some(field.to_owned()),
        }
    }

    /// The keyboard came to this box. `trusted`: the click test says for its made-up press that it was yours.
    pub fn came(&mut self, field: &str, area: Area, trusted: bool) {
        let invited = match self.last {
            Some(Brings::Tab) => true,
            Some(Brings::Click(p)) => area.has(p),
            None => false,
        };
        let opened = self.opened.take().is_some_and(|f| f == field);
        self.focused = Some(Focused { field: field.to_owned(), area, invited: invited || opened || trusted });
    }

    /// The box that has the keyboard is here now: it grows with what is written.
    pub fn at(&mut self, field: &str, area: Area) {
        if let Some(f) = self.focused.as_mut().filter(|f| f.field == field) {
            f.area = area;
        }
    }

    /// The keyboard left this box, or the box is new.
    pub fn went(&mut self, field: &str) {
        self.focused.take_if(|f| f.field == field);
    }

    /// Is the keyboard in this box because you brought it there?
    #[must_use]
    pub fn invited(&self, field: &str) -> bool {
        self.focused.as_ref().is_some_and(|f| f.field == field && f.invited)
    }

    /// A key goes to this box, which holds `text`.
    pub fn key(&mut self, field: &str, text: &str, key: &str, whole: bool) {
        self.before = Some(Before { field: field.to_owned(), text: text.to_owned(), key: key.to_owned(), whole });
    }

    /// The text of this box was changed to `text`. `yours`: by a press of yours that is being handled.
    pub fn changed(&mut self, field: &str, text: &str, yours: bool) {
        let before = self.before.take().filter(|b| b.field == field);
        let stays = text.is_empty()
            || (yours
                && before.is_some_and(|b| {
                    self.yours(field, &b.text) && (b.whole || added(&b.text, text).is_none_or(|a| a == b.key))
                }));
        self.yours = stays.then(|| (field.to_owned(), text.to_owned()));
    }

    /// The box was seen holding `text`, whoever put it there. If that isn't what you wrote, what you wrote before is forgotten: the
    /// same words put there again later aren't yours.
    pub fn seen(&mut self, field: &str, text: &str) {
        self.yours.take_if(|(f, t)| f == field && t != text);
    }

    /// Are these words, which the box holds now, all yours? (None at all are nobody's.)
    #[must_use]
    pub fn yours(&self, field: &str, text: &str) -> bool {
        text.is_empty() || self.yours.as_ref().is_some_and(|(f, t)| f == field && t == text)
    }
}

/// What stands in `new` that `old` didn't have, if they differ in one place. `None`: nothing was added.
fn added(old: &str, new: &str) -> Option<String> {
    let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let front = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let back = old[front..].iter().rev().zip(new[front..].iter().rev()).take_while(|(a, b)| a == b).count();
    let middle = &new[front..new.len() - back];
    (!middle.is_empty()).then(|| middle.iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Area = Area { x: 100.0, y: 100.0, w: 200.0, h: 50.0 };
    const IN: Place = Place { x: 150.0, y: 120.0 };
    const OUT: Place = Place { x: 150.0, y: 300.0 };

    /// A key of yours (or not) changes the text.
    fn press(b: &mut Boxes, old: &str, key: &str, new: &str, yours: bool) -> bool {
        b.key("a", old, key, false);
        b.changed("a", new, yours);
        b.over();
        b.yours("a", new)
    }

    #[test]
    fn only_your_click_in_the_box_or_your_tab_brings_the_keyboard() {
        for (press, yours, invited) in [
            (Some(Brings::Click(IN)), true, true),
            (Some(Brings::Click(IN)), false, false),
            (Some(Brings::Click(OUT)), true, false),
            (Some(Brings::Tab), true, true),
            (Some(Brings::Tab), false, false),
            (None, true, false),
        ] {
            let mut b = Boxes::default();
            if let Some(p) = press {
                b.pressed(p, yours);
            }
            b.came("a", BOX, false);
            b.over();
            assert_eq!(b.invited("a"), invited, "{press:?}, yours {yours}");
            assert!(!b.invited("b") && !b.invited(""));
        }
    }

    #[test]
    fn a_press_of_a_pass_that_is_over_brings_nothing() {
        for p in [Brings::Click(IN), Brings::Tab] {
            let mut b = Boxes::default();
            b.pressed(p, true);
            b.over();
            b.came("a", BOX, false);
            assert!(!b.invited("a"), "{p:?}");
        }
        // it left and came back by something else
        let mut b = Boxes::default();
        b.pressed(Brings::Click(IN), true);
        b.came("a", BOX, false);
        b.over();
        b.went("b");
        assert!(b.invited("a"), "another box's leaving says nothing about this one");
        b.went("a");
        b.came("a", BOX, false);
        assert!(!b.invited("a"));
        // your click in it, though it has the keyboard already
        b.pressed(Brings::Click(OUT), true);
        b.pressed(Brings::Click(IN), false);
        assert!(!b.invited("a"));
        b.pressed(Brings::Click(IN), true);
        assert!(b.invited("a"));
    }

    #[test]
    fn a_button_of_yours_may_open_a_box() {
        let mut b = Boxes::default();
        b.pressed(Brings::Click(OUT), true);
        b.opens("a");
        b.over(); // the box is made in the next pass
        b.came("a", BOX, false);
        assert!(b.invited("a"));
        // once, for that box, and not after another press
        b.went("a");
        b.came("a", BOX, false);
        assert!(!b.invited("a"));
        b.opens("a");
        b.came("b", BOX, false);
        assert!(!b.invited("b"));
        b.opens("a");
        b.pressed(Brings::Click(OUT), true);
        b.over();
        b.came("a", BOX, false);
        assert!(!b.invited("a"));
        // it has the keyboard already
        b.opens("a");
        assert!(b.invited("a"));
    }

    #[test]
    fn what_you_type_is_yours() {
        let mut b = Boxes::default();
        for (old, key, new) in [
            ("", "y", "y"),
            ("y", "e", "ye"),
            ("ye", "s", "yes"),
            ("yes", "\u{8}", "ye"),
            ("ye", "l", "yle"), // in the middle
            ("yle", "N", "N"),  // over what was selected
            ("N", "\n", "N\n"), // Shift and Enter
            ("N\n", "ẹ", "N\nẹ"),
        ] {
            assert!(press(&mut b, old, key, new, true), "{old:?} to {new:?}");
        }
        assert!(!b.yours("b", "N\nẹ"), "in that box only");
        // a whole text, by your Ctrl+V
        b.key("a", "N\nẹ", "v", true);
        b.changed("a", "N\nẹ and more", true);
        assert!(b.yours("a", "N\nẹ and more"));
    }

    #[test]
    fn what_anybody_else_writes_is_not_and_nothing_makes_it_yours_but_an_empty_box() {
        // a key that isn't yours; a change without any key; your key, but another text; your undo bringing a text back
        for (key, new, yours) in
            [(Some("s"), "yes", false), (None, "yes", true), (Some("s"), "yes, all", true), (Some("z"), "yes", true)]
        {
            let mut b = Boxes::default();
            assert!(press(&mut b, "", "y", "y", true) && press(&mut b, "y", "e", "ye", true));
            if let Some(k) = key {
                b.key("a", "ye", k, false);
            }
            b.changed("a", new, yours);
            b.over();
            assert!(!b.yours("a", new), "{key:?}, {new:?}");
            let more = format!("{new}!");
            assert!(!press(&mut b, new, "!", &more, true), "what you add doesn't make the rest yours");
            assert!(press(&mut b, &more, "\u{8}", "", true));
            assert!(press(&mut b, "", "n", "n", true), "an empty box starts anew");
        }
        // put there in silence, and then you type on
        let mut b = Boxes::default();
        assert!(!b.yours("a", "yes"));
        assert!(!press(&mut b, "yes", "!", "yes!", true));
        // or exchanged after you typed
        assert!(press(&mut b, "", "n", "n", true));
        assert!(!b.yours("a", "y"));
        // or your own words of before, put there again after the box was emptied
        b.seen("a", "n");
        assert!(b.yours("a", "n"));
        b.seen("b", "");
        assert!(b.yours("a", "n"), "another box says nothing about this one");
        b.seen("a", "");
        assert!(!b.yours("a", "n"));
    }
}
