//! A value that a staged transaction can copy for almost nothing.
//!
//! The gateway tries every message and tick on a copy of the player and of the shared world, and
//! drops the copy when something fails. With hundreds of players those copies were most of its
//! work, although one message changes very little. A `Staged` value is shared by all copies until
//! one of them writes to it; only that one then gets its own.
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Staged<T>(Arc<T>);

impl<T> Staged<T> {
    pub fn new(value: T) -> Self {
        Self(Arc::new(value))
    }

    /// Nobody wrote to either since one was copied from the other, so they are equal. `false` says
    /// nothing: a write may have left the value as it was.
    pub fn untouched_since(&self, before: &Self) -> bool {
        Arc::ptr_eq(&self.0, &before.0)
    }
}

impl<T> Clone for Staged<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> From<T> for Staged<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T> Deref for Staged<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> DerefMut for Staged<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T: FromIterator<A>, A> FromIterator<A> for Staged<T> {
    fn from_iter<I: IntoIterator<Item = A>>(rows: I) -> Self {
        Self::new(rows.into_iter().collect())
    }
}

impl<'a, T> IntoIterator for &'a Staged<T>
where
    &'a T: IntoIterator,
{
    type Item = <&'a T as IntoIterator>::Item;
    type IntoIter = <&'a T as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&*self.0).into_iter()
    }
}
