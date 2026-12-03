use std::collections::{BTreeMap, BTreeSet, HashSet};

use std::ops::Bound::{Excluded, Unbounded};

use gridly::location::{Column, Component, Location, LocationLike, Row};
use gridly::vector::VectorLike;

use crate::library::{Definitely, IterExt};

#[derive(Debug)]
pub struct Input {
    trees: HashSet<Location>,
}

impl From<&str> for Input {
    fn from(value: &str) -> Self {
        let trees = value
            .trim()
            .lines()
            .with_rows(Row(0))
            .flat_map(|(row, line)| {
                line.chars()
                    .with_columns(Column(0))
                    .filter(|&(_, cell)| cell == '#')
                    .map(move |(col, _)| Location::new(row, col))
            })
            .collect();

        Self { trees }
    }
}

struct GroupedTrees<C: Component> {
    trees: BTreeMap<C, BTreeSet<C::Converse>>,
}

impl<C: Component> GroupedTrees<C> {
    pub fn new() -> Self {
        Self {
            trees: BTreeMap::new(),
        }
    }

    pub fn from_trees(trees: &HashSet<Location>) -> Self {
        trees.iter().copied().collect()
    }

    /// Get the latter neighbors from the root location. For instance,
    /// given location (2, 3), this might return (2, 4) and (2, 9).
    pub fn latter_neighbors(&self, root: &Location) -> impl Iterator<Item = C::Converse> + Clone {
        // For simplicity we word things as row/column, but it's all generic
        let row: C = root.get_component();
        let column: C::Converse = root.get_component();

        self.trees
            .get(&row)
            .map(|row| row.range((Excluded(column), Unbounded)))
            .unwrap_or_default()
            .copied()
    }
}

impl GroupedTrees<Row> {
    /// Get all the trees that are strictly to the right of the root, and at
    /// or below it
    pub fn trees_under_root(&self, root: &Location) -> impl Iterator<Item = Location> {
        self.trees.range(root.row..).flat_map(|(&row, view)| {
            view.range((Excluded(root.column), Unbounded))
                .map(move |&column| row + column)
        })
    }
}

impl<C: Component> Extend<Location> for GroupedTrees<C> {
    fn extend<I: IntoIterator<Item = Location>>(&mut self, iter: I) {
        for tree in iter {
            self.trees
                .entry(tree.get_component())
                .or_default()
                .insert(tree.get_component());
        }
    }
}

impl<C: Component, T> FromIterator<T> for GroupedTrees<C>
where
    Self: Extend<T>,
{
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut this = Self::new();
        this.extend(iter);
        this
    }
}

/// Given the top left corner, return an iterator of all of the rectangles,
/// which are defined by the lower right corner
fn get_rects_rooted_at(
    root: &Location,
    by_row: &GroupedTrees<Row>,
    by_col: &GroupedTrees<Column>,
    trees: &HashSet<Location>,
) -> impl Iterator<Item = Location> {
    let upper_right_corners = by_row.latter_neighbors(root);
    let lower_left_corners = by_col.latter_neighbors(root);

    lower_left_corners
        .flat_map(move |row| upper_right_corners.clone().map(move |column| row + column))
        .filter(|lower_right_corner| trees.contains(lower_right_corner))
}

pub fn part1(input: Input) -> Definitely<usize> {
    let by_row = GroupedTrees::from_trees(&input.trees);
    let by_col = GroupedTrees::from_trees(&input.trees);

    Ok(input
        .trees
        .iter()
        .flat_map(|upper_left| {
            get_rects_rooted_at(upper_left, &by_row, &by_col, &input.trees)
                .map(|lower_right| lower_right - *upper_left)
        })
        .filter(|diagonal| diagonal.columns.0 == diagonal.rows.0)
        .count())
}

pub fn part2(input: Input) -> Definitely<usize> {
    let trees = input.trees;
    let by_row: GroupedTrees<Row> = GroupedTrees::from_trees(&trees);

    Ok(trees
        .iter()
        .flat_map(|tree1| {
            by_row
                .trees_under_root(tree1)
                .map(move |tree2| (tree1, tree2))
        })
        // Each pair of trees is a potential square: compute the two right-hand
        // turns to see if the square actually exists
        .filter(|&(&corner1, corner2)| {
            let vector = corner2 - corner1;
            let vector = vector.clockwise();

            let corner3 = corner1 + vector;
            let corner4 = corner2 + vector;

            trees.contains(&corner3) && trees.contains(&corner4)
        })
        .count())
}
