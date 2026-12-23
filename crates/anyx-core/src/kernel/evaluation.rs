//! Normalization by evaluation for the core kernel.

use super::{
    Case, Closure, Environment, Global, Index, Level, Neutral, Pattern, SUCCESSOR, Term, Value,
    ZERO,
};
use crate::lowering::{GlobalKind, OverloadIdentifier};
use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvaluationError {
    UnboundIndex(Index),
    UnboundLevel(Level),
    ApplyNonFunction,
    NoMatchingCase,
    /// A `Natural` past the largest the kernel holds, 2^128 - 1.
    NaturalOverflow,
    /// A call of an overloaded name that checking hasn't resolved.
    UnresolvedOverload,
}

impl fmt::Display for EvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnboundIndex(Index(index)) => {
                write!(formatter, "local index {index} is out of scope")
            }
            Self::UnboundLevel(Level(level)) => {
                write!(formatter, "local level {level} is out of scope")
            }
            Self::ApplyNonFunction => write!(formatter, "cannot apply a non-function value"),
            Self::NoMatchingCase => write!(formatter, "no case matches the subject"),
            Self::NaturalOverflow => write!(formatter, "a `Natural` grew past 2^128 - 1"),
            Self::UnresolvedOverload => {
                write!(formatter, "a call of an overloaded name wasn't checked")
            }
        }
    }
}

impl std::error::Error for EvaluationError {}

/// Evaluate a term with one environment entry per enclosing binder.
pub fn evaluate(term: &Term, environment: &[Value]) -> Result<Value, EvaluationError> {
    Definitions::default().evaluate(term, environment)
}

#[derive(Clone, Debug)]
pub(super) struct Definition {
    pub body: Term,
    pub decreasing_parameter: Option<usize>,
    pub parameter_count: usize,
}

/// What checking records about pieces of syntax, by their ids. What is
/// recorded between a `start` and its `stop` can be undone, at the cost of
/// what was recorded in between, not of everything recorded.
#[derive(Clone)]
pub(super) struct Recorded<T>(std::cell::RefCell<Records<T>>);

#[derive(Clone)]
struct Records<T> {
    values: HashMap<OverloadIdentifier, T>,
    /// What each change since the first open `start` replaced, oldest first.
    replaced: Vec<(OverloadIdentifier, Option<T>)>,
    /// How many changes there were at each `start` not yet stopped.
    starts: Vec<usize>,
}

impl<T> Default for Recorded<T> {
    fn default() -> Self {
        Recorded(std::cell::RefCell::new(Records {
            values: HashMap::new(),
            replaced: Vec::new(),
            starts: Vec::new(),
        }))
    }
}

impl<T: Clone> Recorded<T> {
    pub fn get(&self, id: &OverloadIdentifier) -> Option<T> {
        self.read(id, T::clone)
    }

    /// What `part` takes of the value, without copying the rest.
    pub fn read<U>(&self, id: &OverloadIdentifier, part: impl FnOnce(&T) -> U) -> Option<U> {
        self.0.borrow().values.get(id).map(part)
    }

    pub fn contains(&self, id: &OverloadIdentifier) -> bool {
        self.0.borrow().values.contains_key(id)
    }

    /// Records `value`, and gives what was recorded before.
    pub fn insert(&self, id: OverloadIdentifier, value: T) -> Option<T> {
        let mut records = self.0.borrow_mut();
        let previous = records.values.insert(id, value);
        if !records.starts.is_empty() {
            records.replaced.push((id, previous.clone()));
        }
        previous
    }

    fn start(&self) {
        let mut records = self.0.borrow_mut();
        let changes = records.replaced.len();
        records.starts.push(changes);
    }

    /// Ends the last `start`, undoing what was recorded since unless `keep`.
    fn stop(&self, keep: bool) {
        let mut records = self.0.borrow_mut();
        let start = records.starts.pop().unwrap_or(0);
        if !keep {
            for (id, previous) in records.replaced.split_off(start).into_iter().rev() {
                match previous {
                    Some(previous) => records.values.insert(id, previous),
                    None => records.values.remove(&id),
                };
            }
        }
        if records.starts.is_empty() {
            records.replaced.clear();
        }
    }
}

