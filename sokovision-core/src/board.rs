#[cfg(not(creusot))]
use std::fmt;

#[allow(unused_imports)]
use creusot_std::logic::{Int, Seq};
use creusot_std::model::DeepModel;
#[allow(unused_imports)]
use creusot_std::prelude::{View, ensures, invariant, logic, pearlite, requires};
#[cfg(creusot)]
use creusot_std::std::cmp::{Eq, PartialEq};
#[allow(unused_imports)]
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// One cell of a Sokoban board.
#[derive(Clone, Copy, PartialEq, Eq, DeepModel)]
#[cfg_attr(not(creusot), derive(Debug, Hash, Serialize, Deserialize))]
#[cfg_attr(not(creusot), serde(rename_all = "snake_case"))]
pub enum Cell {
    /// Floor, or the blank area outside the level.
    Empty,
    Wall,
    Goal,
    Box,
    BoxOnGoal,
    Player,
    PlayerOnGoal,
    /// Not resolved yet; cannot be exported as XSB.
    Unknown,
}

impl Cell {
    /// The standard XSB character, or `None` for [`Cell::Unknown`].
    #[ensures(match (self, result) {
        (Self::Empty, Some(c)) => c == '-',
        (Self::Wall, Some(c)) => c == '#',
        (Self::Goal, Some(c)) => c == '.',
        (Self::Box, Some(c)) => c == '$',
        (Self::BoxOnGoal, Some(c)) => c == '*',
        (Self::Player, Some(c)) => c == '@',
        (Self::PlayerOnGoal, Some(c)) => c == '+',
        (Self::Unknown, None) => true,
        _ => false,
    })]
    pub const fn symbol(self) -> Option<char> {
        match self {
            Self::Empty => Some('-'),
            Self::Wall => Some('#'),
            Self::Goal => Some('.'),
            Self::Box => Some('$'),
            Self::BoxOnGoal => Some('*'),
            Self::Player => Some('@'),
            Self::PlayerOnGoal => Some('+'),
            Self::Unknown => None,
        }
    }

    /// Reads an XSB character. Both `-` and the usual blanks map to
    /// [`Cell::Empty`].
    #[ensures(
        if symbol == '-' || symbol == '_' || symbol == ' ' {
            result == Some(Self::Empty)
        } else if symbol == '#' {
            result == Some(Self::Wall)
        } else if symbol == '.' {
            result == Some(Self::Goal)
        } else if symbol == '$' {
            result == Some(Self::Box)
        } else if symbol == '*' {
            result == Some(Self::BoxOnGoal)
        } else if symbol == '@' {
            result == Some(Self::Player)
        } else if symbol == '+' {
            result == Some(Self::PlayerOnGoal)
        } else {
            result == None
        }
    )]
    pub const fn from_symbol(symbol: char) -> Option<Self> {
        if symbol == '-' || symbol == '_' || symbol == ' ' {
            Some(Self::Empty)
        } else if symbol == '#' {
            Some(Self::Wall)
        } else if symbol == '.' {
            Some(Self::Goal)
        } else if symbol == '$' {
            Some(Self::Box)
        } else if symbol == '*' {
            Some(Self::BoxOnGoal)
        } else if symbol == '@' {
            Some(Self::Player)
        } else if symbol == '+' {
            Some(Self::PlayerOnGoal)
        } else {
            None
        }
    }

    /// Human readable name, used in diagnostics.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Wall => "wall",
            Self::Goal => "goal",
            Self::Box => "box",
            Self::BoxOnGoal => "box_on_goal",
            Self::Player => "player",
            Self::PlayerOnGoal => "player_on_goal",
            Self::Unknown => "unknown",
        }
    }
}

#[cfg(not(creusot))]
impl fmt::Display for Cell {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buffer = [0u8; 4];
        formatter.write_str(self.symbol().unwrap_or('?').encode_utf8(&mut buffer))
    }
}

/// Width of a row-sequence, zero when there are no rows.
#[logic(open, inline)]
pub fn board_width(cells: Seq<Vec<Cell>>) -> Int {
    pearlite! {
        if cells.len() == 0 { 0 } else { cells[0]@.len() }
    }
}

