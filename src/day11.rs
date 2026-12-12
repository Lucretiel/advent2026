use std::{array, collections::HashSet};

use nom::{
    Parser,
    branch::alt,
    character::complete::{char, digit1, multispace0},
    combinator::{eof, success},
};
use nom_supreme::{
    ParserExt, error::ErrorTree, final_parser::final_parser, multi::collect_separated_terminated,
    tag::complete::tag,
};

use crate::{
    library::{Definitely, ITResult},
    parser,
};

fn parse_number(input: &str) -> ITResult<&str, i64> {
    digit1
        .opt_preceded_by(char('-'))
        .recognize()
        .parse_from_str_cut()
        .parse(input)
}

#[derive(Debug, Clone, Copy, Default)]
struct Transform {
    offset: i64,
    negate: bool,
}

impl Transform {
    pub fn apply(&self, input: i64) -> i64 {
        self.offset + if self.negate { -input } else { input }
    }

    pub fn reverse(&self, output: i64) -> i64 {
        let value = output - self.offset;
        if self.negate { -value } else { value }
    }

    pub fn merge(&self, next: &Self) -> Self {
        Self {
            negate: self.negate ^ next.negate,
            offset: next.offset
                + if next.negate {
                    -self.offset
                } else {
                    self.offset
                },
        }
    }
}

fn parse_transform(input: &str) -> ITResult<&str, Transform> {
    alt((
        parse_number
            .preceded_by(tag("acc + "))
            .map(|value| (value, false)),
        parse_number
            .terminated(tag(" - acc"))
            .map(|value| (value, true)),
    ))
    .map(|(offset, negate)| Transform { offset, negate })
    .parse(input)
}

#[derive(Debug, Clone, Copy)]

enum Condition {
    LessThan(i64),
    GreaterThan(i64),
}

impl Condition {
    pub fn check(&self, input: i64) -> bool {
        match *self {
            Condition::LessThan(max) => input < max,
            Condition::GreaterThan(min) => input > min,
        }
    }
}

fn parse_condition(input: &str) -> ITResult<&str, Condition> {
    alt((
        parse_number.preceded_by(tag("< ")).map(Condition::LessThan),
        parse_number
            .preceded_by(tag("> "))
            .map(Condition::GreaterThan),
    ))
    .preceded_by(tag("if acc "))
    .parse(input)
}

#[derive(Debug, Clone, Copy)]
enum ReverseOutcome {
    Emtpy,
    Single(i64),
    Pair([i64; 2]),
}

impl IntoIterator for ReverseOutcome {
    type IntoIter = array::IntoIter<i64, 2>;
    type Item = i64;

    fn into_iter(self) -> Self::IntoIter {
        let (array, skip) = match self {
            ReverseOutcome::Emtpy => ([0, 0], 2),
            ReverseOutcome::Single(value) => ([0, value], 1),
            ReverseOutcome::Pair(array) => (array, 0),
        };

        let mut iter = array.into_iter();
        iter.by_ref().take(skip).for_each(|_| {});
        iter
    }
}

#[derive(Debug, Clone, Copy)]
struct Instruction {
    transform: Transform,
    condition: Option<Condition>,
}

impl Instruction {
    pub fn apply(&self, input: i64) -> i64 {
        if self.condition.is_none_or(|cond| cond.check(input)) {
            self.transform.apply(input)
        } else {
            input
        }
    }

    pub fn reverse(&self, output: i64) -> ReverseOutcome {
        let input = self.transform.reverse(output);

        match self.condition {
            None => ReverseOutcome::Single(input),

            // Logic: if the candidate input passes the check, it can produce
            // this output. If the given output FAILS the check, it gets passed
            // through unchanged.
            Some(cond) => match (cond.check(input), !cond.check(output)) {
                (false, false) => ReverseOutcome::Emtpy,
                (true, false) => ReverseOutcome::Single(input),
                (false, true) => ReverseOutcome::Single(output),
                (true, true) => ReverseOutcome::Pair([input, output]),
            },
        }
    }
}

fn parse_instruction(input: &str) -> ITResult<&str, Instruction> {
    parser! {
        tag("acc = "),
        parse_transform => transform,
        parse_condition.cut().preceded_by(char(' ')).opt() => condition;
        Instruction { transform, condition }
    }
    .parse(input)
}

#[derive(Debug)]
pub struct Input {
    instructions: Vec<Instruction>,
}

fn parse_input(input: &str) -> ITResult<&str, Input> {
    collect_separated_terminated(parse_instruction.terminated(multispace0), success(()), eof)
        .map(|instructions| Input { instructions })
        .parse(input)
}

impl TryFrom<&str> for Input {
    type Error = ErrorTree<nom_supreme::final_parser::Location>;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        final_parser(parse_input)(value)
    }
}

pub fn part1(input: Input) -> Definitely<i64> {
    Ok(input
        .instructions
        .iter()
        .fold(2026, |acc, inst| inst.apply(acc)))
}

pub fn part2(input: Input) -> Definitely<usize> {
    let mut state = HashSet::from([2026]);

    for (i, instruction) in input.instructions.iter().rev().enumerate() {
        let mut new_state = HashSet::with_capacity(state.capacity());

        new_state.extend(state.iter().flat_map(|&out| instruction.reverse(out)));

        state = new_state;

        eprintln!(
            "{i}/{total}: {}",
            state.len(),
            total = input.instructions.len()
        );
    }

    Ok(state.len())
}
