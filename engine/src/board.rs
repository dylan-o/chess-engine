use crate::types::*;

#[derive(Debug, Clone)]
pub struct Board {
    squares: [[Option<Piece>; 8]; 8], // [file][rank]
    pub side_to_move: Color,
    pub castling: CastlingRights,
    /// Square a pawn skipped over on its last double-step, capturable via en passant this move only.
    pub en_passant_target: Option<Pos>,
    /// Half-moves since the last pawn move or capture; a draw at 100 (the 50-move rule).
    pub halfmove_clock: u32,
}

impl Board {
    pub fn starting_position() -> Self {
        let mut squares: [[Option<Piece>; 8]; 8] = [[None; 8]; 8];

        let back_rank = [
            PieceKind::Rook,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Queen,
            PieceKind::King,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Rook,
        ];

        for file in 0..8usize {
            squares[file][0] = Some(Piece { kind: back_rank[file], color: Color::White });
            squares[file][1] = Some(Piece { kind: PieceKind::Pawn, color: Color::White });
            squares[file][6] = Some(Piece { kind: PieceKind::Pawn, color: Color::Black });
            squares[file][7] = Some(Piece { kind: back_rank[file], color: Color::Black });
        }

        Board {
            squares,
            side_to_move: Color::White,
            castling: CastlingRights::default(),
            en_passant_target: None,
            halfmove_clock: 0,
        }
    }

    /// An empty board with no castling rights, useful for constructing test positions.
    pub fn empty(side_to_move: Color) -> Self {
        Board {
            squares: [[None; 8]; 8],
            side_to_move,
            castling: CastlingRights {
                white_kingside: false,
                white_queenside: false,
                black_kingside: false,
                black_queenside: false,
            },
            en_passant_target: None,
            halfmove_clock: 0,
        }
    }

    pub fn piece_at(&self, pos: Pos) -> Option<Piece> {
        if !pos.in_bounds() {
            return None;
        }
        self.squares[pos.file as usize][pos.rank as usize]
    }

    pub fn place(&mut self, pos: Pos, piece: Option<Piece>) {
        self.set(pos, piece);
    }

    fn set(&mut self, pos: Pos, piece: Option<Piece>) {
        self.squares[pos.file as usize][pos.rank as usize] = piece;
    }

    pub fn all_pieces(&self) -> Vec<(Pos, Piece)> {
        let mut result = Vec::with_capacity(32);
        for file in 0..8i8 {
            for rank in 0..8i8 {
                let pos = Pos::new(file, rank);
                if let Some(piece) = self.piece_at(pos) {
                    result.push((pos, piece));
                }
            }
        }
        result
    }

    pub fn placed_pieces(&self) -> Vec<PlacedPiece> {
        self.all_pieces()
            .into_iter()
            .map(|(pos, piece)| PlacedPiece { pos, piece })
            .collect()
    }

    pub(crate) fn king_pos(&self, color: Color) -> Option<Pos> {
        self.all_pieces()
            .into_iter()
            .find(|(_, p)| p.kind == PieceKind::King && p.color == color)
            .map(|(pos, _)| pos)
    }

