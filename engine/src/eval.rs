use crate::board::Board;
use crate::types::{Color, Piece, PieceKind, Pos};
use std::collections::HashMap;

const PAWN_VALUE: i32 = 100;
const KNIGHT_VALUE: i32 = 320;
const BISHOP_VALUE: i32 = 330;
const ROOK_VALUE: i32 = 500;
const QUEEN_VALUE: i32 = 900;

fn piece_value(kind: PieceKind) -> i32 {
    match kind {
        PieceKind::Pawn => PAWN_VALUE,
        PieceKind::Knight => KNIGHT_VALUE,
        PieceKind::Bishop => BISHOP_VALUE,
        PieceKind::Rook => ROOK_VALUE,
        PieceKind::Queen => QUEEN_VALUE,
        PieceKind::King => 0,
    }
}

// Piece-square tables indexed [rank][file], rank 0 = rank 1 (white's back rank).
// Adapted from Tomasz Michniewski's well-known "simplified evaluation function" tables.
const PAWN_PST: [[i32; 8]; 8] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [5, 10, 10, -20, -20, 10, 10, 5],
    [5, -5, -10, 0, 0, -10, -5, 5],
    [0, 0, 0, 20, 20, 0, 0, 0],
    [5, 5, 10, 25, 25, 10, 5, 5],
    [10, 10, 20, 30, 30, 20, 10, 10],
    [50, 50, 50, 50, 50, 50, 50, 50],
    [0, 0, 0, 0, 0, 0, 0, 0],
];

const KNIGHT_PST: [[i32; 8]; 8] = [
    [-50, -40, -30, -30, -30, -30, -40, -50],
    [-40, -20, 0, 5, 5, 0, -20, -40],
    [-30, 5, 10, 15, 15, 10, 5, -30],
    [-30, 0, 15, 20, 20, 15, 0, -30],
    [-30, 5, 15, 20, 20, 15, 5, -30],
    [-30, 0, 10, 15, 15, 10, 0, -30],
    [-40, -20, 0, 0, 0, 0, -20, -40],
    [-50, -40, -30, -30, -30, -30, -40, -50],
];

const BISHOP_PST: [[i32; 8]; 8] = [
    [-20, -10, -10, -10, -10, -10, -10, -20],
    [-10, 5, 0, 0, 0, 0, 5, -10],
    [-10, 10, 10, 10, 10, 10, 10, -10],
    [-10, 0, 10, 10, 10, 10, 0, -10],
    [-10, 5, 5, 10, 10, 5, 5, -10],
    [-10, 0, 5, 10, 10, 5, 0, -10],
    [-10, 0, 0, 0, 0, 0, 0, -10],
    [-20, -10, -10, -10, -10, -10, -10, -20],
];

const ROOK_PST: [[i32; 8]; 8] = [
    [0, 0, 0, 5, 5, 0, 0, 0],
    [-5, 0, 0, 0, 0, 0, 0, -5],
    [-5, 0, 0, 0, 0, 0, 0, -5],
    [-5, 0, 0, 0, 0, 0, 0, -5],
    [-5, 0, 0, 0, 0, 0, 0, -5],
    [-5, 0, 0, 0, 0, 0, 0, -5],
    [5, 10, 10, 10, 10, 10, 10, 5],
    [0, 0, 0, 0, 0, 0, 0, 0],
];

const QUEEN_PST: [[i32; 8]; 8] = [
    [-20, -10, -10, -5, -5, -10, -10, -20],
    [-10, 0, 5, 0, 0, 0, 0, -10],
    [-10, 5, 5, 5, 5, 5, 0, -10],
    [0, 0, 5, 5, 5, 5, 0, -5],
    [-5, 0, 5, 5, 5, 5, 0, -5],
    [-10, 0, 5, 5, 5, 5, 0, -10],
    [-10, 0, 0, 0, 0, 0, 0, -10],
    [-20, -10, -10, -5, -5, -10, -10, -20],
];

const KING_PST: [[i32; 8]; 8] = [
    [20, 30, 10, 0, 0, 10, 30, 20],
    [20, 20, 0, 0, 0, 0, 20, 20],
    [-10, -20, -20, -20, -20, -20, -20, -10],
    [-20, -30, -30, -40, -40, -30, -30, -20],
    [-30, -40, -40, -50, -50, -40, -40, -30],
    [-30, -40, -40, -50, -50, -40, -40, -30],
    [-30, -40, -40, -50, -50, -40, -40, -30],
    [-30, -40, -40, -50, -50, -40, -40, -30],
];

