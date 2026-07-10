use crate::board::Board;
use crate::eval::evaluate;
use crate::types::{Color, Move};

const MATE_SCORE: i32 = 1_000_000;
const INF: i32 = i32::MAX - 1;

fn captured_value(board: &Board, mv: &Move) -> i32 {
    board
        .piece_at(mv.to)
        .map(|p| match p.kind {
            crate::types::PieceKind::Pawn => 100,
            crate::types::PieceKind::Knight => 320,
            crate::types::PieceKind::Bishop => 330,
            crate::types::PieceKind::Rook => 500,
            crate::types::PieceKind::Queen => 900,
            crate::types::PieceKind::King => 0,
        })
        .unwrap_or(0)
}

fn ordered_moves(board: &Board, mut moves: Vec<Move>) -> Vec<Move> {
    moves.sort_by_key(|mv| -captured_value(board, mv));
    moves
}

fn negamax(board: &Board, depth: u32, mut alpha: i32, beta: i32) -> i32 {
    let moves = board.legal_moves();

    if moves.is_empty() {
        return if board.in_check(board.side_to_move) {
            -(MATE_SCORE - depth as i32)
        } else {
            0
        };
    }

    if depth == 0 {
        let perspective = if board.side_to_move == Color::White { 1 } else { -1 };
        return evaluate(board) * perspective;
    }

    let mut best = -INF;
    for mv in ordered_moves(board, moves) {
        let mut child = board.clone();
        child.apply_move(&mv);
        let score = -negamax(&child, depth - 1, -beta, -alpha);
        if score > best {
            best = score;
        }
        if best > alpha {
            alpha = best;
        }
        if alpha >= beta {
            break;
        }
    }
    best
}

/// Picks the best move for the side to move at the given search depth (in ply).
pub fn find_best_move(board: &Board, depth: u32) -> Option<Move> {
    let moves = board.legal_moves();
    if moves.is_empty() {
        return None;
    }
    if depth == 0 {
        return moves.into_iter().next();
    }

    let mut best_move = None;
    let mut best_score = -INF;

    for mv in ordered_moves(board, moves) {
        let mut child = board.clone();
        child.apply_move(&mv);
        let score = -negamax(&child, depth - 1, -INF, INF);
        if best_move.is_none() || score > best_score {
            best_score = score;
            best_move = Some(mv);
        }
    }

    best_move
}
