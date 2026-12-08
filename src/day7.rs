use std::{
    collections::{HashMap, hash_map::Entry},
    fmt::Display,
    rc::Rc,
};

use anyhow::{Context, anyhow};
use gridly::{
    location::{Column, Location, LocationLike, Row},
    vector::{Columns, Rows, Vector, VectorLike},
};
use lazy_format::lazy_format;
use nom::{
    Parser,
    branch::alt,
    character::complete::{alpha1, char, digit1, multispace0},
    combinator::{eof, success},
};
use nom_supreme::{
    ParserExt, error::ErrorTree, final_parser::final_parser, multi::collect_separated_terminated,
    tag::complete::tag,
};

use crate::{
    library::{
        ITResult,
        dynamic::{self, TaskInterrupt},
    },
    parser,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Place<'a> {
    name: &'a str,
}

impl<'a> Place<'a> {
    pub const fn new(name: &'a str) -> Self {
        Self { name }
    }
}

const SHOVEL: Place = Place::new("SHOVEL");
const PLACE_X: Place = Place::new("X");

fn parse_place(input: &str) -> ITResult<&str, Place<'_>> {
    alpha1.map(Place::new).parse(input)
}

fn parse_pair<'a, R, C>(
    mut item: impl Parser<&'a str, isize, ErrorTree<&'a str>>,
    row: impl Fn(isize) -> R,
    column: impl Fn(isize) -> C,
) -> impl Parser<&'a str, (R, C), ErrorTree<&'a str>> {
    parser! {
        item => left,
        char(','),
        item => right;
        (row(left), column(right))
    }
}

fn parse_location(input: &str) -> ITResult<&str, Location> {
    parse_pair(digit1.parse_from_str_cut(), Row, Column)
        .map(|coords| coords.as_location())
        .parse(input)
}

fn parse_vector(input: &str) -> ITResult<&str, Vector> {
    parse_pair(
        digit1
            .context("numeric")
            .preceded_by(alt((char('-'), char('+'))))
            .recognize()
            .parse_from_str_cut()
            .context("component"),
        Rows,
        Columns,
    )
    .map(|coords| coords.as_vector())
    .parse(input)
}

#[derive(Debug, Clone)]
enum Directive<'a> {
    Absolute(Place<'a>, Location),
    Relative(Place<'a>, Vector, Place<'a>),
    Between(Place<'a>, Place<'a>, Place<'a>),
}

impl<'a> Directive<'a> {
    pub fn try_resolve(&self, map: &HashMap<Place<'a>, Location>) -> Option<(Place<'a>, Location)> {
        match *self {
            Directive::Absolute(place, location) => Some((place, location)),

            Directive::Relative(start, vector, end) => match map.get(&start) {
                Some(&start) => Some((end, start + vector)),
                None => match map.get(&end) {
                    Some(&end) => Some((start, end - vector)),
                    None => None,
                },
            },
            Directive::Between(start, mid, end) => {
                match (map.get(&start), map.get(&mid), map.get(&end)) {
                    (Some(_), Some(_), Some(_)) => None,
                    (Some(&start), Some(&mid), None) => Some((end, mid + (mid - start))),
                    (Some(&start), None, Some(&end)) => Some((mid, start + half(end - start))),
                    (None, Some(&mid), Some(&end)) => Some((start, mid + (mid - end))),
                    _ => None,
                }
            }
        }
    }

    pub fn use_each_places(&self, mut op: impl FnMut(Place<'a>)) {
        match *self {
            Self::Absolute(place, _) => op(place),
            Self::Relative(start, _, end) => {
                op(start);
                op(end);
            }
            Self::Between(start, mid, end) => {
                op(start);
                op(mid);
                op(end);
            }
        }
    }
}

const fn half(v: Vector) -> Vector {
    Vector {
        rows: Rows(v.rows.0 / 2),
        columns: Columns(v.columns.0 / 2),
    }
}

fn resolve_all_directives<'a>(
    directives: impl IntoIterator<Item = Directive<'a>>,
) -> HashMap<Place<'a>, Location> {
    let directives = directives.into_iter();
    let mut map: HashMap<Place<'a>, Location> = HashMap::with_capacity(directives.size_hint().0);
    let mut unresolved: HashMap<Place<'a>, Vec<Rc<Directive<'a>>>> = HashMap::new();

    for directive in directives {
        let Some((place, location)) = directive.try_resolve(&map) else {
            let directive = Rc::new(directive);
            directive.use_each_places(|place| {
                if !map.contains_key(&place) {
                    unresolved.entry(place).or_default().push(directive.clone())
                }
            });
            continue;
        };

        match map.entry(place) {
            Entry::Occupied(entry) => continue,
            Entry::Vacant(entry) => entry.insert(location),
        };

        let mut newly_resolved = Vec::from([place]);
    }

    todo!()
}

