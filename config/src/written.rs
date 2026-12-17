//! A value read from a config file, with where the file writes it.

use std::ops::Deref;

use anyx::Span;
use serde::{Deserialize, Serialize};

/// A field's value or a list's item, and where the file writes it. It reads
/// as the value itself: `score.parts.len()`, `*part.octave`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written<T> {
    pub value: T,
    /// `None` for a default, which the file leaves out.
    pub place: Option<Place>,
}

/// Where a config file writes a value, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[usize; 4]", into = "[usize; 4]")]
pub struct Place {
    /// All of it.
    pub whole: Span,
    /// For a text, what is inside its quotes, as the file writes it; for any
    /// other value, all of it. A raw string's lines keep the indentation
    /// there that its value drops.
    pub content: Span,
}

impl<T> Written<T> {
    /// The value made by `change`, written in the same place.
    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Written<U> {
        Written {
            value: change(self.value),
            place: self.place,
        }
    }

    /// A reference to the value, with its place.
    pub fn as_ref(&self) -> Written<&T> {
        Written {
            value: &self.value,
            place: self.place,
        }
    }
}

impl<T> Deref for Written<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

/// A value the file doesn't write.
impl<T> From<T> for Written<T> {
    fn from(value: T) -> Self {
        Written { value, place: None }
    }
}

impl From<[usize; 4]> for Place {
    fn from([start, end, content_start, content_end]: [usize; 4]) -> Self {
        Place {
            whole: Span::new(start, end),
            content: Span::new(content_start, content_end),
        }
    }
}

impl From<Place> for [usize; 4] {
    fn from(Place { whole, content }: Place) -> Self {
        [whole.start, whole.end, content.start, content.end]
    }
}