/// Each function's definition, and the overload each checked call of an
/// overloaded name picked.
#[derive(Clone, Default)]
pub(super) struct Definitions(
    pub HashMap<String, Definition>,
    pub Recorded<Global>,
    /// When set, each complete call of a `SERVER` function is bound once,
    /// as it is evaluated.
    pub std::cell::RefCell<Option<Effects>>,
    /// The value checking worked out for each implicit argument, in the
    /// scope of its call.
    pub Recorded<Term>,
    /// How each `{ }` value fills its record type's slots, by its id.
    pub Recorded<RecordLayout>,
    /// The slot each written pattern of a record pattern takes apart, by
    /// the pattern's id.
    pub Recorded<RecordPatternLayout>,
);

/// How a checked `{ }` value fills its record type: where each slot's
/// value comes from, and the type, in the scope it was checked in.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordLayout {
    pub slots: Vec<RecordSlot>,
    pub record_type: Term,
}

/// Which slot each pattern of a checked record pattern takes apart, in
/// order, and the record type, in the scope it was checked in.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordPatternLayout {
    pub taken: Vec<usize>,
    pub record_type: Term,
}

/// Where a record's value for one slot comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordSlot {
    /// The `value`th value of the `entry`th entry as written.
    Entry { entry: usize, value: usize },
    /// The field's defaults, in scope of the slots before its field only.
    Default(Term),
}

/// The `SERVER` functions, by their parameter counts, and the calls each
/// scope being read back has bound so far, innermost last.
#[derive(Clone, Default)]
pub(super) struct Effects {
    pub served: HashMap<String, usize>,
    frames: Vec<Frame>,
}

impl Effects {
    pub fn new(served: HashMap<String, usize>) -> Self {
        Self {
            served,
            frames: Vec::new(),
        }
    }
}

/// A scope's calls: the first is bound at level `base`.
#[derive(Clone)]
struct Frame {
    base: usize,
    calls: Vec<Value>,
}

impl Definitions {
    /// A rejected candidate must leave no choices or layouts for later
    /// attempts at checking the same syntax.
    pub(super) fn try_candidate<T, E>(&self, check: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        let effects = self.2.borrow().clone();
        self.start_recording();
        let result = check();
        self.stop_recording(result.is_ok());
        if result.is_err() {
            *self.2.borrow_mut() = effects;
        }
        result
    }

    /// What `work` gives, with nothing it records kept.
    pub(super) fn without_recording<T>(&self, work: impl FnOnce() -> T) -> T {
        self.start_recording();
        let result = work();
        self.stop_recording(false);
        result
    }

    fn start_recording(&self) {
        self.1.start();
        self.3.start();
        self.4.start();
        self.5.start();
    }

    fn stop_recording(&self, keep: bool) {
        self.1.stop(keep);
        self.3.stop(keep);
        self.4.stop(keep);
        self.5.stop(keep);
    }

    pub fn evaluate(&self, term: &Term, environment: &[Value]) -> Result<Value, EvaluationError> {
        deep(|| self.evaluate_here(term, environment))
    }

