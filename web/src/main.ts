import init, { Game } from "./wasm/chess_engine.js";
import { BoardRenderer, pieceImageUrl } from "./board-renderer";
import { BOARD_THEMES, PIECE_SETS } from "./chess-types";
import type { Color, GameStatus, Move, PieceKind, PieceSetName, PlacedPiece, Pos } from "./chess-types";
import { fetchBookMove, uciFromMove } from "./opening-book";

type GameMode = "vs-engine" | "local";

const ENGINE_DEPTH = 4;

const PIECE_SET_KEY = "chess-engine:piece-set";
const THEME_KEY = "chess-engine:theme";
const EVAL_BAR_KEY = "chess-engine:eval-bar";

// Logistic-curve steepness (in centipawns) used to squash the raw evaluation
// into a 0..1 "fraction of the bar White owns" -- 0 centipawns is an even 50/50
// split, and the curve saturates gracefully rather than clipping hard at large
// material swings.
const EVAL_BAR_SCALE = 400;

function loadPreferredEvalBarVisibility(): boolean {
  const stored = localStorage.getItem(EVAL_BAR_KEY);
  return stored === null ? true : stored === "shown";
}

function updateEvalBar(centipawns: number, flipped: boolean) {
  const fill = document.getElementById("eval-bar-fill") as HTMLDivElement;
  const label = document.getElementById("eval-bar-label")!;

  const whiteFraction = 1 / (1 + Math.exp(-centipawns / EVAL_BAR_SCALE));
  fill.style.top = "";
  fill.style.bottom = "";
  fill.style.height = `${whiteFraction * 100}%`;
  // White's own portion of the bar sits on whichever side of the board White
  // itself is on, so the bar stays visually consistent with a flipped board.
  if (flipped) {
    fill.style.top = "0";
  } else {
    fill.style.bottom = "0";
  }

  const pawns = centipawns / 100;
  const sign = pawns > 0 ? "+" : "";
  label.textContent = `${sign}${pawns.toFixed(1)}`;
}

function loadPreferredPieceSet(): PieceSetName {
  const stored = localStorage.getItem(PIECE_SET_KEY);
  return PIECE_SETS.includes(stored as PieceSetName) ? (stored as PieceSetName) : "cburnett";
}

function loadPreferredTheme(): string {
  const stored = localStorage.getItem(THEME_KEY);
  return stored && stored in BOARD_THEMES ? stored : "green";
}

function promptPromotionChoice(pieceSet: PieceSetName, color: Color): Promise<PieceKind> {
  const picker = document.getElementById("promotion-picker")!;
  const buttons = Array.from(picker.querySelectorAll<HTMLButtonElement>("button"));

  return new Promise((resolve) => {
    const onClick = (kind: PieceKind) => {
      picker.style.display = "none";
      for (const btn of buttons) btn.onclick = null;
      resolve(kind);
    };

    for (const btn of buttons) {
      const kind = (btn.dataset.kind ?? "Queen") as PieceKind;
      const img = btn.querySelector("img")!;
      img.src = pieceImageUrl(pieceSet, color, kind);
      btn.onclick = () => onClick(kind);
    }

    picker.style.display = "flex";
  });
}