// The king wants safety (corners, behind pawns) while there's enough material left
// on the board for an attack, but activity (the center) once the board has emptied
// out and the king becomes an asset rather than a liability. `king_pst_value` below
// interpolates between this table and `KING_PST` based on `game_phase_fraction`.
const KING_ENDGAME_PST: [[i32; 8]; 8] = [
    [-50, -40, -30, -20, -20, -30, -40, -50],
    [-30, -20, -10, 0, 0, -10, -20, -30],
    [-30, -10, 20, 30, 30, 20, -10, -30],
    [-30, -10, 30, 40, 40, 30, -10, -30],
    [-30, -10, 30, 40, 40, 30, -10, -30],
    [-30, -10, 20, 30, 30, 20, -10, -30],
    [-30, -30, 0, 0, 0, 0, -30, -30],
    [-50, -30, -30, -30, -30, -30, -30, -50],
];

// Phase weights (chessprogramming.org's standard tapered-eval scheme): the game
// starts at TOTAL_PHASE and drops toward 0 as non-pawn, non-king material comes off
// the board, giving a smooth 0.0 (bare-kings endgame) to 1.0 (full material) signal.
const KNIGHT_PHASE: i32 = 1;
const BISHOP_PHASE: i32 = 1;
const ROOK_PHASE: i32 = 2;
const QUEEN_PHASE: i32 = 4;
const TOTAL_PHASE: i32 = KNIGHT_PHASE * 4 + BISHOP_PHASE * 4 + ROOK_PHASE * 4 + QUEEN_PHASE * 2;

fn game_phase_fraction(board: &Board) -> f64 {
    let mut phase = 0;
    for (_, piece) in board.all_pieces() {
        phase += match piece.kind {
            PieceKind::Knight => KNIGHT_PHASE,
            PieceKind::Bishop => BISHOP_PHASE,
            PieceKind::Rook => ROOK_PHASE,
            PieceKind::Queen => QUEEN_PHASE,
            _ => 0,
        };
    }
    phase.min(TOTAL_PHASE) as f64 / TOTAL_PHASE as f64
}

fn king_pst_value(color: Color, file: i8, rank: i8, phase: f64) -> i32 {
    let effective_rank = if color == Color::White { rank } else { 7 - rank } as usize;
    let file = file as usize;
    let midgame = KING_PST[effective_rank][file] as f64;
    let endgame = KING_ENDGAME_PST[effective_rank][file] as f64;
    (midgame * phase + endgame * (1.0 - phase)).round() as i32
}

// A material-only sum (no PST), used only to gate the mop-up bonus below: it should
// kick in on a decisive material edge, not on ordinary positional imbalances.
fn material_only_diff(board: &Board) -> i32 {
    let mut diff = 0;
    for (_, piece) in board.all_pieces() {
        let value = piece_value(piece.kind);
        diff += if piece.color == Color::White { value } else { -value };
    }
    diff
}

fn edge_distance(coord: i8) -> i32 {
    (if coord <= 3 { 3 - coord } else { coord - 4 }) as i32
}

fn distance_from_center(pos: Pos) -> i32 {
    edge_distance(pos.file) + edge_distance(pos.rank)
}

fn manhattan_distance(a: Pos, b: Pos) -> i32 {
    (a.file - b.file).unsigned_abs() as i32 + (a.rank - b.rank).unsigned_abs() as i32
}

const MOP_UP_PHASE_THRESHOLD: f64 = 0.5;
const MOP_UP_MATERIAL_THRESHOLD: i32 = 400; // roughly a minor piece and a pawn

/// A won endgame (big material lead, few pieces left) is worth little if the engine
/// doesn't know how to *finish* it: fixed-depth search alone can't see mate from far
/// away, so it just shuffles until the 50-move rule or repetition erases the win.
/// This rewards the winning side for pushing the losing king to the edge and for
/// bringing its own king in to help corner it — a smooth gradient toward mate that
/// the search can follow even outside its horizon.
fn mop_up_bonus(board: &Board, phase: f64) -> i32 {
    if phase > MOP_UP_PHASE_THRESHOLD {
        return 0;
    }
    let material_diff = material_only_diff(board);
    if material_diff.abs() < MOP_UP_MATERIAL_THRESHOLD {
        return 0;
    }

    let winning_color = if material_diff > 0 { Color::White } else { Color::Black };
    let (Some(winning_king), Some(losing_king)) =
        (board.king_pos(winning_color), board.king_pos(winning_color.opposite()))
    else {
        return 0;
    };

    let corner_bonus = distance_from_center(losing_king) * 10;
    let proximity_bonus = (14 - manhattan_distance(winning_king, losing_king)) * 4;
    let bonus = corner_bonus + proximity_bonus;

    if winning_color == Color::White {
        bonus
    } else {
        -bonus
    }
}

