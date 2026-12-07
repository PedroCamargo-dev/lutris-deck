import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
} from "react";
import type { Dir, Game } from "../lib/types";
import { play } from "../lib/sounds";
import { GameCard } from "./GameCard";

export interface GridHandle {
  move: (direction: Dir) => boolean;
  page: (direction: "up" | "down") => boolean;
  confirm: () => boolean;
  context: () => boolean;
  focusFirst: () => void;
  focusCurrent: () => void;
  blur: () => void;
  focusedGame: () => Game | null;
}

const GAP = 20;
const MIN_CARD = 190;
const CARD_BODY = 92;

export const CoverGrid = forwardRef<
  GridHandle,
  {
    games: Game[];
    resetKey: string;
    paused?: boolean;
    onActivate: (game: Game) => void;
    onContext: (game: Game) => void;
    onFocusGame: (game: Game | null) => void;
    onExitUp: () => void;
  }
>(function CoverGrid(
  { games, resetKey, paused = false, onActivate, onContext, onFocusGame, onExitUp },
  ref,
) {
  const containerRef = useRef<HTMLDivElement>(null);
  const scrollFrame = useRef(0);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [scrollTop, setScrollTop] = useState(0);
  const [focusedIndex, setFocusedIndex] = useState(0);

  const columns = Math.max(2, Math.floor((size.width + GAP) / (MIN_CARD + GAP)));
  const cardWidth = Math.max(
    140,
    Math.floor((size.width - GAP * (columns - 1)) / columns),
  );
  const cardHeight = Math.round((cardWidth * 4) / 3) + CARD_BODY;
  const rowHeight = cardHeight + GAP;
  const rowCount = Math.ceil(games.length / columns);
  const visibleRows = Math.max(1, Math.ceil(size.height / rowHeight));
  const startRow = Math.max(0, Math.floor(scrollTop / rowHeight) - 1);
  const endRow = Math.min(rowCount, startRow + visibleRows + 2);

  useEffect(() => {
    const element = containerRef.current;
    if (!element) return;
    const observer = new ResizeObserver((entries) => {
      const box = entries[0]?.contentRect;
      if (!box) return;
      setSize({ width: box.width, height: box.height });
    });
    observer.observe(element);
    setSize({ width: element.clientWidth, height: element.clientHeight });
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    setFocusedIndex(0);
    setScrollTop(0);
    if (containerRef.current) containerRef.current.scrollTop = 0;
  }, [resetKey]);

  useEffect(() => {
    if (focusedIndex > games.length - 1) {
      setFocusedIndex(Math.max(0, games.length - 1));
    }
  }, [games.length, focusedIndex]);

  const scrollToIndex = useCallback(
    (index: number) => {
      const container = containerRef.current;
      if (!container) return;
      const row = Math.floor(index / columns);
      const top = row * rowHeight;
      const viewTop = container.scrollTop;
      const viewBottom = viewTop + container.clientHeight;
      if (top < viewTop) container.scrollTop = top;
      else if (top + rowHeight > viewBottom) {
        container.scrollTop = top + rowHeight - container.clientHeight;
      }
    },
    [columns, rowHeight],
  );

  // Mantém o card focado renderizado e com foco de teclado/controle.
  useEffect(() => {
    if (paused) return;
    if (games.length === 0) {
      onFocusGame(null);
      return;
    }
    const game = games[Math.min(focusedIndex, games.length - 1)];
    onFocusGame(game);
    const card = containerRef.current?.querySelector<HTMLElement>(
      `[data-game-id="${game.id}"]`,
    );
    if (card) {
      card.focus({ preventScroll: true });
    } else {
      scrollToIndex(focusedIndex);
    }
  }, [paused, focusedIndex, games, scrollTop, scrollToIndex, onFocusGame]);

  const handleScroll = () => {
    cancelAnimationFrame(scrollFrame.current);
    scrollFrame.current = requestAnimationFrame(() => {
      setScrollTop(containerRef.current?.scrollTop ?? 0);
    });
  };

  useImperativeHandle(
    ref,
    () => ({
      move(direction) {
        if (games.length === 0) return false;
        let next = focusedIndex;
        if (direction === "left") next = Math.max(0, focusedIndex - 1);
        if (direction === "right") next = Math.min(games.length - 1, focusedIndex + 1);
        if (direction === "up") {
          if (focusedIndex < columns) {
            onExitUp();
            play("focus");
            return true;
          }
          next = focusedIndex - columns;
        }
        if (direction === "down") next = Math.min(games.length - 1, focusedIndex + columns);
        if (next === focusedIndex) return false;
        setFocusedIndex(next);
        scrollToIndex(next);
        play("focus");
        return true;
      },
      page(direction) {
        if (games.length === 0) return false;
        const step = columns * Math.max(1, visibleRows - 1);
        const next =
          direction === "down"
            ? Math.min(games.length - 1, focusedIndex + step)
            : Math.max(0, focusedIndex - step);
        if (next === focusedIndex) return false;
        setFocusedIndex(next);
        scrollToIndex(next);
        play("focus");
        return true;
      },
      confirm() {
        const game = games[focusedIndex];
        if (!game) return false;
        onActivate(game);
        play("confirm");
        return true;
      },
      context() {
        const game = games[focusedIndex];
        if (!game) return false;
        onContext(game);
        play("focus");
        return true;
      },
      focusFirst() {
        if (games.length === 0) return;
        setFocusedIndex(0);
        if (containerRef.current) containerRef.current.scrollTop = 0;
        window.requestAnimationFrame(() => {
          containerRef.current
            ?.querySelector<HTMLElement>(`[data-game-id="${games[0].id}"]`)
            ?.focus({ preventScroll: true });
        });
      },
      focusCurrent() {
        const game = games[focusedIndex];
        if (!game) return;
        containerRef.current
          ?.querySelector<HTMLElement>(`[data-game-id="${game.id}"]`)
          ?.focus({ preventScroll: true });
      },
      blur() {
        (document.activeElement as HTMLElement | null)?.blur();
      },
      focusedGame() {
        return games[focusedIndex] ?? null;
      },
    }),
    [
      columns,
      focusedIndex,
      games,
      onActivate,
      onContext,
      onExitUp,
      scrollToIndex,
      visibleRows,
    ],
  );

  return (
    <div className="cover-grid" ref={containerRef} onScroll={handleScroll} data-scroll-root>
      <div className="cover-grid__canvas" style={{ height: rowCount * rowHeight }}>
        {Array.from({ length: Math.max(0, endRow - startRow) }, (_, offset) => {
          const row = startRow + offset;
          const rowGames = games.slice(row * columns, row * columns + columns);
          return (
            <div
              key={row}
              className="cover-grid__row"
              style={{
                top: row * rowHeight,
                gridTemplateColumns: `repeat(${columns}, ${cardWidth}px)`,
                gap: GAP,
              }}
            >
              {rowGames.map((game) => (
                <GameCard
                  key={game.id}
                  game={game}
                  style={{ width: cardWidth, height: cardHeight }}
                  onFocus={(focused) => {
                    const index = games.findIndex((item) => item.id === focused.id);
                    if (index >= 0 && index !== focusedIndex) setFocusedIndex(index);
                    onFocusGame(focused);
                  }}
                  onActivate={onActivate}
                  onContext={onContext}
                />
              ))}
            </div>
          );
        })}
      </div>
    </div>
  );
});
