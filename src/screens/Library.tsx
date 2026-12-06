import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { Search, Plus } from "lucide-react";
import { runnerName, serviceKey, serviceLabel } from "../lib/format";
import type { Game, LibraryIntent } from "../lib/types";
import { CoverGrid, type GridHandle } from "../components/CoverGrid";
import { EmptyState } from "../components/States";

type Filter = "all" | "installed" | "favorites";
type Sort = "az" | "recent" | "time";
type Prefs = { filter: Filter; sort: Sort; runner: string; service: string };

const STORAGE_KEY = "lutris-deck.library.prefs";
const DEFAULT_PREFS: Prefs = {
  filter: "all",
  sort: "az",
  runner: "all",
  service: "all",
};
const SORT_LABEL: Record<Sort, string> = {
  az: "A–Z",
  recent: "Recentes",
  time: "Mais jogados",
};

function loadPrefs(): Prefs {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_PREFS;
    const merged = { ...DEFAULT_PREFS, ...JSON.parse(raw) } as Prefs;
    if (!["all", "installed", "favorites"].includes(merged.filter)) merged.filter = "all";
    if (!["az", "recent", "time"].includes(merged.sort)) merged.sort = "az";
    return merged;
  } catch {
    return DEFAULT_PREFS;
  }
}