// Weights used only to scale king safety: queens count for disproportionately
// more than their share of the general game-phase weighting above, since a
// lone queen can still generate a serious attack even after rooks and minors
// have been traded off, while the reverse (queens gone, everything else on)
// is far less dangerous. This is deliberately a different weighting from
// `game_phase_fraction`, not a reuse of it.
const KS_MINOR_WEIGHT: i32 = 1;
const KS_ROOK_WEIGHT: i32 = 2;
const KS_QUEEN_WEIGHT: i32 = 6;
const KS_TOTAL_WEIGHT: i32 = KS_MINOR_WEIGHT * 8 + KS_ROOK_WEIGHT * 4 + KS_QUEEN_WEIGHT * 2;

fn king_safety_scale(board: &Board) -> f64 {
    let mut weight = 0;
    for (_, piece) in board.all_pieces() {
        weight += match piece.kind {
            PieceKind::Knight | PieceKind::Bishop => KS_MINOR_WEIGHT,
            PieceKind::Rook => KS_ROOK_WEIGHT,
            PieceKind::Queen => KS_QUEEN_WEIGHT,
            _ => 0,
        };
    }
    weight.min(KS_TOTAL_WEIGHT) as f64 / KS_TOTAL_WEIGHT as f64
}

fn file_has_pawn(board: &Board, file: i8, color: Color) -> bool {
    (0..8).any(|rank| matches!(board.piece_at(Pos::new(file, rank)), Some(p) if p.kind == PieceKind::Pawn && p.color == color))
}

const SHIELD_BONUS: i32 = 10;
const ADVANCED_SHIELD_BONUS: i32 = 5;
const NO_SHIELD_PENALTY: i32 = -15;
const OPEN_FILE_PENALTY: i32 = -15;

/// Rewards `color`'s king for having friendly pawns sheltering it (ideally one
/// square in front, on its own file and the two adjacent ones), and penalizes
/// files near the king with no friendly pawn at all -- an open lane a rook or
/// queen can invade on. Unscaled; the caller applies `king_safety_scale`.
fn pawn_shield_score(board: &Board, color: Color) -> i32 {
    let Some(king) = board.king_pos(color) else {
        return 0;
    };
    let forward: i8 = if color == Color::White { 1 } else { -1 };

    let mut score = 0;
    for df in -1..=1i8 {
        let file = king.file + df;
        if !(0..8).contains(&file) {
            continue;
        }

        let near = Pos::new(file, king.rank + forward);
        let far = Pos::new(file, king.rank + 2 * forward);
        let has_near_pawn = matches!(board.piece_at(near), Some(p) if p.kind == PieceKind::Pawn && p.color == color);
        let has_far_pawn = matches!(board.piece_at(far), Some(p) if p.kind == PieceKind::Pawn && p.color == color);

        score += if has_near_pawn {
            SHIELD_BONUS
        } else if has_far_pawn {
            ADVANCED_SHIELD_BONUS
        } else {
            NO_SHIELD_PENALTY
        };

        if !file_has_pawn(board, file, color) {
            score += OPEN_FILE_PENALTY;
        }
    }
    score
}

/// King safety: positive favors White. Scaled by `king_safety_scale` so it
/// matters most with heavy material (especially queens) still on the board,
/// and fades out as pieces are traded down toward an endgame.
fn king_safety_term(board: &Board) -> i32 {
    let scale = king_safety_scale(board);
    if scale <= 0.0 {
        return 0;
    }
    let white_score = pawn_shield_score(board, Color::White);
    let black_score = pawn_shield_score(board, Color::Black);
    (((white_score - black_score) as f64) * scale).round() as i32
}

// Per-move mobility weight, by piece kind. Pieces with a naturally larger move
// count (queens especially) get a smaller per-move weight so no single piece
// type dominates the term just by virtue of how far it can reach.
const KNIGHT_MOBILITY_WEIGHT: i32 = 4;
const BISHOP_MOBILITY_WEIGHT: i32 = 3;
const ROOK_MOBILITY_WEIGHT: i32 = 2;
const QUEEN_MOBILITY_WEIGHT: i32 = 1;

const CENTER_CONTROL_BONUS: i32 = 8;
const KING_ZONE_ATTACK_BONUS: i32 = 6;
const ROOK_SEMI_OPEN_FILE_BONUS: i32 = 10;
const ROOK_OPEN_FILE_BONUS: i32 = 20;