    fn evaluate_here(&self, term: &Term, environment: &[Value]) -> Result<Value, EvaluationError> {
        Ok(match term {
            Term::Type => Value::Type,
            Term::Kind => Value::Kind,
            Term::Local(index) => {
                let position = reverse_position(environment.len(), index.0)
                    .ok_or(EvaluationError::UnboundIndex(*index))?;
                environment[position].clone()
            }
            Term::Global(global)
                if global.kind == GlobalKind::Constructor && global.name == ZERO =>
            {
                Value::Natural(0)
            }
            Term::Global(global) if global.kind == GlobalKind::Constructor => Value::Constructor {
                global: global.clone(),
                arguments: Vec::new().into(),
            },
            Term::Natural(number) => Value::Natural(*number),
            Term::Integer(number) => Value::Integer(*number),
            Term::Text(text) => Value::Text(text.clone()),
            Term::Global(global) => self.evaluate_global(global, Vec::new())?,
            Term::FunctionType {
                quantity,
                parameter_type,
                result,
            } => Value::FunctionType {
                quantity: *quantity,
                parameter_type: Box::new(self.evaluate(parameter_type, environment)?),
                result: Closure {
                    environment: environment.to_vec(),
                    body: result.clone(),
                },
            },
            Term::Function { body } => Value::Function(Closure {
                environment: environment.to_vec(),
                body: body.clone(),
            }),
            Term::Apply {
                function,
                arguments,
            } => {
                let mut function = self.evaluate(function, environment)?;
                for argument in arguments {
                    function = self.apply(function, self.evaluate(argument, environment)?)?;
                }
                function
            }
            Term::Match { subject, cases } => {
                self.evaluate_match(self.evaluate(subject, environment)?, cases, environment)?
            }
            Term::Overloaded { id, arguments, .. } => {
                let chosen = self.1.get(id).ok_or(EvaluationError::UnresolvedOverload)?;
                let mut function = self.evaluate(&Term::Global(chosen), environment)?;
                for argument in arguments {
                    function = self.apply(function, self.evaluate(argument, environment)?)?;
                }
                function
            }
            Term::List(elements) => Value::List(
                elements
                    .iter()
                    .map(|element| self.evaluate(element, environment))
                    .collect::<Result<Vec<_>, _>>()?
                    .into(),
            ),
            Term::Annotated { term, .. } | Term::Located { term, .. } => {
                self.evaluate(term, environment)?
            }
            Term::RecordType(fields) => Value::RecordType {
                environment: environment.to_vec(),
                fields: fields.clone(),
            },
            Term::Record { id, entries } => {
                let layout = self
                    .4
                    .read(id, |layout| layout.slots.clone())
                    .ok_or(EvaluationError::UnresolvedOverload)?;
                let mut values = Vec::new();
                for slot in layout {
                    let value = match slot {
                        RecordSlot::Entry { entry, value } => {
                            self.evaluate(&entries[entry].values[value], environment)?
                        }
                        RecordSlot::Default(default) => self.evaluate(&default, &values)?,
                    };
                    values.push(value);
                }
                Value::Record(values)
            }
            Term::Fields(values) => Value::Record(
                values
                    .iter()
                    .map(|value| self.evaluate(value, environment))
                    .collect::<Result<_, _>>()?,
            ),
            Term::Implicit { id } => {
                let solved = self.3.get(id).ok_or(EvaluationError::UnresolvedOverload)?;
                self.evaluate(&solved, environment)?
            }
        })
    }

    pub fn instantiate(
        &self,
        closure: &Closure,
        argument: Value,
    ) -> Result<Value, EvaluationError> {
        let mut environment = closure.environment.clone();
        environment.push(argument);
        self.evaluate(&closure.body, &environment)
    }

