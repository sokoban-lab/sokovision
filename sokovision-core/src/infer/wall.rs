//! Picking the wall and floor appearances.

#[allow(unused_imports)]
use creusot_std::logic::{Int, Seq};
#[allow(unused_imports)]
use creusot_std::prelude::{View, ensures, invariant, logic, pearlite, requires};

#[cfg(not(creusot))]
use super::cluster::Cluster;
#[cfg(not(creusot))]
use super::mean_distance;
#[cfg(not(creusot))]
use super::set::DisjointSet;

/// Score above which an appearance looks like a wall on its own.
#[cfg(not(creusot))]
const WALL_SCORE: f32 = 0.20;
/// Colour distance, brightness ignored, that still counts as one material.
#[cfg(not(creusot))]
const MATERIAL_DISTANCE: f32 = 0.08;
/// Marker strength above which an appearance carries goal dots.
#[cfg(not(creusot))]
const MARKER: f32 = 0.15;

/// Flags the appearances that are walls, and returns whether any wall-like
/// structure was found.
#[cfg(not(creusot))]
pub(super) fn find(
    clusters: &[Cluster],
    valid: &[Vec<bool>],
    rows: usize,
    columns: usize,
    valid_total: usize,
    warnings: &mut Vec<String>,
) -> (Vec<bool>, bool) {
    let scores: Vec<f32> = clusters
        .iter()
        .map(|cluster| {
            // A one-cell cluster that happens to touch the border would take the
            // whole boundary term, so the term is weighted by how much of the
            // board the appearance actually covers.
            let mass = (cluster.len() as f32 / valid_total.max(1) as f32).sqrt();
            cluster.enclosure * (0.5 + cluster.edge) + 0.35 * cluster.boundary_fraction() * mass
        })
        .collect();
    let best = scores.iter().copied().fold(0.0f32, f32::max);
    let mut is_wall = vec![false; clusters.len()];
    let mut found = true;

    if best >= WALL_SCORE {
        let primary = index_of_max(&scores);
        is_wall[primary] = true;
        let floor = largest(clusters, |_| true);
        for (index, score) in scores.iter().enumerate() {
            if index == primary {
                continue;
            }
            let structural = *score >= 0.5 * best && clusters[index].enclosure >= 0.2;
            // Dithering and sprite phase split one wall material into several
            // appearances. Fragments share the wall colour but enclose nothing
            // on their own, so only the floor (the largest appearance) needs
            // the stricter border/enclosure guard before joining the wall.
            let variant_limit = if clusters[index].boundary > 0 {
                0.03
            } else {
                0.035
            };
            let close =
                mean_distance(clusters[index].border, clusters[primary].border) < variant_limit;
            let guarded = Some(index) == floor;
            let variant = close
                && (!guarded || clusters[index].boundary > 0 || clusters[index].enclosure > 0.05);
            if structural || variant {
                is_wall[index] = true;
            }
        }
    } else if let Some(group) = material_group(clusters, valid, rows, columns, valid_total) {
        for index in group {
            is_wall[index] = true;
        }
    } else {
        warnings.push("no wall-like tile appearance was found".to_owned());
        found = false;
    }
    (is_wall, found)
}

/// Beveled wall sprites shade one material into several appearances. When no
/// single appearance looks wall-like, group appearances by material colour
/// (ignoring brightness) and keep the group whose union separates the inside
/// from the outside.
#[cfg(not(creusot))]
fn material_group(
    clusters: &[Cluster],
    valid: &[Vec<bool>],
    rows: usize,
    columns: usize,
    valid_total: usize,
) -> Option<Vec<usize>> {
    if clusters.len() < 2 {
        return None;
    }
    let anchor = largest(clusters, |_| true)?;
    let chroma: Vec<[f32; 3]> = clusters
        .iter()
        .map(|cluster| chromaticity(cluster.border))
        .collect();

    let mut set = DisjointSet::new(clusters.len());
    for left in 0..clusters.len() {
        if left == anchor {
            continue;
        }
        for right in left + 1..clusters.len() {
            if right == anchor {
                continue;
            }
            if mean_distance(chroma[left], chroma[right]) < MATERIAL_DISTANCE {
                set.union(left, right);
            }
        }
    }

    set.groups((0..clusters.len()).filter(|&index| index != anchor))
        .into_iter()
        .map(|group| {
            let cells: Vec<(usize, usize)> = group
                .iter()
                .flat_map(|&index| clusters[index].cells.iter().copied())
                .collect();
            let score = super::cluster::enclosure(&cells, valid, rows, columns, valid_total);
            (group, score)
        })
        .filter(|(_, score)| *score >= WALL_SCORE)
        .max_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(group, _)| group)
}