    /// True if `pos` is attacked by any piece of `attacker` color, using pseudo attack
    /// patterns (ignores whether the attacker is pinned - irrelevant for "is this square covered").
    pub fn is_square_attacked(&self, pos: Pos, attacker: Color) -> bool {
        // Pawn attacks: a pawn attacks diagonally forward relative to its own color.
        let pawn_dir: i8 = if attacker == Color::White { -1 } else { 1 };
        for df in [-1i8, 1] {
            let candidate = pos.offset(df, pawn_dir);
            if let Some(p) = self.piece_at(candidate) {
                if p.color == attacker && p.kind == PieceKind::Pawn {
                    return true;
                }
            }
        }

        // Knight attacks.
        const KNIGHT_OFFSETS: [(i8, i8); 8] = [
            (1, 2), (2, 1), (2, -1), (1, -2),
            (-1, -2), (-2, -1), (-2, 1), (-1, 2),
        ];
        for (df, dr) in KNIGHT_OFFSETS {
            if let Some(p) = self.piece_at(pos.offset(df, dr)) {
                if p.color == attacker && p.kind == PieceKind::Knight {
                    return true;
                }
            }
        }

        // King attacks (adjacent squares).
        for df in -1i8..=1 {
            for dr in -1i8..=1 {
                if df == 0 && dr == 0 {
                    continue;
                }
                if let Some(p) = self.piece_at(pos.offset(df, dr)) {
                    if p.color == attacker && p.kind == PieceKind::King {
                        return true;
                    }
                }
            }
        }

        // Sliding pieces: bishop/rook/queen along rays.
        const DIAGONALS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
        const STRAIGHTS: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

        for (df, dr) in DIAGONALS {
            let mut cur = pos.offset(df, dr);
            while cur.in_bounds() {
                if let Some(p) = self.piece_at(cur) {
                    if p.color == attacker
                        && (p.kind == PieceKind::Bishop || p.kind == PieceKind::Queen)
                    {
                        return true;
                    }
                    break;
                }
                cur = cur.offset(df, dr);
            }
        }

        for (df, dr) in STRAIGHTS {
            let mut cur = pos.offset(df, dr);
            while cur.in_bounds() {
                if let Some(p) = self.piece_at(cur) {
                    if p.color == attacker
                        && (p.kind == PieceKind::Rook || p.kind == PieceKind::Queen)
                    {
                        return true;
                    }
                    break;
                }
                cur = cur.offset(df, dr);
            }
        }

        false
    }

    /// Every square the piece at `from` covers -- unlike `pseudo_moves_from`,
    /// this includes squares occupied by the piece's own side (what it
    /// *defends*, not just where it could legally move), and excludes pawns'
    /// forward pushes (a pawn doesn't attack/defend the square in front of
    /// it). Used by eval to figure out which pieces are defended and by whom.
    pub(crate) fn attacks_from(&self, from: Pos) -> Vec<Pos> {
        let Some(piece) = self.piece_at(from) else {
            return Vec::new();
        };
        let mut squares = Vec::new();

        match piece.kind {
            PieceKind::Pawn => {
                let dir: i8 = if piece.color == Color::White { 1 } else { -1 };
                for df in [-1i8, 1] {
                    let sq = from.offset(df, dir);
                    if sq.in_bounds() {
                        squares.push(sq);
                    }
                }
            }
            PieceKind::Knight => {
                const OFFSETS: [(i8, i8); 8] = [
                    (1, 2), (2, 1), (2, -1), (1, -2),
                    (-1, -2), (-2, -1), (-2, 1), (-1, 2),
                ];
                for (df, dr) in OFFSETS {
                    let sq = from.offset(df, dr);
                    if sq.in_bounds() {
                        squares.push(sq);
                    }
                }
            }
            PieceKind::King => {
                for df in -1i8..=1 {
                    for dr in -1i8..=1 {
                        if df == 0 && dr == 0 {
                            continue;
                        }
                        let sq = from.offset(df, dr);
                        if sq.in_bounds() {
                            squares.push(sq);
                        }
                    }
                }
            }
            PieceKind::Bishop | PieceKind::Rook | PieceKind::Queen => {
                let dirs: &[(i8, i8)] = match piece.kind {
                    PieceKind::Bishop => &[(1, 1), (1, -1), (-1, 1), (-1, -1)],
                    PieceKind::Rook => &[(1, 0), (-1, 0), (0, 1), (0, -1)],
                    _ => &[(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (-1, 0), (0, 1), (0, -1)],
                };
                for &(df, dr) in dirs {
                    let mut sq = from.offset(df, dr);
                    while sq.in_bounds() {
                        squares.push(sq);
                        if self.piece_at(sq).is_some() {
                            break;
                        }
                        sq = sq.offset(df, dr);
                    }
                }
            }
        }

        squares
    }

    pub fn in_check(&self, color: Color) -> bool {
        match self.king_pos(color) {
            Some(pos) => self.is_square_attacked(pos, color.opposite()),
            None => false,
        }
    }

    /// Pseudo-legal moves (ignores whether the mover's own king ends up in
    /// check) -- cheap enough to double as an activity/mobility count in eval.
    pub(crate) fn pseudo_moves_from(&self, from: Pos) -> Vec<Move> {
        let piece = match self.piece_at(from) {
            Some(p) => p,
            None => return Vec::new(),
        };
        let mut moves = Vec::new();

        match piece.kind {
            PieceKind::Pawn => self.pawn_moves(from, piece, &mut moves),
            PieceKind::Knight => {
                const OFFSETS: [(i8, i8); 8] = [
                    (1, 2), (2, 1), (2, -1), (1, -2),
                    (-1, -2), (-2, -1), (-2, 1), (-1, 2),
                ];
                for (df, dr) in OFFSETS {
                    self.add_step(from, piece, df, dr, &mut moves);
                }
            }
            PieceKind::Bishop => {
                for (df, dr) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    self.add_ray(from, piece, df, dr, &mut moves);
                }
            }
            PieceKind::Rook => {
                for (df, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    self.add_ray(from, piece, df, dr, &mut moves);
                }
            }
            PieceKind::Queen => {
                for (df, dr) in [
                    (1, 1), (1, -1), (-1, 1), (-1, -1),
                    (1, 0), (-1, 0), (0, 1), (0, -1),
                ] {
                    self.add_ray(from, piece, df, dr, &mut moves);
                }
            }
            PieceKind::King => {
                for df in -1i8..=1 {
                    for dr in -1i8..=1 {
                        if df == 0 && dr == 0 {
                            continue;
                        }
                        self.add_step(from, piece, df, dr, &mut moves);
                    }
                }
                self.add_castle_moves(from, piece, &mut moves);
            }
        }

        moves
    }