fn parse_directive(input: &str) -> ITResult<&str, (Place<'_>, Directive<'_>)> {
    parser! {
        parse_place.context("root") => place,
        tag(" is "),
        alt((
            parser! {
                tag("at "),
                parse_location => loc;
                Directive::Absolute(loc)
            }.context("absolute"),
            parser! {
                parse_vector.context("vector") => v,
                tag(" from "),
                parse_place.context("target") => p;
                Directive::Relative(p, v)
            }.context("relative"),
            parser! {
                tag("between "),
                parse_place.context("first") => first,
                tag(" and "),
                parse_place.context("second") => second;
                Directive::Between(first, second)
            }.context("between"),
        )) => directive;
        (place, directive)
    }
    .parse(input)
}

#[derive(Debug)]
pub struct Input<'a> {
    directives: HashMap<Place<'a>, Directive<'a>>,
}

fn parse_input(input: &str) -> ITResult<&str, Input<'_>> {
    collect_separated_terminated(parse_directive.terminated(multispace0), success(()), eof)
        .map(|directives| Input { directives })
        .parse(input)
}

impl<'a> TryFrom<&'a str> for Input<'a> {
    type Error = ErrorTree<nom_supreme::final_parser::Location>;

    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        final_parser(parse_input)(value)
    }
}

impl<'a> dynamic::StatelessTask<Place<'a>, Location, anyhow::Error> for Input<'a> {
    fn solve<'sub>(
        &self,
        goal: &Place<'a>,
        subtasker: &'sub impl dynamic::Subtask<Place<'a>, Location>,
    ) -> Result<Location, dynamic::TaskInterrupt<'sub, Place<'a>, anyhow::Error>> {
        Ok(
            match *self
                .directives
                .get(goal)
                .context("unrecognized goal")
                .map_err(TaskInterrupt::Error)?
            {
                Directive::Absolute(location) => location,
                Directive::Relative(place, vector) => *subtasker.solve(place)? + vector,
                Directive::Between(left, right) => {
                    let &loc1 = subtasker.solve(left)?;
                    let &loc2 = subtasker.solve(right)?;
                    let vec = loc2 - loc1;
                    // Gridly doesn't have scalar division yet
                    let half = Vector {
                        rows: Rows(vec.rows.0 / 2),
                        columns: Columns(vec.columns.0 / 2),
                    };
                    loc1 + half
                }
                Directive::Pointing(start, midpoint) => {
                    let &start = subtasker.solve(start)?;
                    let &midpoint = subtasker.solve(midpoint)?;
                    let vec = midpoint - start;
                    midpoint + vec
                }
            },
        )
    }
}

fn solve(input: &Input<'_>, target: Place<'static>) -> anyhow::Result<impl Display + use<>> {
    dynamic::execute(target, input, HashMap::new())
        .map(|location| {
            lazy_format!(
                "{row},{column}",
                row = location.row.0,
                column = location.column.0
            )
        })
        .map_err(|_| anyhow!("failed to solve"))
}

pub fn part1(input: Input) -> anyhow::Result<impl Display> {
    solve(&input, SHOVEL)
}

#[derive(Debug)]
struct AllDirectives<'a> {
    directives: HashMap<Place<'a>, Vec<Directive<'a>>>,
}

impl<'a> AllDirectives<'a> {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            directives: HashMap::with_capacity(capacity),
        }
    }

    pub fn add(&mut self, root: Place<'a>, directive: Directive<'a>) {
        self.directives.entry(root).or_default().push(directive);
    }

    pub fn get(&self, place: Place<'a>) -> &[Directive<'a>] {
        self.directives
            .get(&place)
            .map(|d| d.as_slice())
            .unwrap_or_default()
    }
}

pub fn part2(input: Input<'_>) -> anyhow::Result<!> {
    let mut all_directives: AllDirectives<'_> =
        AllDirectives::with_capacity(input.directives.len());

    for (root, directive) in input.directives {
        match &directive {
            Directive::Absolute(_) => {}
            Directive::Relative(place, vector) => {
                all_directives.add(*place, Directive::Relative(root, vector.reverse()))
            }
            Directive::Between(left, right) => {
                all_directives.add(*left, Directive::Pointing(*right, root));
                all_directives.add(*right, Directive::Pointing(*left, root));
            }
            Directive::Pointing(start, midpoint) => {
                all_directives.add(*start, Directive::Pointing(root, *midpoint));
                all_directives.add(*midpoint, Directive::Between(*start, root));
            }
        }
        all_directives.add(root, directive);
    }

    let mut resolved: HashMap<Place<'_>, Location> = HashMap::new();
    let mut stack = Vec::from([PLACE_X]);

    while let Some(goal) = stack.pop() {
        if resolved.contains_key(&goal) {
            continue;
        }

        let directives = all_directives.get(goal);
    }

    anyhow::bail!("NOPE")
}