fn is_center_square(pos: Pos) -> bool {
    (pos.file == 3 || pos.file == 4) && (pos.rank == 3 || pos.rank == 4)
}

fn is_in_king_zone(pos: Pos, king: Pos) -> bool {
    (pos.file - king.file).abs() <= 1 && (pos.rank - king.rank).abs() <= 1
}

/// A rook on a file with no pawn of its own color is "semi-open" (only enemy
/// pawns, or none at all, block it) and can already swing along it freely; if
/// there's no pawn of *either* color it's fully open, worth even more -- a
/// world apart from a rook stuck defending a pawn on a closed file.
fn rook_file_bonus(board: &Board, pos: Pos, color: Color) -> i32 {
    if file_has_pawn(board, pos.file, color) {
        return 0;
    }
    if file_has_pawn(board, pos.file, color.opposite()) {
        ROOK_SEMI_OPEN_FILE_BONUS
    } else {
        ROOK_OPEN_FILE_BONUS
    }
}

/// Unscaled activity score for one knight/bishop/rook/queen: a small bonus per
/// pseudo-legal move (mobility), plus extra for moves that reach the center or
/// the enemy king's neighborhood (attacking pressure), plus the rook file
/// bonus above. Pseudo-legal (not filtered for leaving one's own king in
/// check) is deliberately cheaper than full legal-move generation -- fine for
/// an approximate "how active is this piece" signal, same tradeoff most
/// engines make for eval-time mobility.
fn piece_activity_score(board: &Board, pos: Pos, kind: PieceKind, color: Color) -> i32 {
    let mobility_weight = match kind {
        PieceKind::Knight => KNIGHT_MOBILITY_WEIGHT,
        PieceKind::Bishop => BISHOP_MOBILITY_WEIGHT,
        PieceKind::Rook => ROOK_MOBILITY_WEIGHT,
        PieceKind::Queen => QUEEN_MOBILITY_WEIGHT,
        _ => return 0,
    };

    let enemy_king = board.king_pos(color.opposite());
    let moves = board.pseudo_moves_from(pos);

    let mut score = moves.len() as i32 * mobility_weight;
    for mv in &moves {
        if is_center_square(mv.to) {
            score += CENTER_CONTROL_BONUS;
        }
        if enemy_king.is_some_and(|king| is_in_king_zone(mv.to, king)) {
            score += KING_ZONE_ATTACK_BONUS;
        }
    }

    if kind == PieceKind::Rook {
        score += rook_file_bonus(board, pos, color);
    }

    score
}

/// Piece activity: positive favors White. Covers mobility, central control,
/// pressure near the enemy king, and rook file activity, for every knight,
/// bishop, rook, and queen on the board.
fn activity_term(board: &Board) -> i32 {
    let mut score = 0;
    for (pos, piece) in board.all_pieces() {
        let contribution = piece_activity_score(board, pos, piece.kind, piece.color);
        score += if piece.color == Color::White { contribution } else { -contribution };
    }
    score
}

const PAWN_DEFENSE_BONUS: i32 = 8;
const MULTIPLE_DEFENDERS_BONUS: i32 = 6;
const CONNECTED_ROOKS_BONUS: i32 = 12;
const UNDEFENDED_PENALTY: i32 = -10;
const OVERLOADED_DEFENDER_PENALTY: i32 = -12;

/// Every piece's own coverage, computed once so `defenders_of` below doesn't
/// re-run `attacks_from`'s ray-casting from scratch for every piece it checks
/// -- each square only needs computing once, then it's just a cheap lookup.
fn all_piece_coverage(board: &Board) -> Vec<(Pos, Piece, Vec<Pos>)> {
    board
        .all_pieces()
        .into_iter()
        .map(|(pos, piece)| (pos, piece, board.attacks_from(pos)))
        .collect()
}

/// Positions of every `color` piece that would recapture on `pos` if the piece
/// there were taken (i.e. every friendly piece whose attack pattern reaches
/// `pos`), found by re-checking every friendly piece's own coverage rather
/// than reusing `is_square_attacked` (which only answers yes/no for a single
/// square, not "which pieces and how many").
fn defenders_of(coverage: &[(Pos, Piece, Vec<Pos>)], pos: Pos, color: Color) -> Vec<Pos> {
    coverage
        .iter()
        .filter(|(defender_pos, p, covered)| *defender_pos != pos && p.color == color && covered.contains(&pos))
        .map(|(defender_pos, _, _)| *defender_pos)
        .collect()
}