    fn evaluate_global(
        &self,
        global: &Global,
        arguments: Vec<Value>,
    ) -> Result<Value, EvaluationError> {
        // Arithmetic on two literals; with an unknown argument it waits.
        if global.kind == GlobalKind::Function
            && let [Value::Natural(m), Value::Natural(n)] = arguments.as_slice()
            && super::ARITHMETIC.contains(&global.name.as_str())
        {
            let result = if global.name == super::PLUS {
                m.checked_add(*n)
            } else {
                m.checked_mul(*n)
            };
            return result
                .map(Value::Natural)
                .ok_or(EvaluationError::NaturalOverflow);
        }
        if global.kind == GlobalKind::Function
            && global.name == super::TEXT_BYTES
            && let [Value::Text(text)] = arguments.as_slice()
        {
            return Ok(Value::Natural(text.len() as u128));
        }
        // A comparison of two literals; with an unknown argument it waits.
        let holds = match arguments.as_slice() {
            [Value::Text(left), Value::Text(right)] if global.name == super::TEXT_EQUALITY => {
                Some(left == right)
            }
            [Value::Natural(m), Value::Natural(n)] if global.name == super::AT_MOST => Some(m <= n),
            _ => None,
        };
        if global.kind == GlobalKind::Function
            && let Some(holds) = holds
        {
            let answer = if holds { super::TRUE } else { super::FALSE };
            return Ok(Value::constructor(
                Global {
                    name: answer.to_owned(),
                    kind: GlobalKind::Constructor,
                },
                Vec::new(),
            ));
        }
        if global.kind == GlobalKind::Function
            && let Some(definition) = self.0.get(&global.name)
        {
            if let Some(position) = definition.decreasing_parameter {
                if arguments.len() == definition.parameter_count
                    && matches!(
                        arguments[position],
                        Value::Constructor { .. }
                            | Value::Natural(_)
                            | Value::List(_)
                            | Value::Record(_)
                    )
                {
                    return self.evaluate(&definition.body, &arguments);
                }
            } else {
                return self.evaluate(&definition.body, &[]);
            }
        }

        let count = arguments.len();
        let function = Neutral::Global(global.clone());
        let call = Value::Neutral(if arguments.is_empty() {
            function
        } else {
            Neutral::Apply {
                function: function.into(),
                arguments: arguments.into(),
            }
        });
        // A complete `SERVER` call, bound to the next local of its scope.
        if global.kind == GlobalKind::Function
            && let Some(effects) = self.2.borrow_mut().as_mut()
            && effects.served.get(&global.name) == Some(&count)
            && let Some(frame) = effects.frames.last_mut()
        {
            let level = frame.base + frame.calls.len();
            frame.calls.push(call);
            return Ok(fresh_local(level));
        }
        Ok(call)
    }

    /// Read back what `evaluate` makes, at `base`, with each `SERVER` call
    /// it makes bound first, in order: `MATCH call WITH [WHEN x THEN ...]`.
    pub fn read_back_scope(
        &self,
        base: usize,
        evaluate: impl FnOnce() -> Result<Value, EvaluationError>,
    ) -> Result<Term, EvaluationError> {
        if self.2.borrow().is_none() {
            return self.read_back(&evaluate()?, base);
        }
        let push = |frames: &mut Vec<Frame>| {
            frames.push(Frame {
                base,
                calls: Vec::new(),
            });
        };
        push(&mut self.2.borrow_mut().as_mut().expect("effects").frames);
        let value = evaluate();
        let frame = self
            .2
            .borrow_mut()
            .as_mut()
            .expect("effects")
            .frames
            .pop()
            .expect("the frame pushed");
        let value = value?;
        let mut term = self.read_back(&value, base + frame.calls.len())?;
        for (position, call) in frame.calls.iter().enumerate().rev() {
            term = Term::Match {
                subject: Box::new(self.read_back(call, base + position)?),
                cases: vec![Case {
                    pattern: Pattern::Binding,
                    result: term,
                }],
            };
        }
        Ok(term)
    }

    fn apply(&self, function: Value, argument: Value) -> Result<Value, EvaluationError> {
        match function {
            Value::Function(closure) => self.instantiate(&closure, argument),
            Value::Constructor { global, arguments } => {
                // `successor of` a number is the next number.
                if global.name == SUCCESSOR
                    && arguments.is_empty()
                    && let Value::Natural(number) = argument
                {
                    return number
                        .checked_add(1)
                        .map(Value::Natural)
                        .ok_or(EvaluationError::NaturalOverflow);
                }
                let mut arguments = arguments.to_vec();
                arguments.push(argument);
                Ok(Value::Constructor {
                    global,
                    arguments: arguments.into(),
                })
            }
            Value::Neutral(Neutral::Apply {
                function,
                arguments,
            }) => {
                let mut arguments = arguments.to_vec();
                arguments.push(argument);
                if let Neutral::Global(global) = function.as_ref() {
                    return self.evaluate_global(global, arguments);
                }
                Ok(Value::Neutral(Neutral::Apply {
                    function,
                    arguments: arguments.into(),
                }))
            }
            Value::Neutral(Neutral::Global(global)) => {
                self.evaluate_global(&global, vec![argument])
            }
            Value::Neutral(function) => Ok(Value::Neutral(Neutral::Apply {
                function: function.into(),
                arguments: vec![argument].into(),
            })),
            _ => Err(EvaluationError::ApplyNonFunction),
        }
    }

