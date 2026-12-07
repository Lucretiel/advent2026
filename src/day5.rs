use std::{collections::HashSet, fmt::NumBuffer};

use ascii_digit::AsciiDigit;
use nom::{
    Parser,
    branch::alt,
    character::complete::{char, multispace0},
    combinator::{eof, success},
    error::{ErrorKind, ParseError},
};

use nom_supreme::{
    ParserExt, error::ErrorTree, final_parser::final_parser, multi::collect_separated_terminated,
    tag::complete::tag,
};

use crate::library::{Definitely, ITResult};

#[derive(Debug, Clone, Copy)]
enum Button {
    Append(AsciiDigit),
    Mul(AsciiDigit),
    Div(AsciiDigit),
    Convert(AsciiDigit, AsciiDigit),
    Octal,
    Backspace,
}

impl Button {
    pub fn apply(&self, state: i64) -> i64 {
        match *self {
            Self::Append(digit) => state * 10 + digit.value() as i64,
            Self::Mul(digit) => state * digit.value() as i64,
            Self::Div(digit) => state / digit.value() as i64,
            Self::Convert(from, to) => {
                let mut buffer = NumBuffer::new();
                let repr = state.format_into(&mut buffer);
                let from = from.as_char();
                let to = to.as_char();
                let mut buffer = [0; 4];
                let to = to.encode_utf8(&mut buffer);
                let changed = repr.replace(from, to);
                changed.parse().expect("digit to digit conversion")
            }
            Self::Octal => {
                let fmt = format!("{state:o}");
                fmt.parse().expect("octal is all digits")
            }
            Self::Backspace => state / 10,
        }
    }
}

fn parse_digit(input: &str) -> ITResult<&str, AsciiDigit> {
    let mut chars = input.chars();

    chars
        .next()
        .and_then(|c| AsciiDigit::from_char(c))
        .map(|digit| (chars.as_str(), digit))
        .ok_or_else(|| nom::Err::Error(ParseError::from_error_kind(input, ErrorKind::Digit)))
}

fn parse_button(input: &str) -> ITResult<&str, Button> {
    alt((
        parse_digit
            .context("digit")
            .preceded_by(char('*'))
            .map(Button::Mul)
            .context("mul"),
        parse_digit
            .context("digit")
            .preceded_by(char('/'))
            .map(Button::Div)
            .context("div"),
        parse_digit
            .context("first digit")
            .terminated(tag("->").context("arrow"))
            .and(parse_digit.context("second digit"))
            .map(|(a, b)| Button::Convert(a, b))
            .context("convert"),
        parse_digit.map(Button::Append).context("append"),
        tag("oct").value(Button::Octal).context("oct"),
        tag("bksp").value(Button::Backspace).context("backspace"),
    ))
    .context("content")
    .preceded_by(char('['))
    .terminated(char(']'))
    .parse(input)
}

#[derive(Debug)]
pub struct Input {
    buttons: Vec<Button>,
}

fn parse_input(input: &str) -> ITResult<&str, Input> {
    collect_separated_terminated(
        parse_button.context("button").terminated(multispace0),
        success(()),
        eof,
    )
    .map(|buttons| Input { buttons })
    .parse(input)
}

impl TryFrom<&str> for Input {
    type Error = ErrorTree<nom_supreme::final_parser::Location>;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        final_parser(parse_input)(value)
    }
}

pub fn part1(input: Input) -> Definitely<i64> {
    let mut states = HashSet::from([0]);

    let state = 0;
    for b1 in &input.buttons {
        let state = b1.apply(state);
        states.insert(state);
        for b2 in &input.buttons {
            let state = b2.apply(state);
            states.insert(state);
            for b3 in &input.buttons {
                let state = b3.apply(state);
                states.insert(state);
            }
        }
    }

    Ok(states.iter().sum())
}

fn explore_from(
    buttons: &[Button],
    state: i64,
    seen: &mut HashSet<i64>,
    buffer: &mut NumBuffer<i64>,
) {
    for button in buttons {
        let new_state = button.apply(state);
        let formatted = new_state.format_into(buffer);
        if formatted.len() <= 4 {
            if seen.insert(new_state) {
                explore_from(buttons, new_state, seen, buffer);
            }
        }
    }
}

pub fn part2(input: Input) -> Definitely<i64> {
    let mut states = HashSet::new();
    let mut buffer = NumBuffer::new();

    explore_from(&input.buttons, 0, &mut states, &mut buffer);

    Ok(states.iter().copied().sum())
}
