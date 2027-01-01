#!/usr/bin/env python3
"""Extract, legally validate, normalize, and export the 4 v1.1.0 highlight games
from C:\\ShamataData\\gauntlet\\v110_berserk451_180p3.pgn into Docs/games/*.pgn
and inject the compact verified dataset into Docs/viewer.js.

Zero external dependencies (Python 3 stdlib only).
"""

from __future__ import annotations

import json
import pathlib
import re
import sys
from typing import Dict, List, Optional, Tuple

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC_PGN = pathlib.Path(r"C:\ShamataData\gauntlet\v110_berserk451_180p3.pgn")
GAMES_DIR = REPO_ROOT / "Docs" / "games"
VIEWER_JS = REPO_ROOT / "Docs" / "viewer.js"

# 1-indexed positions inside v110_berserk451_180p3.pgn
HIGHLIGHTS = [
    {
        "pgn_index": 18,
        "id": "r10-ne5",
        "filename": "v110-berserk-r10-ne5.pgn",
        "tab": "R10 · 17. Ne5!!",
        "title": "Round 10 — Pawns Storm & 17. Ne5!! Sacrifice",
        "blurb": (
            "Shamata launches b4–b5–bxa6 and sacrifices the knight with 17. Ne5!! "
            "(+7.81 at depth 16), crashing through to promotion on b8 and mate on move 46."
        ),
        "notes": {
            "13.b4": "Queenside pawn storm starts immediately.",
            "14.b5": "Ripping open Berserk's castled king.",
            "17.Ne5": "17. Ne5!! — NNUE spots the crushing attack; Berserk's eval drops sharply after dxe5.",
            "26.b8=Q": "The passed pawn promotes.",
            "46.Qxh5#": "Forced checkmate in 46 moves.",
        },
        "shamata_side": "w",
    },
    {
        "pgn_index": 21,
        "id": "r11-queen-sac",
        "filename": "v110-berserk-r11-queen-sac.pgn",
        "title": "Round 11 — 14. Nxf7! Queen Sacrifice & Rook Endgame",
        "tab": "R11 · 14. Nxf7!",
        "blurb": (
            "A bold positional sacrifice (14. Nxf7! Rxf7 15. Bxg6) leading into a queen-for-pieces "
            "imbalance (19. Kg1 Nxd1) and a disciplined 109-move conversion."
        ),
        "notes": {
            "14.Nxf7": "14. Nxf7! — opens the f-file and dark squares around Black's king.",
            "19.Kg1": "Allowing 19... Nxd1 in return for overwhelming piece coordination and attack.",
            "109.Qe2#": "Clean conversion after 109 moves.",
        },
        "shamata_side": "w",
    },
    {
        "pgn_index": 10,
        "id": "r05-counterattack",
        "filename": "v110-berserk-r05-counterattack.pgn",
        "tab": "R5 · Black 0-1",
        "title": "Round 5 — Sharp Black Counterattack",
        "tab_short": "R5 · 0-1",
        "blurb": (
            "With Black, Shamata seizes the initiative via 10... Nd4 and 14... Bb6, "
            "breaks open the kingside (22... Bxh3), and crashes into the 2nd rank (29... Rxa2)."
        ),
        "notes": {
            "10...Nd4": "Active central knight jump seizing tempo.",
            "14...Bb6": "Preserving the bishop pair aimed directly at White's king.",
            "22...Bxh3": "Opening the kingside shelter.",
            "29...Rxa2": "Invasion on the second rank seals the game.",
            "70...Qb2#": "Checkmate with Black against Berserk 4.5.1.",
        },
        "shamata_side": "b",
    },
    {
        "pgn_index": 11,
        "id": "r06-escape",
        "filename": "v110-berserk-r06-escape.pgn",
        "tab": "R6 · Draw Escape",
        "title": "Round 6 — Perpetual Check Rescue from −9.18",
        "blurb": (
            "Down to −9.18 on its own evaluation, Shamata refuses to fold, generates "
            "counterplay against White's king (36... g5 / 38... Qxg4+), and saves a perpetual check draw."
        ),
        "notes": {
            "36...g5": "Desperate kingside counterplay.",
            "38...Qxg4+": "Breaking through the king shelter.",
            "41...Qxf3": "Forcing perpetual check threats after 42. Bxa6 Qxe3.",
            "52...Qf4+": "Draw by threefold repetition.",
        },
        "shamata_side": "b",
    },
]

