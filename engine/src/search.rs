use crate::board::Board;
use crate::eval::evaluate;
use crate::types::{Color, Move, PositionKey};
use std::collections::HashMap;

const MATE_SCORE: i32 = 1_000_000;
const INF: i32 = i32::MAX - 1;

/// A position with fewer legal replies than this is "forcing" (typically in
/// check, or otherwise sharply constrained) -- cheap to search fully since the
/// branching factor is low, and often exactly where the critical line is, so
/// it gets an extra ply instead of eating into the normal depth budget.
const FORCING_MOVE_THRESHOLD: usize = 4;
/// Caps cumulative forcing-move extensions on any one line, so a long forced
/// sequence (e.g. a string of checks) can't make the search run unboundedly
/// deep in the worst case.
const MAX_EXTENSIONS: u32 = 6;
/// Caps how many plies quiescence search will chase a capture sequence. In
/// practice this is self-limiting anyway (every capture permanently removes a
/// piece from the board, so a line of captures can't run longer than the
/// piece count), but a hard cap keeps the worst case bounded and predictable.
const QUIESCENCE_MAX_PLY: u32 = 8;

/// Counts of how many times each position has occurred so far: seeded from the
/// real game's played-move history, then updated in place (increment before
/// recursing, decrement after) as the search walks its own hypothetical line, so
/// a draw found purely within the search tree (e.g. a repeating shuffle) is seen
/// just as reliably as one already sitting in the actual game history.
type PositionCounts = HashMap<PositionKey, u32>;

fn occurrences(counts: &PositionCounts, key: &PositionKey) -> u32 {
    *counts.get(key).unwrap_or(&0)
}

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

fn is_capture(board: &Board, mv: &Move) -> bool {
    mv.is_en_passant || board.piece_at(mv.to).is_some()
}

fn ordered_moves(board: &Board, mut moves: Vec<Move>) -> Vec<Move> {
    moves.sort_by_key(|mv| -captured_value(board, mv));
    moves
}

/// Score for playing `mv` from `board` at `child_depth` (already adjusted by
/// the caller for any forcing-move extension), seeing the resulting position
/// as an immediate draw if it would be the position's third occurrence.
fn score_move(
    board: &Board,
    mv: &Move,
    child_depth: u32,
    alpha: i32,
    beta: i32,
    counts: &mut PositionCounts,
    extensions: u32,
) -> i32 {
    let mut child = board.clone();
    child.apply_move(mv);
    let key = child.position_key();

    if occurrences(counts, &key) >= 2 {
        return 0;
    }

    *counts.entry(key.clone()).or_insert(0) += 1;
    let score = -negamax(&child, child_depth, -beta, -alpha, counts, extensions);
    *counts.get_mut(&key).unwrap() -= 1;
    score
}

/// How much of `depth` a node's children actually consume: a forcing position
/// (fewer than FORCING_MOVE_THRESHOLD legal replies) searches its children at
/// the *same* depth instead of one less, provided the per-line extension
/// budget isn't already exhausted.
fn extension(moves_available: usize, depth: u32, extensions: u32) -> (u32, u32) {
    if moves_available < FORCING_MOVE_THRESHOLD && extensions < MAX_EXTENSIONS {
        (depth, extensions + 1)
    } else {
        (depth.saturating_sub(1), extensions)
    }
}

/// Extends the search past the normal depth limit along capture sequences
/// only, so the static eval is never taken mid-exchange (e.g. right after one
/// side recaptures but before the other side's follow-up capture) -- the
/// classic horizon-effect fix. `alpha`/`beta` still prune normally; the "stand
/// pat" score lets the side to move stop the exchange early if continuing it
/// would only make things worse for them.
fn quiescence(board: &Board, mut alpha: i32, beta: i32, ply_left: u32) -> i32 {
    let legal_moves = board.legal_moves();
    if legal_moves.is_empty() {
        return if board.in_check(board.side_to_move) { -MATE_SCORE } else { 0 };
    }

    let perspective = if board.side_to_move == Color::White { 1 } else { -1 };
    let stand_pat = evaluate(board) * perspective;

    if stand_pat >= beta {
        return beta;
    }
    if stand_pat > alpha {
        alpha = stand_pat;
    }
    if ply_left == 0 {
        return alpha;
    }

    let captures: Vec<Move> = legal_moves.into_iter().filter(|mv| is_capture(board, mv)).collect();

    for mv in ordered_moves(board, captures) {
        let mut child = board.clone();
        child.apply_move(&mv);
        let score = -quiescence(&child, -beta, -alpha, ply_left - 1);
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            break;
        }
    }

    alpha
}

fn negamax(board: &Board, depth: u32, mut alpha: i32, beta: i32, counts: &mut PositionCounts, extensions: u32) -> i32 {
    let moves = board.legal_moves();

    if moves.is_empty() {
        return if board.in_check(board.side_to_move) {
            -(MATE_SCORE - depth as i32)
        } else {
            0
        };
    }

    if board.halfmove_clock >= 100 || board.is_insufficient_material() {
        return 0;
    }

    if depth == 0 {
        return quiescence(board, alpha, beta, QUIESCENCE_MAX_PLY);
    }

    let (child_depth, child_extensions) = extension(moves.len(), depth, extensions);

    let mut best = -INF;
    for mv in ordered_moves(board, moves) {
        let score = score_move(board, &mv, child_depth, alpha, beta, counts, child_extensions);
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
/// `history` is the real game's played positions so far (including the current
/// one), so the search can see a draw by repetition coming and avoid it when
/// winning, or steer into a stalemate/repetition when losing.
pub fn find_best_move(board: &Board, depth: u32, history: &[PositionKey]) -> Option<Move> {
    let moves = board.legal_moves();
    if moves.is_empty() {
        return None;
    }
    if depth == 0 {
        return moves.into_iter().next();
    }

    let mut counts: PositionCounts = PositionCounts::new();
    for key in history {
        *counts.entry(key.clone()).or_insert(0) += 1;
    }

    let (child_depth, child_extensions) = extension(moves.len(), depth, 0);

    let mut best_move = None;
    let mut best_score = -INF;

    for mv in ordered_moves(board, moves) {
        let score = score_move(board, &mv, child_depth, -INF, INF, &mut counts, child_extensions);
        if best_move.is_none() || score > best_score {
            best_score = score;
            best_move = Some(mv);
        }
    }

    best_move
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forcing_positions_hold_depth_steady_up_to_the_extension_cap() {
        // Fewer than FORCING_MOVE_THRESHOLD legal replies -> depth doesn't drop,
        // and the extension counter climbs.
        let (depth, ext) = extension(2, 3, 0);
        assert_eq!(depth, 3);
        assert_eq!(ext, 1);

        // Once at the cap, further forcing positions decrement depth normally.
        let (depth, ext) = extension(2, 3, MAX_EXTENSIONS);
        assert_eq!(depth, 2);
        assert_eq!(ext, MAX_EXTENSIONS);
    }

    #[test]
    fn non_forcing_positions_consume_depth_normally() {
        let (depth, ext) = extension(20, 3, 0);
        assert_eq!(depth, 2);
        assert_eq!(ext, 0);
    }
}