function normalize(value: string): string {
  return value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

function nextValue(values: string[], current: string): string {
  const index = values.indexOf(current);
  return values[(index + 1) % values.length] ?? values[0];
}

export function Library({
  games,
  gridRef,
  query = "",
  onOpenSearch = () => {},
  onClearSearch = () => {},
  onOpenGame = () => {},
  onDetails,
  onFocusGame,
  onOpenLutris,
  onResultCount = () => {},
  onAddGame,
  searchActive = false,
  intent,
  onIntentConsumed = () => {},
  loading = false,
}: {
  games: Game[];
  gridRef: RefObject<GridHandle | null>;
  query: string;
  onOpenSearch: () => void;
  onClearSearch: () => void;
  onOpenGame: (game: Game) => void;
  onDetails: (game: Game) => void;
  onFocusGame: (game: Game | null) => void;
  onOpenLutris: () => void;
  onResultCount: (count: number) => void;
  onAddGame: () => void;
  searchActive?: boolean;
  /** Filtro one-shot pedido pela Home (“Ver todos”). */
  intent?: LibraryIntent;
  onIntentConsumed?: () => void;
  /** A lista completa ainda está carregando em segundo plano. */
  loading?: boolean;
}) {
  const [prefs, setPrefs] = useState<Prefs>(loadPrefs);
  const { sort, runner, service } = prefs;
  // O intent vale só para esta visita: fica separado das prefs para nunca
  // entrar no localStorage (a Biblioteca volta ao filtro salvo ao reabrir).
  const [intentFilter, setIntentFilter] = useState<LibraryIntent | null>(null);
  const appliedIntent = useRef<LibraryIntent | null>(null);
  const filter = intentFilter ?? prefs.filter;

  useEffect(() => {
    if (!intent) {
      // Consumido (o pai limpa o intent): permite o mesmo filtro de novo.
      appliedIntent.current = null;
      return;
    }
    if (appliedIntent.current === intent) return;
    appliedIntent.current = intent;
    setIntentFilter(intent);
    onIntentConsumed();
  }, [intent, onIntentConsumed]);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
    } catch {
      /* armazenamento indisponível; segue sem persistir */
    }
  }, [prefs]);

  const chooseFilter = (next: Filter) => {
    setIntentFilter(null);
    setPrefs((current) => ({ ...current, filter: next }));
  };

  const runners = useMemo(
    () => [
      "all",
      ...(Array.from(
        new Set(games.map((game) => game.runner).filter(Boolean)),
      ) as string[]),
    ],
    [games],
  );

  const services = useMemo(
    () => [
      "all",
      ...(Array.from(
        new Set(games.map((game) => serviceKey(game)).filter(Boolean)),
      ) as string[]),
    ],
    [games],
  );

  useEffect(() => {
    if (!runners.includes(runner)) {
      setPrefs((current) => ({ ...current, runner: "all" }));
    }
  }, [runner, runners]);

  useEffect(() => {
    if (!services.includes(service)) {
      setPrefs((current) => ({ ...current, service: "all" }));
    }
  }, [service, services]);

  const filtered = useMemo(() => {
    const needle = normalize(query.trim());
    const list = games.filter((game) => {
      if (filter === "installed" && !game.installed) return false;
      if (filter === "favorites" && !game.favorite) return false;
      if (runner !== "all" && game.runner !== runner) return false;
      if (service !== "all" && serviceKey(game) !== service) return false;
      if (needle && !normalize(game.name).includes(needle)) return false;
      return true;
    });

    return [...list].sort((a, b) => {
      if (sort === "recent") return (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0);
      if (sort === "time") return b.playtimeSeconds - a.playtimeSeconds;
      return a.name.localeCompare(b.name, "pt-BR");
    });
  }, [filter, games, query, runner, service, sort]);

  useEffect(() => {
    onResultCount(filtered.length);
  }, [filtered.length, onResultCount]);

  const hasFilters =
    filter !== "all" ||
    runner !== "all" ||
    service !== "all" ||
    sort !== "az" ||
    query.trim().length > 0;

  const clearAll = () => {
    setIntentFilter(null);
    setPrefs(DEFAULT_PREFS);
    onClearSearch();
  };

  const focusHeader = () => {
    const controls = document.querySelectorAll<HTMLElement>(
      ".library__controls [data-focusable]",
    );
    const target =
      controls[0] ??
      document.querySelector<HTMLElement>(".library__search");
    if (target) {
      target.focus();
      target.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
    }
  };

  if (loading && games.length === 0) {
    return (
      <div className="library">
        <div className="library__head">
          <div className="library__title">
            <h1>Biblioteca</h1>
            <p>Carregando os jogos do Lutris…</p>
          </div>
        </div>
      </div>
    );
  }

  if (games.length === 0) {
    return (
      <div className="library">
        <EmptyState
          title="Sua biblioteca está vazia"
          message="Adicione jogos no Lutris. O Deck lê a mesma biblioteca, sem duplicar nada."
          actionLabel="Abrir Lutris"
          onAction={onOpenLutris}
        />
      </div>
    );
  }

  return (
    <div className="library">
      <div className="library__head">
        <div className="library__title">
          <h1>Biblioteca</h1>
          <p>
            {filtered.length} de {games.length} jogos
          </p>
        </div>

        <div className="library__controls">
          <button
            type="button"
            className="btn btn--ghost btn--sm"
            data-focusable
            data-add-game
            onClick={onAddGame}
          >
            <Plus size={16} aria-hidden="true" /> Adicionar
          </button>

          <button
            type="button"
            className="btn btn--ghost btn--sm library__search"
            data-focusable
            onClick={onOpenSearch}
          >
            <Search size={16} aria-hidden="true" /> Buscar
          </button>

          <div className="chips" role="group" aria-label="Filtrar biblioteca">
            <FilterChip active={filter === "all"} onClick={() => chooseFilter("all")}>
              Todos
            </FilterChip>
            <FilterChip
              active={filter === "installed"}
              onClick={() => chooseFilter("installed")}
            >
              Instalados
            </FilterChip>
            <FilterChip
              active={filter === "favorites"}
              onClick={() => chooseFilter("favorites")}
            >
              Favoritos
            </FilterChip>
          </div>

          <div className="chips" role="group" aria-label="Filtros avançados">
            <CycleChip
              label="Runner"
              value={runner === "all" ? "Todos" : runnerName(runner) ?? runner}
              active={runner !== "all"}
              onClick={() => setPrefs((c) => ({ ...c, runner: nextValue(runners, c.runner) }))}
            />
            <CycleChip
              label="Serviço"
              value={service === "all" ? "Todos" : serviceLabel(service) ?? service}
              active={service !== "all"}
              onClick={() => setPrefs((c) => ({ ...c, service: nextValue(services, c.service) }))}
            />
            <CycleChip
              label="Ordem"
              value={SORT_LABEL[sort]}
              active={sort !== "az"}
              onClick={() =>
                setPrefs((c) => ({
                  ...c,
                  sort: nextValue(["az", "recent", "time"], c.sort) as Sort,
                }))
              }
            />
            {hasFilters && (
              <button
                type="button"
                className="chip chip--button"
                data-focusable
                onClick={clearAll}
              >
                Limpar
              </button>
            )}
          </div>
        </div>
      </div>

      {filtered.length === 0 ? (
        <div className="library__empty">
          <p>Nenhum jogo neste filtro.</p>
          <button type="button" className="btn btn--ghost" data-focusable onClick={clearAll}>
            Limpar filtros
          </button>
        </div>
      ) : (
        <CoverGrid
          ref={gridRef}
          games={filtered}
          resetKey={`${filter}:${sort}:${runner}:${service}:${query}`}
          paused={searchActive}
          onActivate={onOpenGame}
          onContext={onDetails}
          onFocusGame={onFocusGame}
          onExitUp={focusHeader}
        />
      )}
    </div>
  );
}

function FilterChip({
  active,
  onClick,
  children,
}: {
  active: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className={`chip chip--button ${active ? "chip--active" : ""}`}
      data-focusable
      aria-pressed={active}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

function CycleChip({
  label,
  value,
  active,
  onClick,
}: {
  label: string;
  value: string;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className={`chip chip--button ${active ? "chip--active" : ""}`}
      data-focusable
      aria-label={`${label}: ${value}. Clique para alternar.`}
      onClick={onClick}
    >
      {label}: {value}
    </button>
  );
}