    fn add_step(&self, from: Pos, piece: Piece, df: i8, dr: i8, moves: &mut Vec<Move>) {
        let to = from.offset(df, dr);
        if !to.in_bounds() {
            return;
        }
        match self.piece_at(to) {
            Some(occupant) if occupant.color == piece.color => {}
            _ => moves.push(Move::quiet(from, to)),
        }
    }

    fn add_ray(&self, from: Pos, piece: Piece, df: i8, dr: i8, moves: &mut Vec<Move>) {
        let mut to = from.offset(df, dr);
        while to.in_bounds() {
            match self.piece_at(to) {
                None => {
                    moves.push(Move::quiet(from, to));
                }
                Some(occupant) => {
                    if occupant.color != piece.color {
                        moves.push(Move::quiet(from, to));
                    }
                    break;
                }
            }
            to = to.offset(df, dr);
        }
    }

    fn pawn_moves(&self, from: Pos, piece: Piece, moves: &mut Vec<Move>) {
        let dir: i8 = if piece.color == Color::White { 1 } else { -1 };
        let start_rank: i8 = if piece.color == Color::White { 1 } else { 6 };
        let promo_rank: i8 = if piece.color == Color::White { 7 } else { 0 };

        let one_step = from.offset(0, dir);
        if one_step.in_bounds() && self.piece_at(one_step).is_none() {
            self.push_pawn_move(from, one_step, promo_rank, moves);

            if from.rank == start_rank {
                let two_step = from.offset(0, dir * 2);
                if self.piece_at(two_step).is_none() {
                    moves.push(Move::quiet(from, two_step));
                }
            }
        }

        for df in [-1i8, 1] {
            let capture = from.offset(df, dir);
            if !capture.in_bounds() {
                continue;
            }
            if let Some(occupant) = self.piece_at(capture) {
                if occupant.color != piece.color {
                    self.push_pawn_move(from, capture, promo_rank, moves);
                }
            } else if Some(capture) == self.en_passant_target {
                moves.push(Move {
                    from,
                    to: capture,
                    promotion: None,
                    is_en_passant: true,
                    castle: None,
                });
            }
        }
    }

    const PROMOTION_KINDS: [PieceKind; 4] =
        [PieceKind::Queen, PieceKind::Rook, PieceKind::Bishop, PieceKind::Knight];

    fn push_pawn_move(&self, from: Pos, to: Pos, promo_rank: i8, moves: &mut Vec<Move>) {
        if to.rank == promo_rank {
            for kind in Self::PROMOTION_KINDS {
                moves.push(Move { from, to, promotion: Some(kind), is_en_passant: false, castle: None });
            }
        } else {
            moves.push(Move::quiet(from, to));
        }
    }