/// Whether `cell` is an unresolved cell.
#[logic(open, inline)]
pub fn is_unknown(cell: Cell) -> bool {
    pearlite! {
        match cell {
            Cell::Unknown => true,
            _ => false,
        }
    }
}

/// Whether `(r, c)` is an in-bounds unresolved cell.
#[logic(open)]
pub fn valid_unknown_at(cells: Seq<Vec<Cell>>, r: Int, c: Int) -> bool {
    pearlite! {
        0 <= r && r < cells.len()
        && 0 <= c && c < cells[r]@.len()
        && is_unknown(cells[r]@[c])
    }
}

/// A list has the exact in-bounds unresolved positions, strictly sorted in
/// row-major order.
#[logic(open)]
pub fn valid_unknown_list(cells: Seq<Vec<Cell>>, unknown: Seq<(usize, usize)>) -> bool {
    pearlite! {
        (forall<k> 0 <= k && k < unknown.len()
            ==> valid_unknown_at(cells, unknown[k].0@, unknown[k].1@))
        && (forall<k, l> 0 <= k && k < l && l < unknown.len()
            ==> unknown[k].0@ < unknown[l].0@
                || (unknown[k].0@ == unknown[l].0@ && unknown[k].1@ < unknown[l].1@))
    }
}

/// [`valid_unknown_list`] restricted to cells before `(row_limit, column_limit)`,
/// covering every unresolved cell in that prefix.
#[logic(open)]
pub fn unknown_prefix(
    cells: Seq<Vec<Cell>>,
    unknown: Seq<(usize, usize)>,
    row_limit: Int,
    column_limit: Int,
) -> bool {
    pearlite! {
        valid_unknown_list(cells, unknown)
        && (forall<k> 0 <= k && k < unknown.len()
            ==> unknown[k].0@ < row_limit
                || (unknown[k].0@ == row_limit && unknown[k].1@ < column_limit))
        && (forall<r, c>
            0 <= r && r < cells.len()
            && 0 <= c && c < cells[r]@.len()
            && (r < row_limit || (r == row_limit && c < column_limit))
            && is_unknown(cells[r]@[c])
            ==> exists<k> 0 <= k && k < unknown.len()
                && unknown[k].0@ == r && unknown[k].1@ == c)
    }
}

/// A rectangular board.
#[derive(Clone, PartialEq, Eq, DeepModel)]
#[cfg_attr(not(creusot), derive(Debug, Serialize, Deserialize))]
pub struct Board {
    pub cells: Vec<Vec<Cell>>,
}

