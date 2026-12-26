use crate::PixelRect;

/// Everything that can go wrong while reading a board or a screenshot.
#[cfg_attr(not(creusot), derive(Debug, thiserror::Error))]
pub enum Error {
    #[cfg_attr(not(creusot), error("empty board"))]
    EmptyBoard,

    #[cfg_attr(not(creusot), error("board rows have different widths"))]
    RaggedBoard,

    #[cfg_attr(
        not(creusot),
        error("unsupported XSB character {ch:?} at row {row}, column {column}")
    )]
    UnsupportedXsbChar { ch: char, row: usize, column: usize },

    #[cfg_attr(
        not(creusot),
        error("cell at row {row}, column {column} is not confirmed")
    )]
    UnconfirmedCell { row: usize, column: usize },

    #[cfg_attr(not(creusot), error("image is empty"))]
    EmptyImage,

    #[cfg_attr(not(creusot), error("region {0:?} is outside the image"))]
    InvalidRegion(PixelRect),

    #[cfg_attr(not(creusot), error("could not detect a grid: {0}"))]
    GridDetection(String),

    #[cfg_attr(not(creusot), error("invalid grid: {0}"))]
    InvalidGrid(String),
}

/// Result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;