/// True if two same-color rooks share a rank or file with nothing between
/// them -- "connected," each backing the other up.
fn rooks_are_connected(board: &Board, a: Pos, b: Pos) -> bool {
    if a.file != b.file && a.rank != b.rank {
        return false;
    }
    let (df, dr) = ((b.file - a.file).signum(), (b.rank - a.rank).signum());
    let mut cur = a.offset(df, dr);
    while cur != b {
        if board.piece_at(cur).is_some() {
            return false;
        }
        cur = cur.offset(df, dr);
    }
    true
}

/// Piece security: positive favors White. Rewards pawn-defended pieces,
/// redundantly-defended pieces, and connected rooks; penalizes undefended
/// pieces and pieces that are the *sole* defender of two or more others (an
/// overload just waiting for a deflection tactic to exploit it).
fn security_term(board: &Board) -> i32 {
    let coverage = all_piece_coverage(board);
    let mut score = 0;
    let mut sole_defender_load: HashMap<Pos, u32> = HashMap::new();
    let mut rooks: Vec<(Pos, Color)> = Vec::new();

    for (pos, piece) in board.all_pieces() {
        if piece.kind == PieceKind::King {
            continue;
        }
        if piece.kind == PieceKind::Rook {
            rooks.push((pos, piece.color));
        }
        if piece.kind == PieceKind::Pawn {
            continue;
        }

        let defenders = defenders_of(&coverage, pos, piece.color);
        let contribution = if defenders.is_empty() {
            UNDEFENDED_PENALTY
        } else {
            let pawn_defenders = defenders
                .iter()
                .filter(|d| matches!(board.piece_at(**d), Some(p) if p.kind == PieceKind::Pawn))
                .count();
            let mut bonus = 0;
            if pawn_defenders > 0 {
                bonus += PAWN_DEFENSE_BONUS;
            }
            if defenders.len() >= 2 {
                bonus += MULTIPLE_DEFENDERS_BONUS;
            }
            if defenders.len() == 1 {
                *sole_defender_load.entry(defenders[0]).or_insert(0) += 1;
            }
            bonus
        };

        score += if piece.color == Color::White { contribution } else { -contribution };
    }

    for (defender_pos, load) in sole_defender_load {
        if load >= 2 {
            let color = board.piece_at(defender_pos).map(|p| p.color);
            score += match color {
                Some(Color::White) => OVERLOADED_DEFENDER_PENALTY,
                Some(Color::Black) => -OVERLOADED_DEFENDER_PENALTY,
                None => 0,
            };
        }
    }

    for i in 0..rooks.len() {
        for j in (i + 1)..rooks.len() {
            let (pos_a, color_a) = rooks[i];
            let (pos_b, color_b) = rooks[j];
            if color_a == color_b && rooks_are_connected(board, pos_a, pos_b) {
                score += if color_a == Color::White { CONNECTED_ROOKS_BONUS } else { -CONNECTED_ROOKS_BONUS };
            }
        }
    }

    score
}

fn pst_value(kind: PieceKind, color: Color, file: i8, rank: i8) -> i32 {
    let table = match kind {
        PieceKind::Pawn => &PAWN_PST,
        PieceKind::Knight => &KNIGHT_PST,
        PieceKind::Bishop => &BISHOP_PST,
        PieceKind::Rook => &ROOK_PST,
        PieceKind::Queen => &QUEEN_PST,
        PieceKind::King => &KING_PST,
    };
    let effective_rank = if color == Color::White { rank } else { 7 - rank };
    table[effective_rank as usize][file as usize]
}