    fn evaluate_match(
        &self,
        subject: Value,
        cases: &[Case],
        environment: &[Value],
    ) -> Result<Value, EvaluationError> {
        if cases.is_empty() && matches!(subject, Value::Neutral(_)) {
            return Ok(Value::Neutral(Neutral::Match {
                subject: subject.into(),
                cases: Vec::new().into(),
                environment: Environment::new().into(),
            }));
        }

        for (case_index, case) in cases.iter().enumerate() {
            let mut bindings = Vec::new();
            let mut unknown = Vec::new();
            let mut matched =
                self.match_pattern(&case.pattern, &subject, &mut bindings, &mut unknown);
            // A `[ ]` literal's item type isn't known: the case is taken
            // only if its result doesn't use it.
            if matches!(matched, PatternMatch::Matched)
                && unknown.iter().any(|position| {
                    let index = bindings.len() - 1 - position;
                    super::implicit::reindex(
                        &case.result,
                        &|local| (local != index).then_some(local),
                        0,
                    )
                    .is_none()
                })
            {
                matched = PatternMatch::Blocked;
            }
            match matched {
                PatternMatch::Matched => {
                    let mut environment = environment.to_vec();
                    environment.extend(bindings);
                    return self.evaluate(&case.result, &environment);
                }
                PatternMatch::Mismatched => {}
                PatternMatch::Blocked => {
                    return Ok(Value::Neutral(Neutral::Match {
                        subject: subject.into(),
                        cases: cases[case_index..].to_vec().into(),
                        environment: environment.to_vec().into(),
                    }));
                }
            }
        }
        Err(EvaluationError::NoMatchingCase)
    }
}

impl Closure {
    /// Evaluate the body with its parameter bound to the supplied value.
    pub fn instantiate(&self, argument: Value) -> Result<Value, EvaluationError> {
        let mut environment = self.environment.clone();
        environment.push(argument);
        evaluate(&self.body, &environment)
    }
}

enum PatternMatch {
    Matched,
    Mismatched,
    Blocked,
}

/// Reify a value under the given number of enclosing binders.
pub fn read_back(value: &Value, depth: usize) -> Result<Term, EvaluationError> {
    Definitions::default().read_back(value, depth)
}

impl Definitions {
    fn match_pattern(
        &self,
        pattern: &Pattern,
        subject: &Value,
        bindings: &mut Environment,
        unknown: &mut Vec<usize>,
    ) -> PatternMatch {
        match pattern {
            Pattern::Binding => {
                bindings.push(subject.clone());
                PatternMatch::Matched
            }
            Pattern::Constructor {
                candidates,
                arguments: patterns,
                ..
            } => match subject.peeled().as_ref() {
                Value::Constructor { global, arguments }
                    if candidates.contains(&global.name) && patterns.len() == arguments.len() =>
                {
                    self.match_all(patterns.iter().zip(arguments.iter()), bindings, unknown)
                }
                Value::Neutral(_) => PatternMatch::Blocked,
                // A `[ ]` literal is taken apart as the list constructors,
                // though it doesn't say the item type they take: that
                // pattern must be a binding, which the case can't use.
                Value::List(elements) => {
                    let (constructor, rest) = match elements.split_first() {
                        None => (super::EMPTY_LIST, Vec::new()),
                        Some((first, _)) => (
                            super::LIST_CELL,
                            vec![first.clone(), Value::List(elements.rest())],
                        ),
                    };
                    if !candidates.iter().any(|candidate| candidate == constructor) {
                        return PatternMatch::Mismatched;
                    }
                    let Some((Pattern::Binding, patterns)) = patterns.split_first() else {
                        return PatternMatch::Blocked;
                    };
                    if patterns.len() != rest.len() {
                        return PatternMatch::Mismatched;
                    }
                    unknown.push(bindings.len());
                    bindings.push(Value::Type);
                    self.match_all(patterns.iter().zip(&rest), bindings, unknown)
                }
                _ => PatternMatch::Mismatched,
            },
            Pattern::Record { id, entries, .. } => match subject {
                Value::Record(values) => {
                    let Some(slots) = self.5.read(id, |layout| layout.taken.clone()) else {
                        return PatternMatch::Blocked;
                    };
                    let Some(arguments) = slots
                        .iter()
                        .map(|slot| values.get(*slot))
                        .collect::<Option<Vec<_>>>()
                    else {
                        return PatternMatch::Mismatched;
                    };
                    self.match_all(
                        Pattern::record_patterns(entries).zip(arguments),
                        bindings,
                        unknown,
                    )
                }
                Value::Neutral(_) => PatternMatch::Blocked,
                _ => PatternMatch::Mismatched,
            },
        }
    }

