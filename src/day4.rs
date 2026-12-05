use std::iter;

use itertools::Itertools;
use nom::{
    Parser as _,
    branch::alt,
    character::complete::{char, multispace1},
    combinator::{eof, success},
};
use nom_supreme::{
    ParserExt as _, error::ErrorTree, final_parser::final_parser,
    multi::collect_separated_terminated,
};

use crate::{
    common::{Color, parse_color},
    library::{Definitely, ITResult},
};

#[derive(Debug, Clone, Copy)]
enum Element {
    Color(Color),
    Unknown,
}

impl Element {
    pub fn color(self) -> Option<Color> {
        match self {
            Self::Color(color) => Some(color),
            Self::Unknown => None,
        }
    }

    pub fn attempt(&mut self, target: Color) -> bool {
        match *self {
            Self::Color(color) => target == color,
            Self::Unknown => {
                *self = Element::Color(target);
                true
            }
        }
    }
}

fn parse_element(input: &str) -> ITResult<&str, Element> {
    alt((
        parse_color.map(Element::Color),
        char('?').value(Element::Unknown),
    ))
    .parse(input)
}

#[derive(Debug, Default)]
struct Barcode {
    elements: Vec<Element>,
}

impl Extend<Element> for Barcode {
    fn extend<I: IntoIterator<Item = Element>>(&mut self, iter: I) {
        self.elements.extend(iter);
    }
}

#[derive(Debug)]
pub struct Input {
    codes: Vec<Barcode>,
}

fn parse_input(input: &str) -> ITResult<&str, Input> {
    collect_separated_terminated(
        collect_separated_terminated(parse_element, success(()), multispace1.or(eof)),
        success(()),
        eof,
    )
    .map(|codes| Input { codes })
    .parse(input)
}

impl TryFrom<&str> for Input {
    type Error = ErrorTree<nom_supreme::final_parser::Location>;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        final_parser(parse_input)(value)
    }
}

fn program_length(code: &Barcode) -> usize {
    (1..code.elements.len())
        .find(|&candidate_length| {
            let mut program = iter::repeat(Element::Unknown)
                .take(candidate_length)
                .collect_vec();

            code.elements
                .iter()
                .copied()
                .enumerate()
                .filter_map(|(i, item)| item.color().map(|color| (i, color)))
                .map(|(i, item)| (i % candidate_length, item))
                .all(|(instruction_index, code_color)| {
                    program[instruction_index].attempt(code_color)
                })
        })
        .unwrap_or(code.elements.len())
}

pub fn part1(input: Input) -> Definitely<usize> {
    Ok(input.codes.iter().map(|code| program_length(code)).sum())
}

pub fn part2(input: Input) -> Definitely<usize> {
    let code = Barcode {
        elements: input
            .codes
            .iter()
            .flat_map(|code| &code.elements)
            .copied()
            .collect(),
    };

    Ok(program_length(&code))
}
