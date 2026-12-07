import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
} from "react";
import type { CSSProperties } from "react";
import { t } from "../lib/i18n";
import { runnerLabel } from "../lib/format";
import { gradientFor, initials } from "../lib/visual";
import { prefersReducedMotion } from "../lib/focus";
import type { Dir, Game } from "../lib/types";
import { Cover } from "./Cover";

const ITEM_WIDTH = 112;
const GAP = 12;
const WINDOW = 16;
const STEP = ITEM_WIDTH + GAP;

export interface LibraryShelfHandle {
  move: (direction: Dir) => boolean;
  page: (direction: "up" | "down") => boolean;
  confirm: () => boolean;
  context: () => boolean;
  focusFirst: () => void;
  focusCurrent: () => void;
  blur: () => void;
  focusedGame: () => Game | null;
}

export const LibraryShelf = forwardRef<
  LibraryShelfHandle,
  {
    games: Game[];
    selectedId: number | null;
    onSelect: (game: Game) => void;
    onPlay: (game: Game) => void;
    onDetails: (game: Game) => void;
  }
>(function LibraryShelf(
  { games, selectedId, onSelect, onPlay, onDetails },
  ref,
) {
  const containerRef = useRef<HTMLDivElement>(null);
  const buttons = useRef(new Map<number, HTMLButtonElement>());
  const found = selectedId
    ? games.findIndex((game) => game.id === selectedId)
    : -1;
  const selectedIndex = found >= 0 ? found : 0;

  const scrollTo = useCallback((next: number) => {
    const container = containerRef.current;
    if (!container) return;
    const target = next * STEP + ITEM_WIDTH / 2 - container.clientWidth / 2;
    container.scrollTo({
      left: Math.max(0, target),
      behavior: prefersReducedMotion() ? "auto" : "smooth",
    });
  }, []);

  useEffect(() => {
    if (games.length === 0) return;
    const game = games[selectedIndex];
    if (!game) return;
    scrollTo(selectedIndex);
    // O foco acompanha a seleção sem roubar o foco da toolbar quando o modal fecha.
    const button = buttons.current.get(game.id);
    if (button && document.activeElement?.closest(".library-shelf")) {
      button.focus({ preventScroll: true });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedIndex, games, scrollTo]);

  useImperativeHandle(
    ref,
    () => ({
      move(direction) {
        if (games.length === 0) return false;
        if (direction === "left") {
          if (selectedIndex === 0) return false;
          onSelect(games[selectedIndex - 1]);
          return true;
        }
        if (direction === "right") {
          if (selectedIndex >= games.length - 1) return false;
          onSelect(games[selectedIndex + 1]);
          return true;
        }
        return false;
      },
      page(direction) {
        if (games.length === 0) return false;
        const step = 8;
        const next =
          direction === "down"
            ? Math.min(games.length - 1, selectedIndex + step)
            : Math.max(0, selectedIndex - step);
        if (next === selectedIndex) return false;
        onSelect(games[next]);
        return true;
      },
      confirm() {
        const game = games[selectedIndex];
        if (!game) return false;
        if (game.installed) onPlay(game);
        else onDetails(game);
        return true;
      },
      context() {
        const game = games[selectedIndex];
        if (!game) return false;
        onDetails(game);
        return true;
      },
      focusFirst() {
        if (games.length === 0) return;
        const game = games[selectedIndex];
        window.requestAnimationFrame(() => {
          if (game) buttons.current.get(game.id)?.focus({ preventScroll: true });
        });
      },
      focusCurrent() {
        const game = games[selectedIndex];
        if (game) buttons.current.get(game.id)?.focus({ preventScroll: true });
      },
      blur() {
        (document.activeElement as HTMLElement | null)?.blur();
      },
      focusedGame() {
        return games[selectedIndex] ?? null;
      },
    }),
    [games, onDetails, onPlay, onSelect, selectedIndex],
  );

  if (games.length === 0) {
    return <div className="library-shelf library-shelf--empty" aria-hidden="true" />;
  }

  const start = Math.max(0, selectedIndex - WINDOW);
  const end = Math.min(games.length, selectedIndex + WINDOW + 1);
  const cardHeight = Math.round((ITEM_WIDTH * 4) / 3);

  return (
    <div
      className="library-shelf"
      ref={containerRef}
      role="listbox"
      aria-label={t("Prateleira de jogos")}
    >
      <div
        className="library-shelf__canvas"
        style={{ width: games.length * STEP }}
      >
        {games.slice(start, end).map((game, offset) => {
          const itemIndex = start + offset;
          const selected = itemIndex === selectedIndex;
          const style: CSSProperties = {
            left: itemIndex * STEP,
            width: ITEM_WIDTH,
            height: cardHeight,
          };
          return (
            <button
              key={game.id}
              type="button"
              ref={(element) => {
                if (element) buttons.current.set(game.id, element);
                else buttons.current.delete(game.id);
              }}
              role="option"
              aria-selected={selected}
              aria-label={`${game.name}. ${runnerLabel(game)}${game.installed ? "" : `. ${t("Não instalado")}`}`}
              className={`library-shelf__card ${selected ? "is-selected" : ""}`}
              style={{ ...style, background: gradientFor(game.name) }}
              data-focusable
              data-shelf-game={game.id}
              onFocus={() => {
                if (itemIndex !== selectedIndex) onSelect(game);
              }}
              onClick={() => {
                if (itemIndex !== selectedIndex) onSelect(game);
              }}
              onDoubleClick={() =>
                game.installed ? onPlay(game) : onDetails(game)
              }
              onContextMenu={(event) => {
                event.preventDefault();
                onDetails(game);
              }}
            >
              <span className="library-shelf__fallback">
                {initials(game.name)}
              </span>
              <Cover
                path={game.coverPath ?? game.bannerPath}
                version={game.coverVersion || game.bannerVersion}
              />
              <span className="library-shelf__title">{game.name}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
});
