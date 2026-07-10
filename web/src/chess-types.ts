export type Color = "White" | "Black";

export type PieceKind = "Pawn" | "Knight" | "Bishop" | "Rook" | "Queen" | "King";

export type CastleSide = "Kingside" | "Queenside";

export interface Pos {
  file: number;
  rank: number;
}

export interface Piece {
  kind: PieceKind;
  color: Color;
}

export interface PlacedPiece {
  pos: Pos;
  piece: Piece;
}

export interface Move {
  from: Pos;
  to: Pos;
  promotion: PieceKind | null;
  is_en_passant: boolean;
  castle: CastleSide | null;
}

export type GameStatus =
  | "in_progress"
  | "checkmate_white_wins"
  | "checkmate_black_wins"
  | "stalemate"
  | "draw_fifty_move_rule"
  | "draw_insufficient_material"
  | "draw_repetition";