FILES = "abcdefgh"
RANKS = "12345678"


def sq_to_rc(sq: str) -> Tuple[int, int]:
    return (8 - int(sq[1]), FILES.index(sq[0]))


def rc_to_sq(r: int, c: int) -> str:
    return f"{FILES[c]}{8 - r}"


class Board:
    """Minimal, 100% standard-chess legal board for strict SAN replay verification."""

    def __init__(self, fen: str) -> None:
        parts = fen.split()
        self.grid: List[List[str]] = [["." for _ in range(8)] for _ in range(8)]
        for r, row in enumerate(parts[0].split("/")):
            c = 0
            for ch in row:
                if ch.isdigit():
                    c += int(ch)
                else:
                    self.grid[r][c] = ch
                    c += 1
            assert c == 8, f"Bad rank in FEN: {fen}"
        self.stm = parts[1]
        self.castling = set(parts[2]) if parts[2] != "-" else set()
        self.ep = sq_to_rc(parts[3]) if parts[3] != "-" else None
        self.halfmove = int(parts[4]) if len(parts) > 4 else 0
        self.fullmove = int(parts[5]) if len(parts) > 5 else 1

    def clone(self) -> "Board":
        b = Board.__new__(Board)
        b.grid = [row[:] for row in self.grid]
        b.stm = self.stm
        b.castling = set(self.castling)
        b.ep = self.ep
        b.halfmove = self.halfmove
        b.fullmove = self.fullmove
        return b

    def placement_fen(self) -> str:
        rows = []
        for r in range(8):
            empty = 0
            s = ""
            for c in range(8):
                ch = self.grid[r][c]
                if ch == ".":
                    empty += 1
                else:
                    if empty:
                        s += str(empty)
                        empty = 0
                    s += ch
            if empty:
                s += str(empty)
            rows.append(s)
        return "/".join(rows)

    def piece_color(self, ch: str) -> Optional[str]:
        if ch == ".":
            return None
        return "w" if ch.isupper() else "b"

    def find_king(self, color: str) -> Tuple[int, int]:
        target = "K" if color == "w" else "k"
        for r in range(8):
            for c in range(8):
                if self.grid[r][c] == target:
                    return (r, c)
        raise AssertionError(f"King missing for {color}")

    def is_attacked(self, tr: int, tc: int, by_color: str) -> bool:
        g = self.grid
        # Pawns
        pr = tr + 1 if by_color == "w" else tr - 1
        pawn = "P" if by_color == "w" else "p"
        if 0 <= pr < 8:
            for dc in (-1, 1):
                pc = tc + dc
                if 0 <= pc < 8 and g[pr][pc] == pawn:
                    return True
        # Knights
        knight = "N" if by_color == "w" else "n"
        for dr, dc in ((-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)):
            r, c = tr + dr, tc + dc
            if 0 <= r < 8 and 0 <= c < 8 and g[r][c] == knight:
                return True
        # King
        king = "K" if by_color == "w" else "k"
        for dr in (-1, 0, 1):
            for dc in (-1, 0, 1):
                if dr == 0 and dc == 0:
                    continue
                r, c = tr + dr, tc + dc
                if 0 <= r < 8 and 0 <= c < 8 and g[r][c] == king:
                    return True
        # Orthogonals
        ortho = ("R", "Q") if by_color == "w" else ("r", "q")
        for dr, dc in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            r, c = tr + dr, tc + dc
            while 0 <= r < 8 and 0 <= c < 8:
                ch = g[r][c]
                if ch != ".":
                    if ch in ortho:
                        return True
                    break
                r += dr
                c += dc
        # Diagonals
        diag = ("B", "Q") if by_color == "w" else ("b", "q")
        for dr, dc in ((-1, -1), (-1, 1), (1, -1), (1, 1)):
            r, c = tr + dr, tc + dc
            while 0 <= r < 8 and 0 <= c < 8:
                ch = g[r][c]
                if ch != ".":
                    if ch in diag:
                        return True
                    break
                r += dr
                c += dc
        return False

    def in_check(self, color: str) -> bool:
        kr, kc = self.find_king(color)
        opp = "b" if color == "w" else "w"
        return self.is_attacked(kr, kc, opp)

    def pseudo_moves(self) -> List[Tuple[int, int, int, int, Optional[str]]]:
        moves: List[Tuple[int, int, int, int, Optional[str]]] = []
        color = self.stm
        opp = "b" if color == "w" else "w"
        g = self.grid
        for r in range(8):
            for c in range(8):
                ch = g[r][c]
                if self.piece_color(ch) != color:
                    continue
                pt = ch.upper()
                if pt == "P":
                    step = -1 if color == "w" else 1
                    start_r = 6 if color == "w" else 1
                    promo_r = 0 if color == "w" else 7
                    nr = r + step
                    if 0 <= nr < 8 and g[nr][c] == ".":
                        if nr == promo_r:
                            for p in ("Q", "R", "B", "N"):
                                moves.append((r, c, nr, c, p))
                        else:
                            moves.append((r, c, nr, c, None))
                            if r == start_r and g[r + 2 * step][c] == ".":
                                moves.append((r, c, r + 2 * step, c, None))
                    for dc in (-1, 1):
                        nc = c + dc
                        if 0 <= nr < 8 and 0 <= nc < 8:
                            target = g[nr][nc]
                            if (target != "." and self.piece_color(target) == opp) or (
                                self.ep == (nr, nc)
                            ):
                                if nr == promo_r:
                                    for p in ("Q", "R", "B", "N"):
                                        moves.append((r, c, nr, nc, p))
                                else:
                                    moves.append((r, c, nr, nc, None))
                elif pt == "N":
                    for dr, dc in (
                        (-2, -1), (-2, 1), (-1, -2), (-1, 2),
                        (1, -2), (1, 2), (2, -1), (2, 1),
                    ):
                        nr, nc = r + dr, c + dc
                        if 0 <= nr < 8 and 0 <= nc < 8 and self.piece_color(g[nr][nc]) != color:
                            moves.append((r, c, nr, nc, None))
                elif pt in ("B", "R", "Q"):
                    dirs = []
                    if pt in ("B", "Q"):
                        dirs += [(-1, -1), (-1, 1), (1, -1), (1, 1)]
                    if pt in ("R", "Q"):
                        dirs += [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    for dr, dc in dirs:
                        nr, nc = r + dr, c + dc
                        while 0 <= nr < 8 and 0 <= nc < 8:
                            if g[nr][nc] == ".":
                                moves.append((r, c, nr, nc, None))
                            else:
                                if self.piece_color(g[nr][nc]) == opp:
                                    moves.append((r, c, nr, nc, None))
                                break
                            nr += dr
                            nc += dc
                elif pt == "K":
                    for dr in (-1, 0, 1):
                        for dc in (-1, 0, 1):
                            if dr == 0 and dc == 0:
                                continue
                            nr, nc = r + dr, c + dc
                            if 0 <= nr < 8 and 0 <= nc < 8 and self.piece_color(g[nr][nc]) != color:
                                moves.append((r, c, nr, nc, None))
                    # Castling
                    home_r = 7 if color == "w" else 0
                    if r == home_r and c == 4 and not self.in_check(color):
                        ks = "K" if color == "w" else "k"
                        qs = "Q" if color == "w" else "q"
                        if (
                            ks in self.castling
                            and g[home_r][5] == "."
                            and g[home_r][6] == "."
                            and not self.is_attacked(home_r, 5, opp)
                            and not self.is_attacked(home_r, 6, opp)
                        ):
                            moves.append((home_r, 4, home_r, 6, None))
                        if (
                            qs in self.castling
                            and g[home_r][3] == "."
                            and g[home_r][2] == "."
                            and g[home_r][1] == "."
                            and not self.is_attacked(home_r, 3, opp)
                            and not self.is_attacked(home_r, 2, opp)
                        ):
                            moves.append((home_r, 4, home_r, 2, None))
        return moves

    def apply(self, mv: Tuple[int, int, int, int, Optional[str]]) -> "Board":
        fr, fc, tr, tc, promo = mv
        nb = self.clone()
        piece = nb.grid[fr][fc]
        captured = nb.grid[tr][tc]
        pt = piece.upper()
        nb.grid[fr][fc] = "."
        # En passant capture
        if pt == "P" and self.ep == (tr, tc) and captured == ".":
            nb.grid[fr][tc] = "."
            captured = "p" if self.stm == "w" else "P"
        # Castling rook move
        if pt == "K" and abs(tc - fc) == 2:
            if tc == 6:
                nb.grid[fr][5] = nb.grid[fr][7]
                nb.grid[fr][7] = "."
            else:
                nb.grid[fr][3] = nb.grid[fr][0]
                nb.grid[fr][0] = "."
        # Place piece / promotion
        if promo:
            nb.grid[tr][tc] = promo if self.stm == "w" else promo.lower()
        else:
            nb.grid[tr][tc] = piece
        # Update castling rights
        if piece == "K":
            nb.castling.discard("K")
            nb.castling.discard("Q")
        elif piece == "k":
            nb.castling.discard("k")
            nb.castling.discard("q")
        for cr, cc, flag in ((7, 7, "K"), (7, 0, "Q"), (0, 7, "k"), (0, 0, "q")):
            if (fr, fc) == (cr, cc) or (tr, tc) == (cr, cc):
                nb.castling.discard(flag)
        # Update EP square
        if pt == "P" and abs(tr - fr) == 2:
            nb.ep = ((fr + tr) // 2, fc)
        else:
            nb.ep = None
        # Counters
        if pt == "P" or captured != ".":
            nb.halfmove = 0
        else:
            nb.halfmove += 1
        if self.stm == "b":
            nb.fullmove += 1
        nb.stm = "b" if self.stm == "w" else "w"
        return nb

    def legal_moves(self) -> List[Tuple[int, int, int, int, Optional[str]]]:
        color = self.stm
        out = []
        for mv in self.pseudo_moves():
            nb = self.apply(mv)
            if not nb.in_check(color):
                out.append(mv)
        return out

    def resolve_san(self, san: str) -> Tuple[int, int, int, int, Optional[str]]:
        s = san.rstrip("+#!?")
        legal = self.legal_moves()
        if s in ("O-O", "0-0"):
            home_r = 7 if self.stm == "w" else 0
            matches = [m for m in legal if self.grid[m[0]][m[1]].upper() == "K" and (m[0], m[1], m[2], m[3]) == (home_r, 4, home_r, 6)]
            assert len(matches) == 1, f"Castle O-O failed for {san}"
            return matches[0]
        if s in ("O-O-O", "0-0-0"):
            home_r = 7 if self.stm == "w" else 0
            matches = [m for m in legal if self.grid[m[0]][m[1]].upper() == "K" and (m[0], m[1], m[2], m[3]) == (home_r, 4, home_r, 2)]
            assert len(matches) == 1, f"Castle O-O-O failed for {san}"
            return matches[0]
        promo = None
        if "=" in s:
            s, promo = s.split("=", 1)
            promo = promo.upper()
        m = re.match(r"^([KQRBN])?([a-h])?([1-8])?(x)?([a-h][1-8])$", s)
        assert m, f"Unrecognized SAN: {san}"
        pt = m.group(1) or "P"
        dis_file, dis_rank, _is_cap, dest = m.group(2), m.group(3), m.group(4), m.group(5)
        tr, tc = sq_to_rc(dest)
        matches = []
        for mv in legal:
            fr, fc, mr, mc, mp = mv
            if mr != tr or mc != tc:
                continue
            if self.grid[fr][fc].upper() != pt:
                continue
            if mp != promo:
                continue
            if dis_file and FILES[fc] != dis_file:
                continue
            if dis_rank and str(8 - fr) != dis_rank:
                continue
            matches.append(mv)
        assert len(matches) == 1, f"SAN {san!r} matched {len(matches)} moves on {self.placement_fen()}"
        return matches[0]


def parse_eval_comment(comment: str, mover_color: str) -> Tuple[Optional[int], Optional[int], str, Optional[str]]:
    """Return (white_cp_clamped, depth, raw_label, pgn_eval_tag)."""
    m = re.search(r"([+-]?(?:\d+\.\d+|M\d+))/(\d+)(?:\s+(\d+\.\d+)s)?", comment)
    if not m:
        return (None, None, comment.strip(), None)
    score_str, depth_str, t_str = m.group(1), m.group(2), m.group(3)
    depth = int(depth_str)
    # Guard against old d=1 +M(>=2) artifacts
    if score_str.startswith("+M") and depth == 1 and int(score_str[2:]) >= 2:
        raise AssertionError(f"Unexpected d=1 +M(>=2) artifact: {comment}")
    sign = 1 if mover_color == "w" else -1
    if "M" in score_str:
        mate_sign = -1 if score_str.startswith("-") else 1
        mate_n = int(score_str.lstrip("+-M"))
        w_sign = mate_sign * sign
        cp_clamped = 1000 if w_sign > 0 else -1000
        w_label = f"{'#' if w_sign > 0 else '#-'}{mate_n}"
        pgn_tag = f"[%eval {'#' if w_sign > 0 else '#-'}{mate_n}]"
        raw = f"{w_label}/d{depth}" + (f" {t_str}s" if t_str else "")
        return (cp_clamped, depth, raw, pgn_tag)
    val_pawns = float(score_str) * sign
    cp_raw = int(round(val_pawns * 100))
    cp_clamped = max(-1000, min(1000, cp_raw))
    pgn_tag = f"[%eval {val_pawns:+.2f}]"
    raw = f"{val_pawns:+.2f}/d{depth}" + (f" {t_str}s" if t_str else "")
    return (cp_clamped, depth, raw, pgn_tag)


def build_clean_pgn(headers: Dict[str, str], moves_out: List[Tuple[int, str, str, Optional[str], Optional[str]]], result: str) -> str:
    order = [
        "Event", "Site", "Date", "Round", "White", "Black", "Result",
        "EngineWhiteName", "EngineBlackName", "SetUp", "FEN", "TimeControl",
        "PlyCount", "Termination", "GameDuration",
    ]
    lines = [f'[{k} "{headers[k]}"]' for k in order if k in headers]
    lines.append("")
    # Wrap cleanly at ~90 chars
    parts: List[str] = []
    for move_no, color, san, cmt_eval, cmt_extra in moves_out:
        prefix = f"{move_no}. " if color == "w" else (f"{move_no}... " if not parts else "")
        cmt = ""
        if cmt_eval:
            inner = cmt_eval + (f" {cmt_extra}" if cmt_extra else "")
            cmt = f" {{{inner}}}"
        parts.append(f"{prefix}{san}{cmt}")
    parts.append(result)
    line = ""
    for tok in parts:
        if not line:
            line = tok
        elif len(line) + 1 + len(tok) > 92:
            lines.append(line)
            line = tok
        else:
            line += " " + tok
    if line:
        lines.append(line)
    return "\n".join(lines) + "\n"


def main() -> None:
    if not SRC_PGN.exists():
        print(f"ERROR: Source PGN missing: {SRC_PGN}", file=sys.stderr)
        sys.exit(1)
    GAMES_DIR.mkdir(parents=True, exist_ok=True)
    raw_games = [g for g in re.split(r"(?=\[Event )", SRC_PGN.read_text(encoding="utf-8", errors="replace")) if g.strip()]
    assert len(raw_games) == 24, f"Expected 24 games in source PGN, got {len(raw_games)}"

    exported = []
    for spec in HIGHLIGHTS:
        g = raw_games[spec["pgn_index"] - 1]
        headers: Dict[str, str] = {}
        for hm in re.finditer(r'^\[(\w+)\s+"([^"]*)"\]', g, flags=re.MULTILINE):
            headers[hm.group(1)] = hm.group(2)
        fen = headers["FEN"]
        board = Board(fen)
        body = g.split("\n\n", 1)[1]
        tokens = re.findall(
            r"\{([^}]*)\}|(\d+\.+)|(?:1-0|0-1|1/2-1/2|\*)|([A-Za-z][A-Za-z0-9+#=O-]*)",
            body,
        )
        # Collect (san, comment) pairs strictly
        move_pairs: List[Tuple[str, str]] = []
        for comment, movenum, san in tokens:
            if movenum:
                continue
            if san:
                move_pairs.append((san, ""))
            elif comment and move_pairs:
                prev_san, prev_cmt = move_pairs[-1]
                move_pairs[-1] = (prev_san, (prev_cmt + " " + comment.strip()).strip())

        states = [board.placement_fen()]
        moves_js = []
        pgn_moves = []
        prev_color = board.stm
        for san, comment in move_pairs:
            mover = board.stm
            mno = board.fullmove
            mv = board.resolve_san(san)
            fr, fc, tr, tc, _promo = mv
            board = board.apply(mv)
            cp_clamped, depth, raw_label, pgn_eval = parse_eval_comment(comment, mover)
            is_shamata = mover == spec["shamata_side"]
            key_key = f"{mno}{'.' if mover == 'w' else '...'}{san.rstrip('+#!?')}"
            note = spec["notes"].get(key_key) or spec["notes"].get(f"{mno}{'.' if mover == 'w' else '...'}{san}")
            # Verify checkmate marker matches legal checkmate
            if san.endswith("#"):
                assert board.in_check(board.stm) and len(board.legal_moves()) == 0, (
                    f"False checkmate marker {san} in {spec['id']}"
                )
            states.append(board.placement_fen())
            # Compact tuple: [san, uci4, isShamata(0/1), whiteCpClamped, depth, label, note?]
            short_lbl = raw_label.split()[0] if raw_label else ""
            row = [san, rc_to_sq(fr, fc) + rc_to_sq(tr, tc), 1 if is_shamata else 0, cp_clamped, depth, short_lbl]
            if note:
                row.append(note)
            moves_js.append(row)
            # Extract depth/time tail for clean PGN comment
            tm = re.search(r"/(\d+)\s+(\d+\.\d+s)", comment)
            extra = f"d{tm.group(1)} {tm.group(2)}" if tm else None
            pgn_moves.append((mno, mover, san, pgn_eval, extra))
            prev_color = mover

        result = headers["Result"]
        if result in ("1-0", "0-1"):
            assert moves_js[-1][0].endswith("#"), f"Expected mate ending for {spec['id']}"

        # Write clean single-game PGN
        headers["Event"] = f"Shamata NNUE 1.1.0 vs Berserk 4.5.1 — {spec['title']}"
        headers["PlyCount"] = str(len(moves_js))
        pgn_text = build_clean_pgn(headers, pgn_moves, result)
        out_pgn = GAMES_DIR / spec["filename"]
        out_pgn.write_text(pgn_text, encoding="utf-8", newline="\n")

        exported.append({
            "id": spec["id"],
            "tab": spec["tab"],
            "title": spec["title"],
            "blurb": spec["blurb"],
            "file": f"./games/{spec['filename']}",
            "white": headers["White"],
            "black": headers["Black"],
            "result": result,
            "round": headers["Round"],
            "duration": headers.get("GameDuration", ""),
            "shamataSide": spec["shamata_side"],
            "startTurn": fen.split()[1],
            "startMove": int(fen.split()[5]) if len(fen.split()) > 5 else 1,
            "states": states,
            "moves": moves_js,
            "pgn": pgn_text,
        })
        print(
            f"OK {spec['filename']}: {len(moves_js)} plies, startTurn={fen.split()[1]}, "
            f"result={result}, size={len(pgn_text)} B, last={moves_js[-1][0]}"
        )

    # Also write compact JS data file check payload for viewer.js injection
    data_json = json.dumps(exported, separators=(",", ":"), ensure_ascii=False)
    print(f"Total embedded JSON bytes: {len(data_json):,} B")
    marker_start = "/*__HIGHLIGHT_GAMES_START__*/"
    marker_end = "/*__HIGHLIGHT_GAMES_END__*/"
    if VIEWER_JS.exists():
        js = VIEWER_JS.read_text(encoding="utf-8")
        assert marker_start in js and marker_end in js, "Markers missing in Docs/viewer.js"
        pre = js.split(marker_start, 1)[0]
        post = js.split(marker_end, 1)[1]
        new_js = f"{pre}{marker_start}\n  const HIGHLIGHT_GAMES = {data_json};\n  {marker_end}{post}"
        VIEWER_JS.write_text(new_js, encoding="utf-8", newline="\n")
        print(f"Injected into {VIEWER_JS} ({len(new_js.encode('utf-8')):,} B total)")


if __name__ == "__main__":
    main()