impl Board {
    /// Wraps rows that are known to be rectangular.
    #[ensures(match result {
        Ok(board) => {
            board.cells@.len() == cells@.len()
            && board.cells@.len() > 0
            && board.cells@[0]@.len() > 0
            && (forall<i> 0 <= i && i < board.cells@.len()
                ==> board.cells@[i]@.len() == board.cells@[0]@.len())
            && (forall<i> 0 <= i && i < cells@.len()
                ==> board.cells@[i]@ == cells@[i]@)
        }
        Err(_) => cells@.len() == 0
            || cells@[0]@.len() == 0
            || exists<i> 0 <= i && i < cells@.len()
                && cells@[i]@.len() != cells@[0]@.len(),
    })]
    pub fn new(cells: Vec<Vec<Cell>>) -> Result<Self> {
        let width = if cells.is_empty() { 0 } else { cells[0].len() };
        if width == 0 {
            return Err(Error::EmptyBoard);
        }
        let mut row = 0usize;
        #[invariant(row@ <= cells@.len())]
        #[invariant(forall<i> 0 <= i && i < row@ ==> cells@[i]@.len() == width@)]
        while row < cells.len() {
            if cells[row].len() != width {
                return Err(Error::RaggedBoard);
            }
            row += 1;
        }
        Ok(Self { cells })
    }

    /// Parses an XSB level. Short rows are padded with floor, a leading byte
    /// order mark and blank lines around the level are ignored.
    #[cfg(not(creusot))]
    pub fn from_xsb(source: &str) -> Result<Self> {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        let blank = |line: &&str| line.trim().is_empty();
        let lines: Vec<&str> = source.lines().skip_while(blank).collect();
        let end = lines.iter().rposition(|line| !line.trim().is_empty());
        let lines = &lines[..end.map_or(0, |index| index + 1)];

        let width = lines
            .iter()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0);
        if width == 0 {
            return Err(Error::EmptyBoard);
        }

        let mut cells = Vec::with_capacity(lines.len());
        for (row, line) in lines.iter().enumerate() {
            let mut parsed = Vec::with_capacity(width);
            for (column, ch) in line.chars().enumerate() {
                let cell = Cell::from_symbol(ch).ok_or(Error::UnsupportedXsbChar {
                    ch,
                    row: row + 1,
                    column: column + 1,
                })?;
                parsed.push(cell);
            }
            parsed.resize(width, Cell::Empty);
            cells.push(parsed);
        }
        Ok(Self { cells })
    }

    /// Exports the board as XSB, refusing unresolved cells.
    #[ensures(match result {
        Ok(_) => forall<r, c>
            0 <= r && r < self.cells@.len()
            && 0 <= c && c < self.cells@[r]@.len()
            ==> !is_unknown(self.cells@[r]@[c]),
        Err(Error::UnconfirmedCell { row, column }) => {
            1 <= row@ && row@ <= self.cells@.len()
            && 1 <= column@ && column@ <= self.cells@[row@ - 1]@.len()
            && is_unknown(self.cells@[row@ - 1]@[column@ - 1])
            && forall<r, c>
                0 <= r && r < self.cells@.len()
                && 0 <= c && c < self.cells@[r]@.len()
                && (r < row@ - 1 || (r == row@ - 1 && c < column@ - 1))
                ==> !is_unknown(self.cells@[r]@[c])
        }
        Err(_) => false,
    })]
    pub fn to_xsb(&self) -> Result<String> {
        match self.unknown_cells().first() {
            Some(&(row, column)) => Err(Error::UnconfirmedCell {
                row: row + 1,
                column: column + 1,
            }),
            None => Ok(self.to_xsb_lossy()),
        }
    }

    /// Exports the board as XSB, writing `?` for unresolved cells.
    #[ensures(true)]
    pub fn to_xsb_lossy(&self) -> String {
        let capacity = self.width().saturating_add(1).saturating_mul(self.height());
        let mut output = String::with_capacity(capacity);
        let mut row_index = 0usize;
        #[invariant(row_index@ <= self.cells@.len())]
        while row_index < self.cells.len() {
            if row_index > 0 {
                output.push('\n');
            }
            let mut column = 0usize;
            #[invariant(row_index@ < self.cells@.len())]
            #[invariant(column@ <= self.cells@[row_index@]@.len())]
            while column < self.cells[row_index].len() {
                output.push(self.cells[row_index][column].symbol().unwrap_or('?'));
                column += 1;
            }
            row_index += 1;
        }
        output
    }

    #[ensures(result@ == board_width(self.cells@))]
    pub fn width(&self) -> usize {
        self.cells.first().map_or(0, Vec::len)
    }

    #[ensures(result@ == self.cells@.len())]
    pub fn height(&self) -> usize {
        self.cells.len()
    }

    #[ensures(result == (board_width(self.cells@) == 0))]
    pub fn is_empty(&self) -> bool {
        self.width() == 0
    }

    #[ensures(match result {
        Some(cell) =>
            row@ < self.cells@.len()
            && column@ < self.cells@[row@]@.len()
            && self.cells@[row@]@[column@] == cell,
        None => !(row@ < self.cells@.len() && column@ < self.cells@[row@]@.len()),
    })]
    pub fn get(&self, row: usize, column: usize) -> Option<Cell> {
        self.cells.get(row)?.get(column).copied()
    }

    /// Positions of every unresolved cell, in row-major order.
    #[ensures(valid_unknown_list(self.cells@, result@))]
    #[ensures(unknown_prefix(self.cells@, result@, self.cells@.len(), 0))]
    pub fn unknown_cells(&self) -> Vec<(usize, usize)> {
        let mut unknown = Vec::new();
        let mut row = 0usize;
        #[invariant(row@ <= self.cells@.len())]
        #[invariant(unknown_prefix(self.cells@, unknown@, row@, 0))]
        while row < self.cells.len() {
            let mut column = 0usize;
            #[invariant(row@ < self.cells@.len())]
            #[invariant(column@ <= self.cells@[row@]@.len())]
            #[invariant(unknown_prefix(self.cells@, unknown@, row@, column@))]
            while column < self.cells[row].len() {
                if self.cells[row][column] == Cell::Unknown {
                    unknown.push((row, column));
                }
                column += 1;
            }
            row += 1;
        }
        unknown
    }

    /// Drops the floor rows and columns around the level.
    #[cfg(not(creusot))]
    pub fn trimmed(&self) -> Self {
        let used = |cell: &Cell| *cell != Cell::Empty;
        let Some(first_row) = self.cells.iter().position(|row| row.iter().any(used)) else {
            return Self { cells: Vec::new() };
        };
        let last_row = self
            .cells
            .iter()
            .rposition(|row| row.iter().any(used))
            .unwrap_or(first_row);
        let used_column = |column: usize| {
            self.cells[first_row..=last_row]
                .iter()
                .any(|row| used(&row[column]))
        };
        let first_column = (0..self.width()).find(|&column| used_column(column));
        let last_column = (0..self.width()).rfind(|&column| used_column(column));
        let (Some(first_column), Some(last_column)) = (first_column, last_column) else {
            return Self { cells: Vec::new() };
        };

        Self {
            cells: self.cells[first_row..=last_row]
                .iter()
                .map(|row| row[first_column..=last_column].to_vec())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVEL: &str = "########---------\n\
#---#--#---------\n\
#...$$-#######---\n\
#...#--------#---\n\
#...#$######-#---\n\
#...#------#-##--\n\
#####-$-$#-#--#--\n\
----#-$-$-$-#-#--\n\
----#--#-$--@-#--\n\
----#-$$-$#####--\n\
----#-----#------\n\
----#######------\n\
-----------------";

    #[test]
    fn parses_and_serializes_xsb() {
        let board = Board::from_xsb(LEVEL).unwrap();
        assert_eq!(board.width(), 17);
        assert_eq!(board.height(), 13);
        assert_eq!(board.to_xsb().unwrap(), LEVEL);
    }

    #[test]
    fn pads_short_rows_and_accepts_spaces() {
        let board = Board::from_xsb("###\n#@ \n").unwrap();
        assert_eq!(board.width(), 3);
        assert_eq!(board.get(1, 2), Some(Cell::Empty));
        assert_eq!(board.to_xsb().unwrap(), "###\n#@-");
    }

    #[test]
    fn ignores_byte_order_mark_and_blank_lines() {
        let board = Board::from_xsb("\u{feff}\n\n#@#\r\n\n").unwrap();
        assert_eq!(board.to_xsb().unwrap(), "#@#");
    }

    #[test]
    fn rejects_invalid_character_with_location() {
        let error = Board::from_xsb("###\n#!+\n").unwrap_err();
        assert!(matches!(
            error,
            Error::UnsupportedXsbChar {
                ch: '!',
                row: 2,
                column: 2
            }
        ));
    }

    #[test]
    fn refuses_to_export_unknown_cells() {
        let board = Board::new(vec![vec![Cell::Player, Cell::Unknown]]).unwrap();
        assert!(matches!(
            board.to_xsb(),
            Err(Error::UnconfirmedCell { row: 1, column: 2 })
        ));
        assert_eq!(board.to_xsb_lossy(), "@?");
    }

    #[test]
    fn trims_only_empty_outer_rows_and_columns() {
        let board = Board::from_xsb("-----\n--###\n--#@#\n--###\n-----\n").unwrap();
        let trimmed = board.trimmed();
        assert_eq!((trimmed.width(), trimmed.height()), (3, 3));
        assert_eq!(trimmed.get(1, 1), Some(Cell::Player));
    }

    #[test]
    fn trimming_an_empty_board_yields_an_empty_board() {
        let board = Board::from_xsb("-----\n-----\n").unwrap();
        assert!(board.trimmed().is_empty());
    }
}