    fn add_castle_moves(&self, from: Pos, piece: Piece, moves: &mut Vec<Move>) {
        let (kingside, queenside, home_rank) = match piece.color {
            Color::White => (self.castling.white_kingside, self.castling.white_queenside, 0),
            Color::Black => (self.castling.black_kingside, self.castling.black_queenside, 7),
        };
        if from.rank != home_rank || from.file != 4 {
            return;
        }
        let opponent = piece.color.opposite();
        if self.in_check(piece.color) {
            return;
        }

        if kingside {
            let f_sq = Pos::new(5, home_rank);
            let g_sq = Pos::new(6, home_rank);
            let rook_sq = Pos::new(7, home_rank);
            let rook_ok = matches!(self.piece_at(rook_sq), Some(p) if p.kind == PieceKind::Rook && p.color == piece.color);
            if rook_ok
                && self.piece_at(f_sq).is_none()
                && self.piece_at(g_sq).is_none()
                && !self.is_square_attacked(f_sq, opponent)
                && !self.is_square_attacked(g_sq, opponent)
            {
                moves.push(Move { from, to: g_sq, promotion: None, is_en_passant: false, castle: Some(CastleSide::Kingside) });
            }
        }

        if queenside {
            let d_sq = Pos::new(3, home_rank);
            let c_sq = Pos::new(2, home_rank);
            let b_sq = Pos::new(1, home_rank);
            let rook_sq = Pos::new(0, home_rank);
            let rook_ok = matches!(self.piece_at(rook_sq), Some(p) if p.kind == PieceKind::Rook && p.color == piece.color);
            if rook_ok
                && self.piece_at(d_sq).is_none()
                && self.piece_at(c_sq).is_none()
                && self.piece_at(b_sq).is_none()
                && !self.is_square_attacked(d_sq, opponent)
                && !self.is_square_attacked(c_sq, opponent)
            {
                moves.push(Move { from, to: c_sq, promotion: None, is_en_passant: false, castle: Some(CastleSide::Queenside) });
            }
        }
    }

    fn all_pseudo_moves(&self, color: Color) -> Vec<Move> {
        let mut moves = Vec::new();
        for (pos, piece) in self.all_pieces() {
            if piece.color == color {
                moves.extend(self.pseudo_moves_from(pos));
            }
        }
        moves
    }

    /// Legal moves for the side to move: pseudo-legal moves filtered to those that
    /// do not leave the mover's own king in check.
    pub fn legal_moves(&self) -> Vec<Move> {
        let color = self.side_to_move;
        self.all_pseudo_moves(color)
            .into_iter()
            .filter(|mv| {
                let mut copy = self.clone();
                copy.apply_move(mv);
                !copy.in_check(color)
            })
            .collect()
    }

    pub fn legal_moves_from(&self, from: Pos) -> Vec<Move> {
        let color = self.side_to_move;
        self.pseudo_moves_from(from)
            .into_iter()
            .filter(|mv| {
                let mut copy = self.clone();
                copy.apply_move(mv);
                !copy.in_check(color)
            })
            .collect()
    }