async function main() {
  const statusEl = document.getElementById("status")!;
  const canvas = document.getElementById("board") as HTMLCanvasElement;
  const pieceSetSelect = document.getElementById("piece-set-select") as HTMLSelectElement;
  const themeSelect = document.getElementById("theme-select") as HTMLSelectElement;
  const setupScreen = document.getElementById("setup-screen")!;
  const setupColorGroup = document.getElementById("setup-color-group")!;
  const startGameBtn = document.getElementById("start-game-btn") as HTMLButtonElement;
  const flipBoardBtn = document.getElementById("flip-board-btn") as HTMLButtonElement;
  const evalBarToggle = document.getElementById("eval-bar-toggle") as HTMLInputElement;
  const evalBarWrap = document.getElementById("eval-bar-wrap")!;
  const renderer = new BoardRenderer(canvas);

  evalBarToggle.checked = loadPreferredEvalBarVisibility();
  evalBarWrap.style.display = evalBarToggle.checked ? "flex" : "none";
  updateEvalBar(0, false);

  const initialPieceSet = loadPreferredPieceSet();
  const initialThemeName = loadPreferredTheme();
  pieceSetSelect.value = initialPieceSet;
  themeSelect.value = initialThemeName;
  renderer.pieceSet = initialPieceSet;
  renderer.theme = BOARD_THEMES[initialThemeName];

  await Promise.all([init(), renderer.ensurePieceSetLoaded(initialPieceSet)]);

  pieceSetSelect.addEventListener("change", async () => {
    const set = pieceSetSelect.value as PieceSetName;
    await renderer.ensurePieceSetLoaded(set);
    renderer.pieceSet = set;
    localStorage.setItem(PIECE_SET_KEY, set);
    render();
  });

  themeSelect.addEventListener("change", () => {
    const themeName = themeSelect.value;
    renderer.theme = BOARD_THEMES[themeName];
    localStorage.setItem(THEME_KEY, themeName);
    render();
  });

  for (const radio of document.querySelectorAll<HTMLInputElement>('input[name="setup-mode"]')) {
    radio.addEventListener("change", () => {
      setupColorGroup.style.display = radio.value === "local" && radio.checked ? "none" : "flex";
    });
  }

  // render() is reassigned once a game session starts; before that, it's a no-op
  // (the setup screen sits on top of an otherwise blank board).
  let render: () => void = () => {};

  flipBoardBtn.addEventListener("click", () => {
    renderer.flipped = !renderer.flipped;
    render();
  });

  evalBarToggle.addEventListener("change", () => {
    evalBarWrap.style.display = evalBarToggle.checked ? "flex" : "none";
    localStorage.setItem(EVAL_BAR_KEY, evalBarToggle.checked ? "shown" : "hidden");
    render();
  });

  startGameBtn.addEventListener("click", () => {
    const mode = (document.querySelector<HTMLInputElement>('input[name="setup-mode"]:checked')?.value ??
      "vs-engine") as GameMode;
    const humanColor = (document.querySelector<HTMLInputElement>('input[name="setup-color"]:checked')?.value ??
      "White") as Color;

    renderer.flipped = mode === "vs-engine" && humanColor === "Black";
    setupScreen.style.display = "none";
    render = beginGame(mode, humanColor);
  });

  function beginGame(mode: GameMode, humanColor: Color): () => void {
    const game = new Game();
    let selected: Pos | null = null;
    let legalMoves: Move[] = [];
    let engineThinking = false;
    let awaitingPromotion = false;
    const playedUci: string[] = [];

    function currentStatus(): GameStatus {
      return game.status() as GameStatus;
    }

    function sideToMoveColor(): Color {
      return game.side_to_move() === "white" ? "White" : "Black";
    }

    function renderGame() {
      const pieces = game.board_state() as PlacedPiece[];
      renderer.draw(pieces, selected, legalMoves, currentStatus());
      updateStatusText();
      if (evalBarToggle.checked) {
        updateEvalBar(game.evaluate(), renderer.flipped);
      }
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
      } else if (awaitingPromotion) {
        statusEl.textContent = "Choose a piece to promote to.";
      } else if (mode === "local") {
        statusEl.textContent = `${sideToMoveColor()} to move.`;
      } else if (engineThinking) {
        statusEl.textContent = "Engine is thinking...";
      } else {
        statusEl.textContent = sideToMoveColor() === humanColor ? "Your move." : "Engine's move.";
      }
    }

    async function maybePlayEngineMove() {
      if (mode !== "vs-engine") return;
      if (currentStatus() !== "in_progress") return;
      if (sideToMoveColor() === humanColor) return;

      engineThinking = true;
      renderGame();

      // Yield a frame so "Engine is thinking..." actually paints before the
      // (synchronous, potentially slow) search call blocks the main thread.
      await new Promise((resolve) => requestAnimationFrame(resolve));

      const bookMove = await fetchBookMove(playedUci);
      if (bookMove) {
        game.make_move(bookMove.from.file, bookMove.from.rank, bookMove.to.file, bookMove.to.rank, bookMove.promotion);
        playedUci.push(uciFromMove(bookMove));
      } else {
        const played = game.apply_best_move(ENGINE_DEPTH) as Move | null;
        if (played) playedUci.push(uciFromMove(played));
      }

      engineThinking = false;
      renderGame();
    }

    canvas.addEventListener("click", async (event) => {
      if (engineThinking || awaitingPromotion || currentStatus() !== "in_progress") return;
      if (mode === "vs-engine" && sideToMoveColor() !== humanColor) return;

      const rect = canvas.getBoundingClientRect();
      const x = ((event.clientX - rect.left) / rect.width) * canvas.width;
      const y = ((event.clientY - rect.top) / rect.height) * canvas.height;
      const square = renderer.pixelToSquare(x, y);
      if (!square) return;

      const candidates = selected
        ? legalMoves.filter((m) => m.to.file === square.file && m.to.rank === square.rank)
        : [];

      if (selected && candidates.length > 0) {
        const from = selected;
        const movingColor = sideToMoveColor();
        selected = null;
        legalMoves = [];
        renderGame();

        let promotion: PieceKind | undefined;
        if (candidates.length > 1) {
          awaitingPromotion = true;
          renderGame();
          promotion = await promptPromotionChoice(renderer.pieceSet, movingColor);
          awaitingPromotion = false;
        }

        game.make_move(from.file, from.rank, square.file, square.rank, promotion);
        playedUci.push(uciFromMove({ from, to: square, promotion }));
        renderGame();
        void maybePlayEngineMove();
        return;
      }

      const pieces = game.board_state() as PlacedPiece[];
      const clicked = pieces.find((p) => p.pos.file === square.file && p.pos.rank === square.rank);
      if (clicked && clicked.piece.color === sideToMoveColor()) {
        selected = square;
        legalMoves = game.legal_moves_from(square.file, square.rank) as Move[];
      } else {
        selected = null;
        legalMoves = [];
      }
      renderGame();
    });

    renderGame();
    void maybePlayEngineMove();

    return renderGame;
  }
}

main().catch((err) => {
  console.error(err);
  const statusEl = document.getElementById("status");
  if (statusEl) statusEl.textContent = `Failed to load: ${err}`;
});