/// Whether the grid of booleans has rows of equal length.
#[logic(open)]
pub fn rectangular(wall_at: Seq<Vec<bool>>) -> bool {
    pearlite! {
        forall<r, s>
            0 <= r && r < wall_at.len() && 0 <= s && s < wall_at.len()
            ==> wall_at[r]@.len() == wall_at[s]@.len()
    }
}

/// Whether `(row, column)` is a wall cell; out-of-bounds cells are not walls.
#[logic(open)]
pub fn has_wall(wall_at: Seq<Vec<bool>>, row: Int, column: Int) -> bool {
    pearlite! {
        if 0 <= row && row < wall_at.len()
            && 0 <= column && column < wall_at[row]@.len()
        {
            wall_at[row]@[column]
        } else {
            false
        }
    }
}

/// Whether a cell is a non-wall corner with two perpendicular wall neighbours.
#[logic(open)]
pub fn corner_at(wall_at: Seq<Vec<bool>>, row: Int, column: Int) -> bool {
    pearlite! {
        !has_wall(wall_at, row, column)
        && ((has_wall(wall_at, row - 1, column) && has_wall(wall_at, row, column - 1))
            || (has_wall(wall_at, row - 1, column) && has_wall(wall_at, row, column + 1))
            || (has_wall(wall_at, row + 1, column) && has_wall(wall_at, row, column - 1))
            || (has_wall(wall_at, row + 1, column) && has_wall(wall_at, row, column + 1)))
    }
}

#[requires(rectangular(wall_at@))]
#[ensures(result == has_wall(wall_at@, row@, column@))]
fn wall_at_position(wall_at: &[Vec<bool>], row: isize, column: isize) -> bool {
    if row < 0 || column < 0 {
        return false;
    }
    let row = row as usize;
    let column = column as usize;
    if row >= wall_at.len() || column >= wall_at[row].len() {
        false
    } else {
        wall_at[row][column]
    }
}

/// Cells wedged into a corner of the walls: two perpendicular neighbours are
/// walls, so a box standing there can never be pushed out again.
#[requires(rectangular(wall_at@))]
#[requires(wall_at@.len() <= isize::MAX@)]
#[requires(forall<r> 0 <= r && r < wall_at@.len() ==> wall_at@[r]@.len() <= isize::MAX@)]
#[ensures(result@.len() == wall_at@.len())]
#[ensures(forall<r> 0 <= r && r < wall_at@.len()
    ==> result@[r]@.len() == wall_at@[r]@.len())]
#[ensures(forall<r, c>
    0 <= r && r < wall_at@.len()
    && 0 <= c && c < wall_at@[r]@.len()
    ==> result@[r]@[c] == corner_at(wall_at@, r, c))]
pub(super) fn corners(wall_at: &[Vec<bool>]) -> Vec<Vec<bool>> {
    let rows = wall_at.len();
    let columns = wall_at.first().map_or(0, Vec::len);
    let mut corners: Vec<Vec<bool>> = Vec::with_capacity(rows);
    let mut row = 0usize;
    #[invariant(row@ <= rows@)]
    #[invariant(corners@.len() == row@)]
    #[invariant(forall<r> 0 <= r && r < row@
        ==> corners@[r]@.len() == columns@ && forall<c> 0 <= c && c < columns@
            ==> corners@[r]@[c] == corner_at(wall_at@, r, c))]
    while row < rows {
        let mut corners_row = vec![false; columns];
        let mut column = 0usize;
        #[invariant(column@ <= columns@)]
        #[invariant(corners_row@.len() == columns@)]
        #[invariant(forall<c> 0 <= c && c < column@
            ==> corners_row@[c] == corner_at(wall_at@, row@, c))]
        while column < columns {
            if wall_at[row][column] {
                corners_row[column] = false;
            } else {
                let (center_row, center_column) = (row as isize, column as isize);
                let up = wall_at_position(wall_at, center_row - 1, center_column);
                let down = wall_at_position(wall_at, center_row + 1, center_column);
                let left = wall_at_position(wall_at, center_row, center_column - 1);
                let right = wall_at_position(wall_at, center_row, center_column + 1);
                corners_row[column] =
                    (up && left) || (up && right) || (down && left) || (down && right);
            }
            column += 1;
        }
        corners.push(corners_row);
        row += 1;
    }
    corners
}

