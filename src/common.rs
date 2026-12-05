use enum_map::Enum;
use nom::Parser as _;
use nom::branch::alt;
use nom::character::complete::char;
use nom_supreme::ParserExt as _;

use crate::library::ITResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[repr(i8)]
pub enum Color {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Violet,
}

pub fn parse_color(input: &str) -> ITResult<&str, Color> {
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