    /// Applies a move to the board, updating castling rights, en passant target, and
    /// side to move. Assumes `mv` was produced by this board's own move generation.
    pub fn apply_move(&mut self, mv: &Move) {
        let piece = self.piece_at(mv.from).expect("apply_move: no piece at from-square");
        let mover_color = piece.color;
        let resets_halfmove_clock =
            piece.kind == PieceKind::Pawn || mv.is_en_passant || self.piece_at(mv.to).is_some();

        self.set(mv.from, None);

        if mv.is_en_passant {
            let captured_pawn_rank = mv.from.rank;
            self.set(Pos::new(mv.to.file, captured_pawn_rank), None);
            self.set(mv.to, Some(piece));
        } else if let Some(promo) = mv.promotion {
            self.set(mv.to, Some(Piece { kind: promo, color: mover_color }));
        } else {
            self.set(mv.to, Some(piece));
        }

        if let Some(side) = mv.castle {
            let home_rank = mv.from.rank;
            match side {
                CastleSide::Kingside => {
                    let rook = self.piece_at(Pos::new(7, home_rank));
                    self.set(Pos::new(7, home_rank), None);
                    self.set(Pos::new(5, home_rank), rook);
                }
                CastleSide::Queenside => {
                    let rook = self.piece_at(Pos::new(0, home_rank));
                    self.set(Pos::new(0, home_rank), None);
                    self.set(Pos::new(3, home_rank), rook);
                }
            }
        }

        // En passant target is only live for the immediately following move.
        self.en_passant_target = None;
        if piece.kind == PieceKind::Pawn && (mv.to.rank - mv.from.rank).abs() == 2 {
            let skipped_rank = (mv.to.rank + mv.from.rank) / 2;
            self.en_passant_target = Some(Pos::new(mv.from.file, skipped_rank));
        }

        // Update castling rights when kings/rooks move, or rooks are captured.
        match (mover_color, piece.kind) {
            (Color::White, PieceKind::King) => {
                self.castling.white_kingside = false;
                self.castling.white_queenside = false;
            }
            (Color::Black, PieceKind::King) => {
                self.castling.black_kingside = false;
                self.castling.black_queenside = false;
            }
            _ => {}
        }
        Self::clear_castling_right_for_square(&mut self.castling, mv.from);
        Self::clear_castling_right_for_square(&mut self.castling, mv.to);

        self.halfmove_clock = if resets_halfmove_clock { 0 } else { self.halfmove_clock + 1 };
        self.side_to_move = mover_color.opposite();
    }

    fn clear_castling_right_for_square(rights: &mut CastlingRights, pos: Pos) {
        match (pos.file, pos.rank) {
            (0, 0) => rights.white_queenside = false,
            (7, 0) => rights.white_kingside = false,
            (0, 7) => rights.black_queenside = false,
            (7, 7) => rights.black_kingside = false,
            _ => {}
        }
    }

    /// Terminal status from this position alone (checkmate, stalemate, the 50-move rule,
    /// and insufficient material). Threefold repetition needs move history, so it is
    /// tracked and checked separately by the caller.
    pub fn status(&self) -> GameStatus {
        if self.legal_moves().is_empty() {
            return if self.in_check(self.side_to_move) {
                match self.side_to_move {
                    Color::White => GameStatus::CheckmateBlackWins,
                    Color::Black => GameStatus::CheckmateWhiteWins,
                }
            } else {
                GameStatus::Stalemate
            };
        }

        if self.halfmove_clock >= 100 {
            return GameStatus::DrawFiftyMoveRule;
        }

        if self.is_insufficient_material() {
            return GameStatus::DrawInsufficientMaterial;
        }

        GameStatus::InProgress
    }

    /// True when neither side has enough material to ever force checkmate:
    /// king vs king, king+minor vs king, or king+bishop vs king+bishop with
    /// both bishops on the same colored squares.
    pub fn is_insufficient_material(&self) -> bool {
        let pieces = self.all_pieces();
        if pieces
            .iter()
            .any(|(_, p)| matches!(p.kind, PieceKind::Pawn | PieceKind::Rook | PieceKind::Queen))
        {
            return false;
        }

        let minors: Vec<(Pos, Piece)> = pieces
            .into_iter()
            .filter(|(_, p)| matches!(p.kind, PieceKind::Bishop | PieceKind::Knight))
            .collect();

        match minors.as_slice() {
            [] => true,
            [_single] => true,
            [(pos1, p1), (pos2, p2)] => {
                if p1.kind != PieceKind::Bishop || p2.kind != PieceKind::Bishop || p1.color == p2.color {
                    return false;
                }
                let square_color = |pos: &Pos| (pos.file + pos.rank).rem_euclid(2);
                square_color(pos1) == square_color(pos2)
            }
            _ => false,
        }
    }

    /// A snapshot used to detect threefold repetition: two positions with the
    /// same piece placement, side to move, castling rights, and en passant
    /// target are considered the same position.
    pub fn position_key(&self) -> PositionKey {
        let mut squares: [[Option<(PieceKind, Color)>; 8]; 8] = [[None; 8]; 8];
        for (pos, piece) in self.all_pieces() {
            squares[pos.file as usize][pos.rank as usize] = Some((piece.kind, piece.color));
        }
        PositionKey {
            squares,
            side_to_move: self.side_to_move,
            castling: self.castling,
            en_passant_target: self.en_passant_target,
        }
    }
}
