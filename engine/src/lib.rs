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

    /// Attempts to play the move between the given squares (auto-queens on promotion).
    /// Returns true and applies it if legal, false (no-op) otherwise.
    pub fn make_move(&mut self, from_file: i8, from_rank: i8, to_file: i8, to_rank: i8) -> bool {
        let from = Pos::new(from_file, from_rank);
        let to = Pos::new(to_file, to_rank);
        let legal = self.board.legal_moves_from(from);
        match legal.into_iter().find(|mv| mv.to == to) {
            Some(mv) => {
                self.board.apply_move(&mv);
                self.history.push(self.board.position_key());
                true
            }
            None => false,
        }
    }

    /// Computes and plays the engine's move for the side to move at the given search
    /// depth (in ply). Returns the move played, or null if the game has already ended.
    pub fn apply_best_move(&mut self, depth: u32) -> JsValue {
        match search::find_best_move(&self.board, depth) {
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

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}
