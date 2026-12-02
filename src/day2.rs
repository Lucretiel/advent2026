use enum_map::Enum;
use nom::{
    Parser,
    branch::alt,
    character::complete::{char, multispace0},
    combinator::{eof, success},
};
use nom_supreme::{
    ParserExt, error::ErrorTree, final_parser::final_parser, multi::collect_separated_terminated,
};

use crate::library::{ITResult, counter::EnumCounter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[repr(i8)]
enum Color {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Violet,
}

impl Color {
    #[inline]
    #[must_use]
    pub const fn value(self) -> i64 {
        self as i8 as i64
    }

    pub const fn distance_to(self, dest: Self) -> i64 {
        let this = self.value();
        let dest = dest.value();
        let steps = dest - this;
        (steps - 1).rem_euclid(6) + 1
    }

    pub const fn from_distance(position: i64) -> Self {
        use Color::*;

        match position.rem_euclid(6) {
            0 => Red,
            1 => Orange,
            2 => Yellow,
            3 => Green,
            4 => Blue,
            5 => Violet,
            _ => unreachable!(),
        }
    }
}

fn parse_color(input: &str) -> ITResult<&str, Color> {
    use Color::*;

    alt((
        char('r').value(Red),
        char('o').value(Orange),
        char('y').value(Yellow),
        char('g').value(Green),
        char('b').value(Blue),
        char('v').value(Violet),
    ))
    .parse(input)
}

#[derive(Debug)]
pub struct Input {
    program: Vec<Color>,
}

fn parse_input(input: &str) -> ITResult<&str, Input> {
    collect_separated_terminated(parse_color, success(()), eof.preceded_by(multispace0))
        .map(|program| Input { program })
        .parse(input)
}

impl TryFrom<&str> for Input {
    type Error = ErrorTree<nom_supreme::final_parser::Location>;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        final_parser(parse_input)(value)
    }
}

pub fn part1(input: Input) -> Result<i64, !> {
    Ok(input.program.iter().fold(0, |distance, &next| {
        let position = Color::from_distance(distance);
        distance + position.distance_to(next)
    }))
}

pub fn part2(input: Input) -> Result<i64, !> {
    use Color::*;

    let stepset: EnumCounter<Color> = input.program.iter().copied().collect();

    Ok([Red, Violet, Blue, Green, Yellow, Orange]
        .iter()
        .copied()
        .map(|dest| (stepset.get(&dest), dest))
        .fold(0, |distance, (count, target)| {
            let position = Color::from_distance(distance);
            match count.checked_sub(1) {
                None => distance,
                Some(long_steps) => {
                    distance + position.distance_to(target) + (long_steps as i64 * 6)
                }
            }
        }))
}
