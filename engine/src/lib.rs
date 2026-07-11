pub mod board;
mod eval;
pub mod search;
pub mod types;

use board::Board;
use types::{GameStatus, Pos, PositionKey};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn init() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub struct Game {
    board: Board,
    history: Vec<PositionKey>,
}

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Game {
        let board = Board::starting_position();
        let history = vec![board.position_key()];
        Game { board, history }
    }

    pub fn reset(&mut self) {
        self.board = Board::starting_position();
        self.history = vec![self.board.position_key()];
    }

    pub fn side_to_move(&self) -> String {
        match self.board.side_to_move {
            types::Color::White => "white".to_string(),
            types::Color::Black => "black".to_string(),
        }
    }

    pub fn status(&self) -> String {
        let status = match self.board.status() {
            GameStatus::InProgress if self.is_repeated_position() => GameStatus::DrawRepetition,
            other => other,
        };
        match status {
            GameStatus::InProgress => "in_progress",
            GameStatus::CheckmateWhiteWins => "checkmate_white_wins",
            GameStatus::CheckmateBlackWins => "checkmate_black_wins",
            GameStatus::Stalemate => "stalemate",
            GameStatus::DrawFiftyMoveRule => "draw_fifty_move_rule",
            GameStatus::DrawInsufficientMaterial => "draw_insufficient_material",
            GameStatus::DrawRepetition => "draw_repetition",
        }
        .to_string()
    }

    /// Returns every occupied square as `{ pos: {file, rank}, piece: {kind, color} }`.
    pub fn board_state(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.board.placed_pieces()).unwrap()
    }

    /// Returns the legal moves from a given square as a JSON array of `Move`.
    pub fn legal_moves_from(&self, file: i8, rank: i8) -> JsValue {
        let moves = self.board.legal_moves_from(Pos::new(file, rank));
        serde_wasm_bindgen::to_value(&moves).unwrap()
    }

    /// Attempts to play the move between the given squares. `promotion` names the
    /// piece to promote to ("Queen", "Rook", "Bishop", or "Knight") and is only
    /// consulted when the move actually lands on the back rank; it defaults to
    /// Queen if the move is a promotion and no piece (or an unrecognized one) is
    /// given. Returns true and applies it if legal, false (no-op) otherwise.
    pub fn make_move(
        &mut self,
        from_file: i8,
        from_rank: i8,
        to_file: i8,
        to_rank: i8,
        promotion: Option<String>,
    ) -> bool {
        let from = Pos::new(from_file, from_rank);
        let to = Pos::new(to_file, to_rank);
        let requested_kind = promotion.as_deref().and_then(parse_piece_kind);
        let candidates: Vec<_> = self
            .board
            .legal_moves_from(from)
            .into_iter()
            .filter(|mv| mv.to == to)
            .collect();

        let chosen = if candidates.len() <= 1 {
            candidates.into_iter().next()
        } else {
            let kind = requested_kind.unwrap_or(types::PieceKind::Queen);
            candidates.into_iter().find(|mv| mv.promotion == Some(kind))
        };

        match chosen {
            Some(mv) => {
                self.board.apply_move(&mv);
                self.history.push(self.board.position_key());
                true
            }
            None => false,
        }
    }

    /// Static evaluation of the current position, in centipawns from White's
    /// perspective (positive favors White). This is the same heuristic the
    /// engine's search uses at each leaf node, evaluated directly on the
    /// current position -- it's instant, but (unlike a searched score) it
    /// doesn't look ahead for tactics beyond what's already on the board.
    pub fn evaluate(&self) -> i32 {
        eval::evaluate(&self.board)
    }

    /// Computes and plays the engine's move for the side to move at the given search
    /// depth (in ply). Returns the move played, or null if the game has already ended.
    pub fn apply_best_move(&mut self, depth: u32) -> JsValue {
        match search::find_best_move(&self.board, depth, &self.history) {
            Some(mv) => {
                self.board.apply_move(&mv);
                self.history.push(self.board.position_key());
                serde_wasm_bindgen::to_value(&mv).unwrap()
            }
            None => JsValue::NULL,
        }
    }
}

impl Game {
    fn is_repeated_position(&self) -> bool {
        let current = self.board.position_key();
        self.history.iter().filter(|key| **key == current).count() >= 3
    }
}

fn parse_piece_kind(s: &str) -> Option<types::PieceKind> {
    match s {
        "Queen" => Some(types::PieceKind::Queen),
        "Rook" => Some(types::PieceKind::Rook),
        "Bishop" => Some(types::PieceKind::Bishop),
        "Knight" => Some(types::PieceKind::Knight),
        _ => None,
    }
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}
