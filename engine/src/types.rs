use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub kind: PieceKind,
    pub color: Color,
}

/// File/rank pair, both 0-7. (0,0) is a1, (7,7) is h8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Pos {
    pub file: i8,
    pub rank: i8,
}

impl Pos {
    pub fn new(file: i8, rank: i8) -> Self {
        Pos { file, rank }
    }

    pub fn in_bounds(self) -> bool {
        (0..8).contains(&self.file) && (0..8).contains(&self.rank)
    }

    pub fn offset(self, df: i8, dr: i8) -> Pos {
        Pos::new(self.file + df, self.rank + dr)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastleSide {
    Kingside,
    Queenside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: Pos,
    pub to: Pos,
    pub promotion: Option<PieceKind>,
    pub is_en_passant: bool,
    pub castle: Option<CastleSide>,
}

impl Move {
    pub fn quiet(from: Pos, to: Pos) -> Self {
        Move { from, to, promotion: None, is_en_passant: false, castle: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CastlingRights {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

impl Default for CastlingRights {
    fn default() -> Self {
        CastlingRights {
            white_kingside: true,
            white_queenside: true,
            black_kingside: true,
            black_queenside: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedPiece {
    pub pos: Pos,
    pub piece: Piece,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameStatus {
    InProgress,
    CheckmateWhiteWins,
    CheckmateBlackWins,
    Stalemate,
    DrawFiftyMoveRule,
    DrawInsufficientMaterial,
    DrawRepetition,
}

/// A snapshot of everything relevant to position repetition: piece placement,
/// side to move, castling rights, and the en passant target square.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PositionKey {
    pub squares: [[Option<(PieceKind, Color)>; 8]; 8],
    pub side_to_move: Color,
    pub castling: CastlingRights,
    pub en_passant_target: Option<Pos>,
}
