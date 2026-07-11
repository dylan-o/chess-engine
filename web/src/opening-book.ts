import type { PieceKind, Pos } from "./chess-types";

const EXPLORER_URL = "https://explorer.lichess.org/masters";
const FETCH_TIMEOUT_MS = 5000;

const FIRST_MOVE_THRESHOLD = 0.05;
const DEFAULT_THRESHOLD = 0.1;

/** First 5 full moves (5 plies per side) -- past this, fall back to normal search. */
export const OPENING_BOOK_PLY_LIMIT = 10;

interface ExplorerMove {
  uci: string;
  white: number;
  draws: number;
  black: number;
}

interface ExplorerResponse {
  moves: ExplorerMove[];
}

export interface BookMove {
  from: Pos;
  to: Pos;
  promotion?: PieceKind;
}

const PROMOTION_FROM_UCI: Record<string, PieceKind> = {
  q: "Queen",
  r: "Rook",
  b: "Bishop",
  n: "Knight",
};

const PROMOTION_TO_UCI: Record<PieceKind, string> = {
  Queen: "q",
  Rook: "r",
  Bishop: "b",
  Knight: "n",
  Pawn: "",
  King: "",
};

function fileToLetter(file: number): string {
  return String.fromCharCode("a".charCodeAt(0) + file);
}

function fileFromLetter(letter: string): number {
  return letter.charCodeAt(0) - "a".charCodeAt(0);
}

export function uciFromMove(move: { from: Pos; to: Pos; promotion?: PieceKind | null }): string {
  const from = `${fileToLetter(move.from.file)}${move.from.rank + 1}`;
  const to = `${fileToLetter(move.to.file)}${move.to.rank + 1}`;
  const promo = move.promotion ? PROMOTION_TO_UCI[move.promotion] : "";
  return `${from}${to}${promo}`;
}

function moveFromUci(uci: string): BookMove {
  const from: Pos = { file: fileFromLetter(uci[0]), rank: Number(uci[1]) - 1 };
  const to: Pos = { file: fileFromLetter(uci[2]), rank: Number(uci[3]) - 1 };
  const promoChar = uci[4];
  const promotion = promoChar ? PROMOTION_FROM_UCI[promoChar] : undefined;
  return { from, to, promotion };
}

/**
 * Looks up a move from Lichess's public masters-games database
 * (https://explorer.lichess.org/masters), restricted to the first
 * OPENING_BOOK_PLY_LIMIT plies of the game. Among the moves masters actually
 * played from this exact position, only those appearing at least the required
 * threshold of the time are considered (5% for the game's very first move, 10%
 * otherwise); the choice among those is weighted by real relative frequency,
 * not picked uniformly.
 *
 * Returns null -- meaning "fall back to normal search" -- once past the ply
 * limit, when no move clears the threshold, or when the lookup itself fails
 * (offline, blocked, rate-limited, etc).
 */
export async function fetchBookMove(playedUci: string[]): Promise<BookMove | null> {
  if (playedUci.length >= OPENING_BOOK_PLY_LIMIT) return null;

  const threshold = playedUci.length === 0 ? FIRST_MOVE_THRESHOLD : DEFAULT_THRESHOLD;
  const url = new URL(EXPLORER_URL);
  if (playedUci.length > 0) url.searchParams.set("play", playedUci.join(","));

  let data: ExplorerResponse;
  try {
    const res = await fetch(url.toString(), { signal: AbortSignal.timeout(FETCH_TIMEOUT_MS) });
    if (!res.ok) return null;
    data = await res.json();
  } catch {
    return null;
  }

  const moves = data.moves ?? [];
  const total = moves.reduce((sum, m) => sum + m.white + m.draws + m.black, 0);
  if (total === 0) return null;

  const qualifying = moves
    .map((m) => ({ uci: m.uci, games: m.white + m.draws + m.black }))
    .filter((m) => m.games / total >= threshold);
  if (qualifying.length === 0) return null;

  const qualifyingTotal = qualifying.reduce((sum, m) => sum + m.games, 0);
  let roll = Math.random() * qualifyingTotal;
  for (const m of qualifying) {
    roll -= m.games;
    if (roll <= 0) return moveFromUci(m.uci);
  }
  return moveFromUci(qualifying[qualifying.length - 1].uci);
}
