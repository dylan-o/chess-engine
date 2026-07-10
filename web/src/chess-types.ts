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

export type PieceSetName = "cburnett" | "merida" | "chessnut";

export interface BoardTheme {
  light: string;
  dark: string;
}

export const PIECE_SETS: PieceSetName[] = ["cburnett", "merida", "chessnut"];

export const BOARD_THEMES: Record<string, BoardTheme> = {
  green: { light: "#eeeed2", dark: "#769656" },
  brown: { light: "#f0d9b5", dark: "#b58863" },
  blue: { light: "#dee3e6", dark: "#8ca2ad" },
};
