//! Quantities, as in quantitative type theory: how often what runs uses
//! each local. Each local in scope has a count, and leaving a binder checks
//! its count against the quantity it was declared with.
//!
//! What only a type says doesn't run, so it is checked in an [erased]
//! scope, which counts nothing. An argument's uses are multiplied by the
//! quantity of the parameter it is for: what is given to a parameter used
//! any number of times may be used any number of times.
//!
//! [erased]: Scope::erased

use super::super::{Closure, Quantity, Term, Value};
use super::{CheckingError, Scope};
use std::{cell::RefCell, rc::Rc};

/// How often each local in scope is used so far, outermost first.
pub(super) type Counts = Rc<RefCell<Vec<Quantity>>>;

impl Quantity {
    /// Used this often in one place and `other` in another.
    fn plus(self, other: Self) -> Self {
        match (self, other) {
            (Self::Erased, other) | (other, Self::Erased) => other,
            _ => Self::Many,
        }
    }

    /// Used this often by something itself used as often as `other`.
    pub(super) fn times(self, other: Self) -> Self {
        match (self, other) {
            (Self::Erased, _) | (_, Self::Erased) => Self::Erased,
            (Self::Once, Self::Once) => Self::Once,
            _ => Self::Many,
        }
    }

    /// Used this often in one case of a `MATCH` and `other` in the next.
    /// When they differ, neither `ONCE` nor `ERASED` holds.
    fn or(self, other: Self) -> Self {
        if self == other { self } else { Self::Many }
    }
}

impl Scope<'_> {
    /// This scope, for checking what doesn't run.
    pub(super) fn erased(&self) -> Self {
        Self {
            usage: None,
            ..self.clone()
        }
    }

    pub(super) fn use_local(&self, position: usize) {
        if let Some(usage) = &self.usage {
            let count = &mut usage.borrow_mut()[position];
            *count = count.plus(Quantity::Once);
        }
    }

    /// `work`, whose uses count as many times as `quantity` says.
    pub(super) fn scaled<T>(
        &self,
        quantity: Quantity,
        work: impl FnOnce() -> Result<T, CheckingError>,
    ) -> Result<T, CheckingError> {
        let (result, counts) = self.counted(work)?;
        self.add(counts.into_iter().map(|count| count.times(quantity)));
        Ok(result)
    }

    /// `work` and its own uses, which aren't added to the scope's.
    fn counted<T>(
        &self,
        work: impl FnOnce() -> Result<T, CheckingError>,
    ) -> Result<(T, Vec<Quantity>), CheckingError> {
        let Some(usage) = &self.usage else {
            return Ok((work()?, Vec::new()));
        };
        let depth = usage.borrow().len();
        let before = usage.replace(vec![Quantity::Erased; depth]);
        let result = work();
        let counts = usage.replace(before);
        Ok((result?, counts))
    }

    fn add(&self, counts: impl IntoIterator<Item = Quantity>) {
        if let Some(usage) = &self.usage {
            for (total, count) in usage.borrow_mut().iter_mut().zip(counts) {
                *total = total.plus(count);
            }
        }
    }

    /// Check an argument for a parameter of `quantity`.
    pub(super) fn check_argument(
        &self,
        argument: &Term,
        expected: &Value,
        quantity: Quantity,
    ) -> Result<(), CheckingError> {
        if quantity == Quantity::Erased {
            return self.erased().check_value(argument, expected);
        }
        self.scaled(quantity, || {
            self.check_value(argument, expected)?;
            if let Term::Implicit { id } = argument
                && !is_erased_type(expected)
                && let Some(solved) = self.definitions.3.get(id)
            {
                self.use_free_locals(&solved);
            }
            Ok(())
        })
    }

    /// An implicit argument isn't checked where it is used, so each local
    /// it names is taken to be used any number of times.
    fn use_free_locals(&self, term: &Term) {
        let Some(usage) = &self.usage else {
            return;
        };
        super::super::implicit::reindex(
            term,
            &|index| {
                let mut counts = usage.borrow_mut();
                if let Some(position) = super::reverse_position(counts.len(), index) {
                    counts[position] = Quantity::Many;
                }
                Some(index)
            },
            0,
        );
    }

    /// What a `MATCH` takes apart, and how often what its patterns bind may
    /// be used: once each when making it used something `ONCE`.
    pub(super) fn subject_type(&self, subject: &Term) -> Result<(Value, Quantity), CheckingError> {
        let (subject_type, counts) = self.counted(|| self.synthesize_value(subject))?;
        let used_once = counts
            .iter()
            .zip(&self.local_quantities)
            .any(|(count, declared)| *declared == Quantity::Once && *count != Quantity::Erased);
        self.add(counts);
        Ok((
            subject_type,
            if used_once {
                Quantity::Once
            } else {
                Quantity::Many
            },
        ))
    }

    /// Check each case with `check`. Only one of them runs, so they must
    /// agree on what they use.
    pub(super) fn check_each_case<T>(
        &self,
        cases: impl IntoIterator<Item = T>,
        mut check: impl FnMut(T) -> Result<(), CheckingError>,
    ) -> Result<(), CheckingError> {
        let mut agreed: Option<Vec<Quantity>> = None;
        for case in cases {
            let ((), counts) = self.counted(|| check(case))?;
            agreed = Some(match agreed {
                None => counts,
                Some(agreed) => agreed
                    .into_iter()
                    .zip(counts)
                    .map(|(earlier, count)| earlier.or(count))
                    .collect(),
            });
        }
        self.add(agreed.unwrap_or_default());
        Ok(())
    }

    /// `attempt`, forgetting what it used when it fails, since something
    /// else is then tried in its place.
    pub(super) fn try_candidate<T>(
        &self,
        attempt: impl FnOnce() -> Result<T, CheckingError>,
    ) -> Result<T, CheckingError> {
        self.definitions
            .try_candidate(|| self.scaled(Quantity::Once, attempt))
    }

    /// Leave the binders this scope has past `depth`: each must have been
    /// used as often as it was declared to be.
    pub(super) fn leave(&self, depth: usize) -> Result<(), CheckingError> {
        let Some(usage) = &self.usage else {
            return Ok(());
        };
        let counts = usage.borrow_mut().split_off(depth);
        for (position, (declared, used)) in self.local_quantities[depth..]
            .iter()
            .zip(counts)
            .enumerate()
        {
            if *declared != Quantity::Many && *declared != used {
                return Err(CheckingError::UsedTooOftenOrNever {
                    position: depth + position,
                    declared: *declared,
                    used,
                });
            }
        }
        Ok(())
    }
}

/// Whether a value of this type is a type, or a function that makes one,
/// so it is never needed when the program runs.
pub(super) fn is_erased_type(value: &Value) -> bool {
    fn ends_in_type(term: &Term) -> bool {
        match term {
            Term::Type => true,
            Term::FunctionType { result, .. } => ends_in_type(result),
            _ => false,
        }
    }
    match value {
        Value::Type => true,
        Value::FunctionType {
            result: Closure { body, .. },
            ..
        } => ends_in_type(body),
        _ => false,
    }
}