    fn match_all<'a>(
        &self,
        pairs: impl Iterator<Item = (&'a Pattern, &'a Value)>,
        bindings: &mut Environment,
        unknown: &mut Vec<usize>,
    ) -> PatternMatch {
        let mut result = PatternMatch::Matched;
        for (pattern, argument) in pairs {
            match self.match_pattern(pattern, argument, bindings, unknown) {
                PatternMatch::Matched => {}
                PatternMatch::Mismatched => return PatternMatch::Mismatched,
                PatternMatch::Blocked => result = PatternMatch::Blocked,
            }
        }
        result
    }

    /// A record type's fields read back under `depth` binders: each slot's
    /// type under the slots before it, and each default under the slots
    /// before its field.
    fn read_back_record_type(
        &self,
        environment: &[Value],
        fields: &[super::RecordField],
        depth: usize,
    ) -> Result<Vec<super::RecordField>, EvaluationError> {
        let mut environment = environment.to_vec();
        let mut slots = 0;
        let mut read = Vec::new();
        for field in fields {
            let default = field
                .default
                .as_ref()
                .map(|values| {
                    values
                        .iter()
                        .map(|value| {
                            self.read_back_scope(depth + slots, || {
                                self.evaluate(value, &environment)
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?;
            let mut types = Vec::new();
            for slot_type in &field.types {
                types.push(
                    self.read_back_scope(depth + slots, || self.evaluate(slot_type, &environment))?,
                );
                environment.push(fresh_local(depth + slots));
                slots += 1;
            }
            read.push(super::RecordField {
                name: field.name.clone(),
                types,
                default,
            });
        }
        Ok(read)
    }

    pub fn read_back(&self, value: &Value, depth: usize) -> Result<Term, EvaluationError> {
        deep(|| self.read_back_here(value, depth))
    }

    fn read_back_here(&self, value: &Value, depth: usize) -> Result<Term, EvaluationError> {
        Ok(match value {
            Value::Type => Term::Type,
            Value::Kind => Term::Kind,
            Value::FunctionType {
                quantity,
                parameter_type,
                result,
            } => Term::FunctionType {
                quantity: *quantity,
                parameter_type: Box::new(self.read_back(parameter_type, depth)?),
                result: self.read_back_closure(result, depth)?,
            },
            Value::Function(closure) => Term::Function {
                body: self.read_back_closure(closure, depth)?,
            },
            Value::Constructor { global, arguments } => {
                let term =
                    self.read_back_application(Term::Global(global.clone()), arguments, depth)?;
                // A closed list reads back as a literal, so `empty list of
                // (item)` and `[]` compare equal.
                match super::list_items(&term) {
                    Some(items) => Term::List(items.into_iter().cloned().collect()),
                    None => term,
                }
            }
            Value::Neutral(neutral) => self.read_back_neutral(neutral, depth)?,
            Value::List(elements) => Term::List(self.read_back_values(elements, depth)?),
            Value::Natural(number) => Term::Natural(*number),
            Value::Integer(number) => Term::Integer(*number),
            Value::Text(text) => Term::Text(text.clone()),
            Value::RecordType {
                environment,
                fields,
            } => Term::RecordType(self.read_back_record_type(environment, fields, depth)?),
            Value::Record(values) => Term::Fields(self.read_back_values(values, depth)?),
        })
    }

    fn read_back_closure(
        &self,
        closure: &Closure,
        depth: usize,
    ) -> Result<Box<Term>, EvaluationError> {
        self.read_back_scope(depth + 1, || self.instantiate(closure, fresh_local(depth)))
            .map(Box::new)
    }

    fn read_back_neutral(&self, neutral: &Neutral, depth: usize) -> Result<Term, EvaluationError> {
        Ok(match neutral {
            Neutral::Local(level) => Term::Local(Index(
                reverse_position(depth, level.0).ok_or(EvaluationError::UnboundLevel(*level))?,
            )),
            Neutral::Global(global) => Term::Global(global.clone()),
            Neutral::Apply {
                function,
                arguments,
            } => self.read_back_application(
                self.read_back_neutral(function, depth)?,
                arguments,
                depth,
            )?,
            Neutral::Match {
                subject,
                cases,
                environment,
            } => Term::Match {
                subject: Box::new(self.read_back(subject, depth)?),
                cases: cases
                    .iter()
                    .map(|case| self.read_back_case(case, environment, depth))
                    .collect::<Result<_, _>>()?,
            },
        })
    }

    fn read_back_case(
        &self,
        case: &Case,
        environment: &[Value],
        depth: usize,
    ) -> Result<Case, EvaluationError> {
        let mut environment = environment.to_vec();
        let mut result_depth = depth;
        bind_pattern_locals(&case.pattern, &mut environment, &mut result_depth);
        Ok(Case {
            pattern: case.pattern.clone(),
            result: self
                .read_back_scope(result_depth, || self.evaluate(&case.result, &environment))?,
        })
    }

    fn read_back_application(
        &self,
        function: Term,
        arguments: &[Value],
        depth: usize,
    ) -> Result<Term, EvaluationError> {
        if arguments.is_empty() {
            return Ok(function);
        }
        Ok(Term::Apply {
            function: Box::new(function),
            arguments: self.read_back_values(arguments, depth)?,
        })
    }

    fn read_back_values(
        &self,
        values: &[Value],
        depth: usize,
    ) -> Result<Vec<Term>, EvaluationError> {
        values
            .iter()
            .map(|value| self.read_back(value, depth))
            .collect()
    }
}

fn bind_pattern_locals(pattern: &Pattern, environment: &mut Environment, depth: &mut usize) {
    match pattern {
        Pattern::Binding => {
            environment.push(fresh_local(*depth));
            *depth += 1;
        }
        Pattern::Constructor { arguments, .. } => {
            for argument in arguments {
                bind_pattern_locals(argument, environment, depth);
            }
        }
        Pattern::Record { entries, .. } => {
            for pattern in Pattern::record_patterns(entries) {
                bind_pattern_locals(pattern, environment, depth);
            }
        }
    }
}

pub(super) fn reverse_position(length: usize, position: usize) -> Option<usize> {
    length.checked_sub(1)?.checked_sub(position)
}

pub(super) fn fresh_local(depth: usize) -> Value {
    Value::Neutral(Neutral::Local(Level(depth)))
}

/// Normalize an open term with the given number of enclosing binders.
pub fn normalize(term: &Term, depth: usize) -> Result<Term, EvaluationError> {
    let environment: Environment = (0..depth).map(fresh_local).collect();
    read_back(&evaluate(term, &environment)?, depth)
}

/// Compare beta-normal forms in the same local scope.
pub fn convertible(left: &Term, right: &Term, depth: usize) -> Result<bool, EvaluationError> {
    Ok(normalize(left, depth)? == normalize(right, depth)?)
}

/// Runs `step` with room on the stack, growing it on the heap when little
/// is left, as rustc does. Evaluation recurses once per list item that a
/// function walks and once per call it nests, so a long list in a config
/// would otherwise overflow the stack. Where the stack can't be measured,
/// as on wasm, `step` simply runs.
pub(crate) fn deep<T>(step: impl FnOnce() -> T) -> T {
    const LEFT: usize = 256 * 1024;
    const GROWN: usize = 4 * 1024 * 1024;
    stacker::maybe_grow(LEFT, GROWN, step)
}