/// Static evaluation from White's perspective: positive favors White.
pub fn evaluate(board: &Board) -> i32 {
    let phase = game_phase_fraction(board);
    let mut score = 0;
    for (pos, piece) in board.all_pieces() {
        let value = if piece.kind == PieceKind::King {
            king_pst_value(piece.color, pos.file, pos.rank, phase)
        } else {
            piece_value(piece.kind) + pst_value(piece.kind, piece.color, pos.file, pos.rank)
        };
        score += if piece.color == Color::White { value } else { -value };
    }
    score + mop_up_bonus(board, phase) + king_safety_term(board) + activity_term(board) + security_term(board)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::types::Piece;

    #[test]
    fn phase_fraction_is_one_at_full_material_and_zero_at_bare_kings() {
        assert!((game_phase_fraction(&Board::starting_position()) - 1.0).abs() < 1e-9);
        assert_eq!(game_phase_fraction(&Board::empty(Color::White)), 0.0);
    }

    #[test]
    fn distance_from_center_is_zero_at_center_and_max_at_a_corner() {
        assert_eq!(distance_from_center(Pos::new(3, 3)), 0);
        assert_eq!(distance_from_center(Pos::new(4, 4)), 0);
        assert_eq!(distance_from_center(Pos::new(0, 0)), 6);
        assert_eq!(distance_from_center(Pos::new(7, 7)), 6);
    }

    #[test]
    fn king_pst_favors_the_corner_in_the_midgame_but_the_center_in_the_endgame() {
        let center = (4, 3);
        let corner = (0, 0);
        assert!(
            king_pst_value(Color::White, corner.0, corner.1, 1.0)
                > king_pst_value(Color::White, center.0, center.1, 1.0)
        );
        assert!(
            king_pst_value(Color::White, center.0, center.1, 0.0)
                > king_pst_value(Color::White, corner.0, corner.1, 0.0)
        );
    }

    #[test]
    fn mop_up_bonus_is_zero_without_a_decisive_material_lead() {
        let board = Board::starting_position();
        let phase = game_phase_fraction(&board);
        assert_eq!(mop_up_bonus(&board, phase), 0);
    }

    #[test]
    fn mop_up_bonus_rewards_cornering_the_losing_king() {
        let mut board = Board::empty(Color::White);
        board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
        board.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Queen, color: Color::White }));
        board.place(Pos::new(0, 0), Some(Piece { kind: PieceKind::King, color: Color::Black }));
        let phase = game_phase_fraction(&board);
        let cornered = mop_up_bonus(&board, phase);

        board.place(Pos::new(0, 0), None);
        board.place(Pos::new(4, 4), Some(Piece { kind: PieceKind::King, color: Color::Black }));
        let centered = mop_up_bonus(&board, phase);

        assert!(cornered > centered);
        assert!(cornered > 0, "White is winning, so the bonus should favor White (positive)");
    }

    #[test]
    fn mop_up_bonus_rewards_the_winning_king_approaching() {
        let mut board = Board::empty(Color::White);
        board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White })); // e1
        board.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Queen, color: Color::White }));
        board.place(Pos::new(7, 7), Some(Piece { kind: PieceKind::King, color: Color::Black })); // h8
        let phase = game_phase_fraction(&board);
        let far = mop_up_bonus(&board, phase);

        board.place(Pos::new(4, 0), None);
        board.place(Pos::new(5, 5), Some(Piece { kind: PieceKind::King, color: Color::White })); // f6
        let near = mop_up_bonus(&board, phase);

        assert!(near > far);
    }

    fn place_shield(board: &mut Board, color: Color, king_file: i8, king_rank: i8, shielded: bool) {
        board.place(Pos::new(king_file, king_rank), Some(Piece { kind: PieceKind::King, color }));
        if shielded {
            let forward: i8 = if color == Color::White { 1 } else { -1 };
            for df in -1..=1i8 {
                board.place(
                    Pos::new(king_file + df, king_rank + forward),
                    Some(Piece { kind: PieceKind::Pawn, color }),
                );
            }
        }
    }

    #[test]
    fn king_safety_scale_is_high_with_queens_and_low_once_traded_down() {
        let full_material = Board::starting_position();
        let mut bare_kings_and_pawns = Board::empty(Color::White);
        bare_kings_and_pawns.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
        bare_kings_and_pawns.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));

        assert!(king_safety_scale(&full_material) > king_safety_scale(&bare_kings_and_pawns));
    }

    #[test]
    fn king_safety_rewards_an_intact_pawn_shield() {
        let mut shielded = Board::empty(Color::White);
        place_shield(&mut shielded, Color::White, 6, 0, true); // g1, shielded
        place_shield(&mut shielded, Color::Black, 6, 7, true); // g8, shielded

        let mut exposed = shielded.clone();
        for df in -1..=1i8 {
            exposed.place(Pos::new(6 + df, 1), None); // strip White's shield only
        }

        assert!(evaluate(&shielded) > evaluate(&exposed));
    }

    #[test]
    fn king_safety_penalizes_an_open_file_near_the_king() {
        let mut has_g_file_pawn = Board::empty(Color::White);
        has_g_file_pawn.place(Pos::new(6, 0), Some(Piece { kind: PieceKind::King, color: Color::White })); // g1
        has_g_file_pawn.place(Pos::new(6, 1), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // g2
        has_g_file_pawn.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));

        let mut open_g_file = has_g_file_pawn.clone();
        open_g_file.place(Pos::new(6, 1), None);

        assert!(evaluate(&has_g_file_pawn) > evaluate(&open_g_file));
    }

    #[test]
    fn king_safety_matters_more_with_queens_on_than_after_theyre_traded() {
        // Same White-shield-vs-exposed gap, but one pair keeps both queens (and a
        // rook each) on the board and the other has no queens. The material swing
        // from removing White's shield pawns is identical in both pairs, so it
        // cancels out of the comparison below -- only the king-safety weighting
        // difference should survive.
        fn position(color_has_queens: bool, white_shielded: bool) -> Board {
            let mut board = Board::empty(Color::White);
            place_shield(&mut board, Color::White, 6, 0, white_shielded); // g1
            place_shield(&mut board, Color::Black, 6, 7, true); // g8, always shielded
            board.place(Pos::new(0, 0), Some(Piece { kind: PieceKind::Rook, color: Color::White }));
            board.place(Pos::new(0, 7), Some(Piece { kind: PieceKind::Rook, color: Color::Black }));
            if color_has_queens {
                board.place(Pos::new(3, 0), Some(Piece { kind: PieceKind::Queen, color: Color::White }));
                board.place(Pos::new(3, 7), Some(Piece { kind: PieceKind::Queen, color: Color::Black }));
            }
            board
        }

        let with_queens_gap = evaluate(&position(true, true)) - evaluate(&position(true, false));
        let without_queens_gap = evaluate(&position(false, true)) - evaluate(&position(false, false));

        assert!(with_queens_gap > 0, "an intact shield should score better than none, queens on");
        assert!(without_queens_gap > 0, "an intact shield should score better than none, queens off");
        assert!(
            with_queens_gap > without_queens_gap,
            "king safety should matter more with queens on the board than after they're traded"
        );
    }

    #[test]
    fn is_center_square_covers_exactly_the_four_middle_squares() {
        assert!(is_center_square(Pos::new(3, 3)));
        assert!(is_center_square(Pos::new(3, 4)));
        assert!(is_center_square(Pos::new(4, 3)));
        assert!(is_center_square(Pos::new(4, 4)));
        assert!(!is_center_square(Pos::new(2, 3)));
        assert!(!is_center_square(Pos::new(0, 0)));
    }

    #[test]
    fn is_in_king_zone_covers_the_surrounding_ring_but_not_beyond() {
        let king = Pos::new(4, 4);
        assert!(is_in_king_zone(Pos::new(3, 3), king));
        assert!(is_in_king_zone(Pos::new(5, 5), king));
        assert!(is_in_king_zone(Pos::new(4, 5), king));
        assert!(!is_in_king_zone(Pos::new(6, 6), king));
        assert!(!is_in_king_zone(Pos::new(4, 6), king));
    }

    #[test]
    fn rook_file_bonus_rewards_open_over_semi_open_over_closed() {
        let mut closed = Board::empty(Color::White);
        closed.place(Pos::new(3, 0), Some(Piece { kind: PieceKind::Rook, color: Color::White })); // d1
        closed.place(Pos::new(3, 1), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // d2, own pawn
        assert_eq!(rook_file_bonus(&closed, Pos::new(3, 0), Color::White), 0);

        let mut semi_open = Board::empty(Color::White);
        semi_open.place(Pos::new(3, 6), Some(Piece { kind: PieceKind::Pawn, color: Color::Black })); // d7, enemy only
        assert_eq!(rook_file_bonus(&semi_open, Pos::new(3, 0), Color::White), ROOK_SEMI_OPEN_FILE_BONUS);

        let open = Board::empty(Color::White);
        assert_eq!(rook_file_bonus(&open, Pos::new(3, 0), Color::White), ROOK_OPEN_FILE_BONUS);

        assert!(ROOK_OPEN_FILE_BONUS > ROOK_SEMI_OPEN_FILE_BONUS);
    }

    #[test]
    fn a_centralized_knight_is_more_active_than_a_cornered_one() {
        let mut board = Board::empty(Color::White);
        board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
        board.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));

        board.place(Pos::new(4, 4), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // e5
        let central = piece_activity_score(&board, Pos::new(4, 4), PieceKind::Knight, Color::White);
        board.place(Pos::new(4, 4), None);

        board.place(Pos::new(0, 0), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // a1
        let cornered = piece_activity_score(&board, Pos::new(0, 0), PieceKind::Knight, Color::White);

        assert!(central > cornered);
    }

    #[test]
    fn activity_term_favors_the_side_with_the_more_active_rook() {
        let mut board = Board::empty(Color::White);
        board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
        board.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));

        // White's rook sits on a fully open file; Black's identical rook is
        // boxed in behind its own pawn on a closed file.
        board.place(Pos::new(0, 3), Some(Piece { kind: PieceKind::Rook, color: Color::White })); // a4, open file
        board.place(Pos::new(7, 3), Some(Piece { kind: PieceKind::Rook, color: Color::Black })); // h4
        board.place(Pos::new(7, 4), Some(Piece { kind: PieceKind::Pawn, color: Color::Black })); // h5, blocks its own rook
        board.place(Pos::new(7, 2), Some(Piece { kind: PieceKind::Pawn, color: Color::Black })); // h3, blocks it in too

        assert!(activity_term(&board) > 0);
    }

    #[test]
    fn defenders_of_finds_every_friendly_piece_covering_the_square_and_no_others() {
        let mut board = Board::empty(Color::White);
        board.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // d4
        board.place(Pos::new(2, 2), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // c3, defends d4
        board.place(Pos::new(3, 0), Some(Piece { kind: PieceKind::Rook, color: Color::White })); // d1, defends d4 via file
        board.place(Pos::new(0, 0), Some(Piece { kind: PieceKind::Rook, color: Color::White })); // a1, off-line, does not

        let coverage = all_piece_coverage(&board);
        let defenders = defenders_of(&coverage, Pos::new(3, 3), Color::White);
        assert_eq!(defenders.len(), 2);
        assert!(defenders.contains(&Pos::new(2, 2)));
        assert!(defenders.contains(&Pos::new(3, 0)));
    }

    #[test]
    fn security_term_rewards_a_pawn_defended_piece_over_an_undefended_one() {
        let mut defended = Board::empty(Color::White);
        defended.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // d4
        defended.place(Pos::new(2, 2), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // c3

        let mut undefended = Board::empty(Color::White);
        undefended.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Knight, color: Color::White }));

        assert!(security_term(&defended) > security_term(&undefended));
    }

    #[test]
    fn security_term_penalizes_a_single_undefended_piece_by_exactly_the_penalty() {
        let mut board = Board::empty(Color::White);
        board.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Rook, color: Color::White }));
        assert_eq!(security_term(&board), UNDEFENDED_PENALTY);
    }

    #[test]
    fn security_term_rewards_redundant_defense() {
        // A blocking pawn between the rook and the bishop leaves the bishop with
        // only its knight defender; removing that pawn (and nothing else) lets
        // the rook defend it too. The rook's own (undefended) status is
        // unaffected either way, so this isolates the "multiple defenders" bonus.
        let mut single_defender = Board::empty(Color::White);
        single_defender.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Bishop, color: Color::White })); // d4
        single_defender.place(Pos::new(1, 2), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // b3
        single_defender.place(Pos::new(3, 0), Some(Piece { kind: PieceKind::Rook, color: Color::White })); // d1
        single_defender.place(Pos::new(3, 1), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // d2, blocks d1-d4

        let mut multiple_defenders = single_defender.clone();
        multiple_defenders.place(Pos::new(3, 1), None); // unblock the file

        assert_eq!(
            security_term(&multiple_defenders) - security_term(&single_defender),
            MULTIPLE_DEFENDERS_BONUS
        );
    }

    #[test]
    fn security_term_rewards_connected_rooks() {
        let mut connected = Board::empty(Color::White);
        connected.place(Pos::new(0, 0), Some(Piece { kind: PieceKind::Rook, color: Color::White })); // a1
        connected.place(Pos::new(7, 0), Some(Piece { kind: PieceKind::Rook, color: Color::White })); // h1

        let mut blocked = connected.clone();
        blocked.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // e1, splits the rank

        // Connected rooks get the explicit bonus *and* stop being individually
        // "undefended" (each now covers the other's square), so the gap is
        // bigger than CONNECTED_ROOKS_BONUS alone -- both effects are real and
        // correct, so this only checks the direction, not an exact delta.
        assert!(security_term(&connected) > security_term(&blocked));
    }

    #[test]
    fn security_term_penalizes_an_overloaded_sole_defender() {
        // One bishop as the only defender of two different knights, versus each
        // knight having its own separate pawn defender.
        let mut overloaded = Board::empty(Color::White);
        overloaded.place(Pos::new(2, 2), Some(Piece { kind: PieceKind::Bishop, color: Color::White })); // c3
        overloaded.place(Pos::new(1, 3), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // b4
        overloaded.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // d4

        let mut separate = Board::empty(Color::White);
        separate.place(Pos::new(1, 3), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // b4
        separate.place(Pos::new(0, 2), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // a3
        separate.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Knight, color: Color::White })); // d4
        separate.place(Pos::new(4, 2), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // e3

        assert!(security_term(&separate) > security_term(&overloaded));
    }
}
