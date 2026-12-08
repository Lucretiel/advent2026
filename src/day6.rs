use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::hash::{BuildHasherDefault, DefaultHasher};
use std::iter;

use anyhow::Context;
use gridly::location::{Column, Location, Row};
use itertools::Itertools;

use crate::library::{self, IterExt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct LightID {
    raw: i32,
}

type LightSet = HashSet<LightID, BuildHasherDefault<DefaultHasher>>;
type LightMap<T> = HashMap<LightID, T, BuildHasherDefault<DefaultHasher>>;
type LightGraph = LightMap<LightSet>;

#[derive(Debug, Default)]
pub struct Input {
    connections: LightGraph,
}

static EMPTY: LightSet = LightSet::with_hasher(BuildHasherDefault::new());

impl Input {
    pub fn get(&self, id: LightID) -> &LightSet {
        self.connections.get(&id).unwrap_or(&EMPTY)
    }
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
    seen: LightSet,
    frontier: LightSet,
}

impl SearchState {
    pub fn new(initial: LightID) -> Self {
        Self {
            seen: HashSet::default(),
            frontier: HashSet::from_iter([initial]),
        }
    }

    pub fn step(&mut self, input: &Input) {
        self.seen.extend(self.frontier.iter().copied());

        self.frontier = self
            .frontier
            .iter()
            .copied()
            .map(|id| input.get(id))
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
        corners.iter_mut().for_each(|state| state.step(&input));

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

fn find_initial_edge(input: &Input) -> anyhow::Result<Vec<LightID>> {
    let (&corner, _) = input
        .connections
        .iter()
        .find(|&(_, neighbors)| neighbors.len() == 2)
        .context("no corners in graph")?;

    let mut reverse_links: HashMap<LightID, LightID> = HashMap::from([(corner, corner)]);
    let mut frontier = HashSet::from([corner]);

    loop {
        let mut new_frontier = HashSet::new();

        for &cell in &frontier {
            let neighbors = input.get(cell);
            if neighbors.len() == 2 {
                return Ok(iter::successors(Some(cell), |state| {
                    reverse_links
                        .get(&state)
                        .copied()
                        .filter(|next| next != state)
                })
                .collect_vec());
            }

            for &next_cell in neighbors {
                let Entry::Vacant(entry) = reverse_links.entry(next_cell) else {
                    continue;
                };
                entry.insert(cell);
                new_frontier.insert(next_cell);
            }
        }

        anyhow::ensure!(!new_frontier.is_empty(), "didn't find other corner");
        frontier = new_frontier;
    }
}

pub fn part2(input: Input) -> anyhow::Result<!> {
    // Steps:
    // - Find a corner
    // - trace a path to an arbitrary other corner
    // - call that row 1
    // - trace downward to unseen cells
    let edge = find_initial_edge(&input).context("failed to find initial edge")?;
    let mut seen: LightSet = edge.iter().copied().collect();
    let mut edges: Vec<Vec<LightID>> = Vec::from([edge]);

    loop {
        let back_edge = edges.last().unwrap();
        let mut new_edge = Vec::with_capacity(back_edge.len());

        for &cell in back_edge {
            let neighbor = match input
                .get(cell)
                .iter()
                .filter(|neighor| !seen.contains(neighor))
                .copied()
                .at_most_one()
                .map_err(|_| anyhow::anyhow!("invalid graph topology"))?
            {
                Some(neighbor) => neighbor,
                None => continue,
            };

            new_edge.push(neighbor);
            seen.insert(neighbor);
        }

        if new_edge.is_empty() {
            break;
        } else if new_edge.len() != back_edge.len() {
            anyhow::bail!("invalid row length")
        } else {
            edges.push(new_edge);
        }
    }

    // We now have a complete square. Convert to a map of locations.
    let locations: LightMap<Location> =
        library::nested_iter_with_locations(Location::zero(), edges)
            .map(|(location, id)| (id, location))
            .collect();

    anyhow::bail!("Finish the linear algebra")
}
