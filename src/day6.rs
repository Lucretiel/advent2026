use std::collections::{HashMap, HashSet, hash_map::Entry};

use anyhow::Context;
use nom::{
    Parser as _,
    character::complete::{char, digit1, multispace1},
    combinator::{eof, success},
};
use nom_supreme::{
    ParserExt as _,
    error::ErrorTree,
    final_parser::final_parser,
    multi::{collect_separated_terminated, parse_separated_terminated},
};

use crate::library::ITResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct LightID {
    raw: i32,
}

type LightMap = HashMap<LightID, HashSet<LightID>>;

#[derive(Debug, Default)]
pub struct Input {
    connections: LightMap,
}

impl TryFrom<&str> for Input {
    type Error = anyhow::Error;

    fn try_from(value: &str) -> anyhow::Result<Self> {
        let mut this = Self::default();

        for (i, line) in value.lines().enumerate() {
            let (left, tail) = line
                .split_once('-')
                .with_context(|| format!("missing dash on line {}", i + 1))?;
            let left = left
                .parse()
                .map(|raw| LightID { raw })
                .with_context(|| format!("failed to parse {left} as a number on line {}", i + 1))?;
            for right in tail.split(',') {
                let right = right.parse().map(|raw| LightID { raw }).with_context(|| {
                    format!("failed to parse {right} as a number on line {}", i + 1)
                })?;

                this.connections.entry(left).or_default().insert(right);
                this.connections.entry(right).or_default().insert(left);
            }
        }

        Ok(this)
    }
}

struct SearchState {
    seen: HashSet<LightID>,
    frontier: HashSet<LightID>,
}

impl SearchState {
    pub fn new(initial: LightID) -> Self {
        Self {
            seen: HashSet::new(),
            frontier: HashSet::from([initial]),
        }
    }

    pub fn step(&mut self, connections: &HashMap<LightID, HashSet<LightID>>) {
        self.seen.extend(self.frontier.iter().copied());

        self.frontier = self
            .frontier
            .iter()
            .filter_map(|id| connections.get(id))
            .flatten()
            .copied()
            .filter(|neighbor| !self.seen.contains(neighbor))
            .collect();
    }
}

pub fn part1(input: Input) -> anyhow::Result<i32> {
    // The system is known to be a square. Identify the corners, then trace
    // from each corner until you find the space held by all four.

    let mut corners: Vec<SearchState> = input
        .connections
        .iter()
        .filter(|&(_, neighbors)| neighbors.len() == 2)
        .map(|(&id, _)| SearchState::new(id))
        .collect();

    while corners.iter().all(|corner| !corner.frontier.is_empty()) {
        corners
            .iter_mut()
            .for_each(|state| state.step(&input.connections));

        let (root, others) = corners.split_first().unwrap();

        if let Some(center) = root.frontier.iter().find(|candidate| {
            others
                .iter()
                .all(|state| state.frontier.contains(candidate))
        }) {
            return Ok(center.raw);
        }
    }

    anyhow::bail!("no center cell found")
}

pub fn part2(input: Input) -> anyhow::Result<!> {
    anyhow::bail!("not implemented yet")
}