/// Colour with the brightness divided out, so two shades of one material match.
#[cfg(not(creusot))]
fn chromaticity(border: [f32; 3]) -> [f32; 3] {
    let luma = (border[0] + border[1] + border[2]) / 3.0;
    if luma < 0.05 {
        return border;
    }
    border.map(|channel| channel / luma)
}

/// The floor is the appearance that other tiles are drawn on: walls surround
/// it, boxes sit on it, and goal markers are stamped over it. Large levels in
/// flat skins let the floor reach the canvas border, so the most common
/// interior tile can be a box rather than the floor. When that happens, use
/// the goal markers' border colour to point back at the floor appearance.
#[cfg(not(creusot))]
pub(super) fn floor_reference(
    clusters: &[Cluster],
    is_wall: &[bool],
    is_background: &[bool],
) -> Option<[f32; 3]> {
    let interior = |index: usize| !is_wall[index] && !is_background[index];
    let default = largest(clusters, |index| {
        interior(index) && clusters[index].len() > 1
    });
    let background = largest(clusters, |index| !is_wall[index] && is_background[index]);
    let border = |index: Option<usize>| index.map(|index| clusters[index].border);

    // A small bright sprite on the floor looks exactly like a goal dot: both
    // push the centre average away from the border colour.
    let markers: Vec<[f32; 3]> = (0..clusters.len())
        .filter(|&index| {
            !is_wall[index]
                && clusters[index].len() > 1
                && (clusters[index].marker >= MARKER
                    || (clusters[index].peak >= 0.15 && clusters[index].sparse <= 0.12))
        })
        .map(|index| clusters[index].border)
        .collect();

    if markers.is_empty() {
        return match (default, background) {
            (Some(default), Some(background))
                if clusters[background].len() > clusters[default].len() =>
            {
                border(Some(background))
            }
            (Some(default), _) => border(Some(default)),
            (None, Some(background)) => border(Some(background)),
            (None, None) => None,
        };
    }

    let proximity = |border: [f32; 3]| {
        markers
            .iter()
            .map(|marker| mean_distance(border, *marker))
            .fold(f32::INFINITY, f32::min)
    };
    match (default, background) {
        (Some(default), Some(background))
            if proximity(clusters[background].border) + 0.05
                < proximity(clusters[default].border) =>
        {
            border(Some(background))
        }
        (Some(default), _) => border(Some(default)),
        (None, Some(background)) => border(Some(background)),
        (None, None) => None,
    }
}

/// Index of the largest cluster that satisfies `keep`, ties going to the
/// earlier (and therefore more common) appearance.
#[cfg(not(creusot))]
fn largest(clusters: &[Cluster], keep: impl Fn(usize) -> bool) -> Option<usize> {
    (0..clusters.len())
        .filter(|&index| keep(index))
        .max_by_key(|&index| clusters[index].len())
}

#[cfg(not(creusot))]
fn index_of_max(scores: &[f32]) -> usize {
    scores
        .iter()
        .enumerate()
        .max_by(|left, right| left.1.total_cmp(right.1))
        .map_or(0, |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(rows: &[&str]) -> Vec<Vec<bool>> {
        rows.iter()
            .map(|row| row.chars().map(|ch| ch == '#').collect())
            .collect()
    }

    #[test]
    fn marks_cells_with_two_perpendicular_wall_neighbours() {
        let corners = corners(&mask(&[
            "#######", "#-#-#-#", "#-----#", "###-###", "#######",
        ]));

        assert!(corners[1][1], "walls above and left");
        assert!(corners[1][3], "walls above, left and right");
        assert!(corners[1][5], "walls above and left");
        assert!(corners[2][1], "walls below and left");
        assert!(!corners[2][2], "walls above and below only");
        assert!(!corners[2][3], "flat floor");
        assert!(!corners[0][0], "wall cells are not corners");
        assert!(!corners[3][2], "wall cells stay walls");
    }
}
