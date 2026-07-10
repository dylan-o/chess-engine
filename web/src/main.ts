import init, { Game } from "./wasm/chess_engine.js";
import { BoardRenderer } from "./board-renderer";
import type { GameStatus, Move, PlacedPiece, Pos } from "./chess-types";

const ENGINE_DEPTH = 3;
const HUMAN_COLOR = "White";

async function main() {
  const statusEl = document.getElementById("status")!;
  const canvas = document.getElementById("board") as HTMLCanvasElement;
  const renderer = new BoardRenderer(canvas);

  await Promise.all([init(), renderer.loadImages()]);

  const game = new Game();
  let selected: Pos | null = null;
  let legalMoves: Move[] = [];
  let engineThinking = false;

  function currentStatus(): GameStatus {
    return game.status() as GameStatus;
  }

  function render() {
    const pieces = game.board_state() as PlacedPiece[];
    renderer.draw(pieces, selected, legalMoves, currentStatus());
    updateStatusText();
  }

  function updateStatusText() {
    const status = currentStatus();
    if (status === "checkmate_white_wins") {
      statusEl.textContent = "Checkmate — White wins!";
    } else if (status === "checkmate_black_wins") {
      statusEl.textContent = "Checkmate — Black wins!";
    } else if (status === "stalemate") {
      statusEl.textContent = "Stalemate — draw.";
    } else if (status === "draw_fifty_move_rule") {
      statusEl.textContent = "Draw — 50-move rule.";
    } else if (status === "draw_insufficient_material") {
      statusEl.textContent = "Draw — insufficient material.";
    } else if (status === "draw_repetition") {
      statusEl.textContent = "Draw — threefold repetition.";
    } else if (engineThinking) {
      statusEl.textContent = "Engine is thinking...";
    } else {
      statusEl.textContent = game.side_to_move() === HUMAN_COLOR.toLowerCase() ? "Your move." : "Engine's move.";
    }
  }

  async function maybePlayEngineMove() {
    if (currentStatus() !== "in_progress") return;
    if (game.side_to_move() === HUMAN_COLOR.toLowerCase()) return;

    engineThinking = true;
    render();

    // Yield a frame so "Engine is thinking..." actually paints before the
    // (synchronous, potentially slow) search call blocks the main thread.
    await new Promise((resolve) => requestAnimationFrame(resolve));
    game.apply_best_move(ENGINE_DEPTH);

    engineThinking = false;
    render();
  }

  canvas.addEventListener("click", (event) => {
    if (engineThinking || currentStatus() !== "in_progress") return;
    if (game.side_to_move() !== HUMAN_COLOR.toLowerCase()) return;

    const rect = canvas.getBoundingClientRect();
    const x = ((event.clientX - rect.left) / rect.width) * canvas.width;
    const y = ((event.clientY - rect.top) / rect.height) * canvas.height;
    const square = BoardRenderer.pixelToSquare(x, y);
    if (!square) return;

    if (selected && legalMoves.some((m) => m.to.file === square.file && m.to.rank === square.rank)) {
      game.make_move(selected.file, selected.rank, square.file, square.rank);
      selected = null;
      legalMoves = [];
      render();
      void maybePlayEngineMove();
      return;
    }

    const pieces = game.board_state() as PlacedPiece[];
    const clicked = pieces.find((p) => p.pos.file === square.file && p.pos.rank === square.rank);
    if (clicked && clicked.piece.color === HUMAN_COLOR) {
      selected = square;
      legalMoves = game.legal_moves_from(square.file, square.rank) as Move[];
    } else {
      selected = null;
      legalMoves = [];
    }
    render();
  });

  render();
}

main().catch((err) => {
  console.error(err);
  const statusEl = document.getElementById("status");
  if (statusEl) statusEl.textContent = `Failed to load: ${err}`;
});
