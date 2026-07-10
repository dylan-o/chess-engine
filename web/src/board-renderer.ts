import type { GameStatus, Move, PlacedPiece, Pos } from "./chess-types";

const FILE_A = 73;
const SQUARE = 92;
const RANK_1 = 715;
const BOARD_TOP = RANK_1 - SQUARE * 7; // y of rank 8's top edge
const PIECE_SIZE = 85;

const IMAGE_NAMES = [
  "chess_board",
  "white_pawn",
  "white_knight",
  "white_bishop",
  "white_rook",
  "white_queen",
  "white_king",
  "black_pawn",
  "black_knight",
  "black_bishop",
  "black_rook",
  "black_queen",
  "black_king",
  "selection_square",
  "highlight_circle",
] as const;

export class BoardRenderer {
  private ctx: CanvasRenderingContext2D;
  private images = new Map<string, HTMLImageElement>();

  constructor(private canvas: HTMLCanvasElement) {
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Canvas 2D context unavailable");
    this.ctx = ctx;
  }

  async loadImages(): Promise<void> {
    await Promise.all(IMAGE_NAMES.map((name) => this.loadImage(name)));
  }

  private loadImage(name: string): Promise<void> {
    return new Promise((resolve, reject) => {
      const img = new Image();
      img.onload = () => {
        this.images.set(name, img);
        resolve();
      };
      img.onerror = () => reject(new Error(`Failed to load image: ${name}`));
      img.src = `/images/${name}.png`;
    });
  }

  static fileToX(file: number): number {
    return FILE_A + SQUARE * file;
  }

  static rankToY(rank: number): number {
    return RANK_1 - SQUARE * rank;
  }

  /** Converts canvas pixel coordinates to a board square, or null if outside the 8x8 grid. */
  static pixelToSquare(x: number, y: number): Pos | null {
    const file = Math.floor((x - FILE_A) / SQUARE);
    const rowFromTop = Math.floor((y - BOARD_TOP) / SQUARE);
    const rank = 7 - rowFromTop;
    if (file < 0 || file > 7 || rank < 0 || rank > 7) return null;
    return { file, rank };
  }

  private image(name: string): HTMLImageElement {
    const img = this.images.get(name);
    if (!img) throw new Error(`Image not loaded: ${name}`);
    return img;
  }

  draw(pieces: PlacedPiece[], selected: Pos | null, legalMoves: Move[], status: GameStatus): void {
    const ctx = this.ctx;
    ctx.drawImage(this.image("chess_board"), 0, 0);

    if (selected) {
      ctx.drawImage(
        this.image("selection_square"),
        BoardRenderer.fileToX(selected.file),
        BoardRenderer.rankToY(selected.rank),
      );
    }

    for (const move of legalMoves) {
      ctx.drawImage(
        this.image("highlight_circle"),
        BoardRenderer.fileToX(move.to.file) + 23,
        BoardRenderer.rankToY(move.to.rank) + 23,
      );
    }

    for (const { pos, piece } of pieces) {
      const name = `${piece.color.toLowerCase()}_${piece.kind.toLowerCase()}`;
      ctx.drawImage(
        this.image(name),
        BoardRenderer.fileToX(pos.file),
        BoardRenderer.rankToY(pos.rank),
        PIECE_SIZE,
        PIECE_SIZE,
      );
    }

    if (status !== "in_progress") {
      this.drawGameOverOverlay(status);
    }
  }

  private drawGameOverOverlay(status: GameStatus): void {
    const ctx = this.ctx;
    let headline: string;
    let subtext: string;
    switch (status) {
      case "stalemate":
        headline = "STALEMATE";
        subtext = "Draw";
        break;
      case "draw_fifty_move_rule":
        headline = "DRAW";
        subtext = "50-Move Rule";
        break;
      case "draw_insufficient_material":
        headline = "DRAW";
        subtext = "Insufficient Material";
        break;
      case "draw_repetition":
        headline = "DRAW";
        subtext = "Threefold Repetition";
        break;
      default:
        headline = "CHECKMATE";
        subtext = status === "checkmate_white_wins" ? "White Wins!" : "Black Wins!";
    }

    ctx.save();
    ctx.fillStyle = "rgba(0, 0, 0, 0.78)";
    const cx = 438;
    const cy = 438;
    const w = 620;
    const h = 240;
    const r = 24;
    ctx.beginPath();
    ctx.roundRect(cx - w / 2, cy - h / 2, w, h, r);
    ctx.fill();

    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = "rgb(255, 205, 0)";
    ctx.font = "bold 72px system-ui, sans-serif";
    ctx.fillText(headline, cx, cy - 43);

    ctx.fillStyle = "#fff";
    const maxSubtextWidth = w - 60;
    let subtextSize = 42;
    ctx.font = `${subtextSize}px system-ui, sans-serif`;
    while (ctx.measureText(subtext).width > maxSubtextWidth && subtextSize > 22) {
      subtextSize -= 2;
      ctx.font = `${subtextSize}px system-ui, sans-serif`;
    }
    ctx.fillText(subtext, cx, cy + 32);
    ctx.restore();
  }
}
