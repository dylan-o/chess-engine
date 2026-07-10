import type { BoardTheme, GameStatus, Move, PieceKind, PieceSetName, PlacedPiece, Pos } from "./chess-types";

const SQUARE = 92;
export const BOARD_SIZE = SQUARE * 8;

const PIECE_FILE_CODE: Record<PieceKind, string> = {
  Pawn: "P",
  Knight: "N",
  Bishop: "B",
  Rook: "R",
  Queen: "Q",
  King: "K",
};

export function pieceImageUrl(set: PieceSetName, color: "White" | "Black", kind: PieceKind): string {
  const colorCode = color === "White" ? "w" : "b";
  return `/pieces/${set}/${colorCode}${PIECE_FILE_CODE[kind]}.svg`;
}

export class BoardRenderer {
  private ctx: CanvasRenderingContext2D;
  private pieceCache = new Map<PieceSetName, Map<string, HTMLImageElement>>();

  pieceSet: PieceSetName = "cburnett";
  theme: BoardTheme = { light: "#f0d9b5", dark: "#b58863" };
  flipped = false;

  constructor(private canvas: HTMLCanvasElement) {
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Canvas 2D context unavailable");
    this.ctx = ctx;
  }

  async ensurePieceSetLoaded(set: PieceSetName): Promise<void> {
    if (this.pieceCache.has(set)) return;

    const images = new Map<string, HTMLImageElement>();
    const colors: Array<"White" | "Black"> = ["White", "Black"];
    const kinds = Object.keys(PIECE_FILE_CODE) as PieceKind[];

    await Promise.all(
      colors.flatMap((color) =>
        kinds.map(
          (kind) =>
            new Promise<void>((resolve, reject) => {
              const img = new Image();
              img.onload = () => {
                images.set(`${color}_${kind}`, img);
                resolve();
              };
              img.onerror = () => reject(new Error(`Failed to load piece image: ${set}/${color}/${kind}`));
              img.src = pieceImageUrl(set, color, kind);
            }),
        ),
      ),
    );

    this.pieceCache.set(set, images);
  }

  fileToX(file: number): number {
    return SQUARE * (this.flipped ? 7 - file : file);
  }

  rankToY(rank: number): number {
    return SQUARE * (this.flipped ? rank : 7 - rank);
  }

  /** Converts canvas pixel coordinates to a board square, or null if outside the 8x8 grid. */
  pixelToSquare(x: number, y: number): Pos | null {
    const col = Math.floor(x / SQUARE);
    const row = Math.floor(y / SQUARE);
    const file = this.flipped ? 7 - col : col;
    const rank = this.flipped ? row : 7 - row;
    if (file < 0 || file > 7 || rank < 0 || rank > 7) return null;
    return { file, rank };
  }

  private pieceImage(color: "White" | "Black", kind: PieceKind): HTMLImageElement {
    const set = this.pieceCache.get(this.pieceSet);
    const img = set?.get(`${color}_${kind}`);
    if (!img) throw new Error(`Piece set not loaded: ${this.pieceSet}`);
    return img;
  }

  draw(pieces: PlacedPiece[], selected: Pos | null, legalMoves: Move[], status: GameStatus): void {
    const ctx = this.ctx;

    for (let file = 0; file < 8; file++) {
      for (let rank = 0; rank < 8; rank++) {
        ctx.fillStyle = (file + rank) % 2 === 0 ? this.theme.dark : this.theme.light;
        ctx.fillRect(this.fileToX(file), this.rankToY(rank), SQUARE, SQUARE);
      }
    }

    if (selected) {
      ctx.fillStyle = "rgba(255, 205, 0, 0.5)";
      ctx.fillRect(this.fileToX(selected.file), this.rankToY(selected.rank), SQUARE, SQUARE);
    }

    const occupied = new Set(pieces.map((p) => `${p.pos.file},${p.pos.rank}`));
    const targetSquares = new Set(legalMoves.map((m) => `${m.to.file},${m.to.rank}`));
    for (const key of targetSquares) {
      const [file, rank] = key.split(",").map(Number);
      const cx = this.fileToX(file) + SQUARE / 2;
      const cy = this.rankToY(rank) + SQUARE / 2;
      ctx.fillStyle = "rgba(20, 20, 20, 0.35)";
      ctx.beginPath();
      if (occupied.has(key)) {
        ctx.arc(cx, cy, SQUARE / 2 - 4, 0, Math.PI * 2);
        ctx.lineWidth = 6;
        ctx.strokeStyle = "rgba(20, 20, 20, 0.35)";
        ctx.stroke();
      } else {
        ctx.arc(cx, cy, SQUARE / 6, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    for (const { pos, piece } of pieces) {
      ctx.drawImage(
        this.pieceImage(piece.color, piece.kind),
        this.fileToX(pos.file),
        this.rankToY(pos.rank),
        SQUARE,
        SQUARE,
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
    const cx = BOARD_SIZE / 2;
    const cy = BOARD_SIZE / 2;
    const w = BOARD_SIZE * 0.7;
    const h = BOARD_SIZE * 0.27;
    const r = 20;
    ctx.fillStyle = "rgba(0, 0, 0, 0.78)";
    ctx.beginPath();
    ctx.roundRect(cx - w / 2, cy - h / 2, w, h, r);
    ctx.fill();

    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = "rgb(255, 205, 0)";
    ctx.font = "bold 60px system-ui, sans-serif";
    ctx.fillText(headline, cx, cy - h * 0.18);

    ctx.fillStyle = "#fff";
    const maxSubtextWidth = w - 50;
    let subtextSize = 34;
    ctx.font = `${subtextSize}px system-ui, sans-serif`;
    while (ctx.measureText(subtext).width > maxSubtextWidth && subtextSize > 18) {
      subtextSize -= 2;
      ctx.font = `${subtextSize}px system-ui, sans-serif`;
    }
    ctx.fillText(subtext, cx, cy + h * 0.24);
    ctx.restore();
  }
}
