use chess_engine::board::Board;
use chess_engine::types::{Color, GameStatus, Piece, PieceKind, Pos};
use chess_engine::Game;

#[test]
fn fools_mate_ends_in_checkmate_black_wins() {
    let mut game = Game::new();
    assert!(game.make_move(5, 1, 5, 2, None)); // 1. f3
    assert!(game.make_move(4, 6, 4, 4, None)); // e5
    assert!(game.make_move(6, 1, 6, 3, None)); // 2. g4
    assert!(game.make_move(3, 7, 7, 3, None)); // Qh4#
    assert_eq!(game.status(), "checkmate_black_wins");
}

#[test]
fn illegal_move_is_rejected() {
    let mut game = Game::new();
    // Pawn can't jump three squares.
    assert!(!game.make_move(4, 1, 4, 5, None));
    assert_eq!(game.status(), "in_progress");
}

#[test]
fn classic_king_and_queen_stalemate() {
    let mut board = Board::empty(Color::White);
    board.place(Pos::new(5, 5), Some(Piece { kind: PieceKind::King, color: Color::White })); // f6
    board.place(Pos::new(6, 5), Some(Piece { kind: PieceKind::Queen, color: Color::White })); // g6
    board.place(Pos::new(7, 7), Some(Piece { kind: PieceKind::King, color: Color::Black })); // h8

    board.apply_move(&chess_engine::types::Move::quiet(Pos::new(5, 5), Pos::new(5, 6))); // Kf6-f7

    assert!(board.legal_moves().is_empty());
    assert!(!board.in_check(Color::Black));
}

#[test]
fn engine_takes_a_free_rook_capture() {
    let mut board = Board::empty(Color::Black);
    board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White })); // e1
    board.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black })); // e8
    board.place(Pos::new(3, 3), Some(Piece { kind: PieceKind::Queen, color: Color::White })); // d4, undefended
    board.place(Pos::new(3, 7), Some(Piece { kind: PieceKind::Rook, color: Color::Black })); // d8, clear file to d4

    let best = chess_engine::search::find_best_move(&board, 2).expect("a legal move should exist");
    assert_eq!(best.from, Pos::new(3, 7));
    assert_eq!(best.to, Pos::new(3, 3));
}

#[test]
fn lone_kings_are_insufficient_material() {
    let mut board = Board::empty(Color::White);
    board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
    board.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));

    assert!(board.is_insufficient_material());
    assert_eq!(board.status(), GameStatus::DrawInsufficientMaterial);
}

#[test]
fn king_and_bishop_vs_king_is_insufficient() {
    let mut board = Board::empty(Color::White);
    board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
    board.place(Pos::new(2, 0), Some(Piece { kind: PieceKind::Bishop, color: Color::White })); // c1
    board.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));

    assert!(board.is_insufficient_material());
}

#[test]
fn same_colored_bishops_are_insufficient_but_opposite_colored_are_not() {
    let mut same_color = Board::empty(Color::White);
    same_color.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
    same_color.place(Pos::new(2, 0), Some(Piece { kind: PieceKind::Bishop, color: Color::White })); // c1, dark square
    same_color.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));
    same_color.place(Pos::new(5, 7), Some(Piece { kind: PieceKind::Bishop, color: Color::Black })); // f8, dark square
    assert!(same_color.is_insufficient_material());

    let mut opposite_color = Board::empty(Color::White);
    opposite_color.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
    opposite_color.place(Pos::new(2, 0), Some(Piece { kind: PieceKind::Bishop, color: Color::White })); // c1, dark square
    opposite_color.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));
    opposite_color.place(Pos::new(5, 6), Some(Piece { kind: PieceKind::Bishop, color: Color::Black })); // f7, light square
    assert!(!opposite_color.is_insufficient_material());
}

#[test]
fn fifty_move_rule_triggers_a_draw() {
    let mut board = Board::empty(Color::White);
    board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
    board.place(Pos::new(3, 0), Some(Piece { kind: PieceKind::Queen, color: Color::White }));
    board.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));
    board.place(Pos::new(3, 7), Some(Piece { kind: PieceKind::Queen, color: Color::Black }));
    board.halfmove_clock = 99;

    // A quiet queen move (no capture, no pawn move) ticks the clock to 100.
    board.apply_move(&chess_engine::types::Move::quiet(Pos::new(3, 0), Pos::new(3, 1)));

    assert_eq!(board.halfmove_clock, 100);
    assert_eq!(board.status(), GameStatus::DrawFiftyMoveRule);
}

#[test]
fn threefold_repetition_is_detected() {
    let mut game = Game::new();
    for _ in 0..2 {
        assert!(game.make_move(1, 0, 2, 2, None)); // Nb1-c3
        assert!(game.make_move(1, 7, 2, 5, None)); // Nb8-c6
        assert_eq!(game.status(), "in_progress");
        assert!(game.make_move(2, 2, 1, 0, None)); // Nc3-b1
        assert!(game.make_move(2, 5, 1, 7, None)); // Nc6-b8
    }
    assert_eq!(game.status(), "draw_repetition");
}

#[test]
fn pawn_offers_all_four_promotion_choices() {
    let mut board = Board::empty(Color::White);
    board.place(Pos::new(0, 6), Some(Piece { kind: PieceKind::Pawn, color: Color::White })); // a7
    board.place(Pos::new(4, 0), Some(Piece { kind: PieceKind::King, color: Color::White }));
    board.place(Pos::new(4, 7), Some(Piece { kind: PieceKind::King, color: Color::Black }));

    let moves = board.legal_moves_from(Pos::new(0, 6));
    let promotions: Vec<_> = moves.iter().filter(|m| m.to == Pos::new(0, 7)).collect();
    let mut kinds: Vec<PieceKind> = promotions.iter().map(|m| m.promotion.unwrap()).collect();
    kinds.sort_by_key(|k| format!("{k:?}"));
    assert_eq!(
        kinds,
        vec![PieceKind::Bishop, PieceKind::Knight, PieceKind::Queen, PieceKind::Rook]
    );

    let knight_promo = promotions.iter().find(|m| m.promotion == Some(PieceKind::Knight)).unwrap();
    let mut applied = board.clone();
    applied.apply_move(knight_promo);
    assert_eq!(
        applied.piece_at(Pos::new(0, 7)),
        Some(Piece { kind: PieceKind::Knight, color: Color::White })
    );
}

