use std::num::NonZeroUsize;

use anyhow::Context;
use nom::{
    Parser as _,
    character::complete::{digit1, multispace0},
    combinator::{eof, success},
};
use nom_supreme::{
    ParserExt as _, error::ErrorTree, final_parser::final_parser,
    multi::collect_separated_terminated,
};

use crate::library::{ITResult, counter::Counter};

#[derive(Debug)]
pub struct Input {
    ids: Counter<i64>,
}

fn parse_id(input: &str) -> ITResult<&str, i64> {
    digit1.parse_from_str_cut().parse(input)
}

fn parse_input(input: &str) -> ITResult<&str, Input> {
    collect_separated_terminated(parse_id.terminated(multispace0), success(()), eof)
        .map(|ids| Input { ids })
        .parse(input)
}

impl TryFrom<&str> for Input {
    type Error = ErrorTree<nom_supreme::final_parser::Location>;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        final_parser(parse_input)(value)
    }
}

pub fn solve(
    input: Input,
    select: impl Fn(&Counter<i64>) -> Option<[(&i64, NonZeroUsize); 3]>,
) -> anyhow::Result<i64> {
    select(&input.ids)
        .context("less than 3 unique ids")
        .map(|[(&a, _), (&b, _), (&c, _)]| a * b * c)
}

pub fn part1(input: Input) -> anyhow::Result<i64> {
    solve(input, |counts| counts.top())
}

pub fn part2(input: Input) -> anyhow::Result<i64> {
    solve(input, |counts| counts.bottom())
}
