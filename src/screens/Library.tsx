import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { listen } from "@tauri-apps/api/event";
import { Plus, Search, SlidersHorizontal } from "lucide-react";
import { api, isDemo } from "../lib/api";
import { errorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { runnerName, serviceKey, serviceLabel } from "../lib/format";
import type {
  Game,
  GenreDone,
  GenreProgress,
  LibraryIntent,
  ToastMessage,
} from "../lib/types";
import { LibraryShelf, type LibraryShelfHandle } from "../components/LibraryShelf";
import { LibraryStage } from "../components/LibraryStage";
import { EmptyState } from "../components/States";

type Filter = "all" | "installed" | "favorites";
type Sort = "az" | "recent" | "time";
type Prefs = {
  filter: Filter;
  sort: Sort;
  runner: string;
  service: string;
  genre: string;
};

const STORAGE_KEY = "lutris-deck.library.prefs";
const DEFAULT_PREFS: Prefs = {
  filter: "all",
  sort: "az",
  runner: "all",
  service: "all",
  genre: "all",
};
const SORT_LABEL: Record<Sort, "A–Z" | "Recentes" | "Mais jogados"> = {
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
    if (typeof merged.genre !== "string") merged.genre = "all";
    return merged;
  } catch {
    return DEFAULT_PREFS;
  }
}

function normalize(value: string): string {
  return value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

export function Library({
  games,
  shelfRef,
  query = "",
  onOpenSearch = () => {},
  onClearSearch = () => {},
  onOpenGame = () => {},
  onPlay = () => {},
  onSelect = () => {},
  selectedId = null,
  onFocusGame,
  onOpenLutris,
  onResultCount = () => {},
  onAddGame,
  onRefreshLibrary,
  onToast,
  intent,
  onIntentConsumed = () => {},
  loading = false,
}: {
  games: Game[];
  shelfRef: RefObject<LibraryShelfHandle | null>;
  query: string;
  onOpenSearch: () => void;
  onClearSearch: () => void;
  onOpenGame: (game: Game) => void;
  onPlay: (game: Game) => void;
  onSelect: (game: Game) => void;
  selectedId?: number | null;
  onFocusGame: (game: Game | null) => void;
  onOpenLutris: () => void;
  onResultCount: (count: number) => void;
  onAddGame: () => void;
  onRefreshLibrary: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  intent?: LibraryIntent;
  onIntentConsumed?: () => void;
  loading?: boolean;
}) {
  const [prefs, setPrefs] = useState<Prefs>(loadPrefs);
  const { sort, runner, service, genre } = prefs;
  const [filtersOpen, setFiltersOpen] = useState(false);
  const filtersButtonRef = useRef<HTMLButtonElement>(null);
  const [genreProgress, setGenreProgress] = useState<GenreProgress | null>(null);
  const [intentFilter, setIntentFilter] = useState<LibraryIntent | null>(null);
  const appliedIntent = useRef<LibraryIntent | null>(null);
  const filter = intentFilter ?? prefs.filter;

  useEffect(() => {
    if (!intent) {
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

  const runners = useMemo(
    () =>
      [...new Set(games.map((game) => game.runner).filter(Boolean))].sort() as string[],
    [games],
  );
  const services = useMemo(
    () =>
      [...new Set(games.map((game) => serviceKey(game)).filter(Boolean))].sort() as string[],
    [games],
  );
  const genreOptions = useMemo(() => {
    const counts = new Map<string, number>();
    for (const game of games) {
      for (const name of game.genres) {
        counts.set(name, (counts.get(name) ?? 0) + 1);
      }
    }
    return [...counts.entries()].sort(([a], [b]) => a.localeCompare(b, "pt-BR"));
  }, [games]);
  const genreCounts = useMemo(() => {
    let withGenres = 0;
    let notFound = 0;
    let pending = 0;
    for (const game of games) {
      if (game.genreState === "not_found") notFound += 1;
      else if (game.genreState === "missing") pending += 1;
      else if (game.genres.length > 0) withGenres += 1;
    }
    return { withGenres, notFound, pending };
  }, [games]);

  useEffect(() => {
    if (games.length === 0 || genre === "all") return;
    if (!genreOptions.some(([name]) => name === genre)) {
      setPrefs((current) => ({ ...current, genre: "all" }));
    }
  }, [genre, genreOptions, games.length]);

  useEffect(() => {
    if (isDemo) return;
    let disposed = false;
    const disposers: Array<() => void> = [];
    Promise.all([
      listen<GenreProgress>("genre-progress", (event) => {
        setGenreProgress(event.payload);
      }),
      listen<GenreDone>("genre-done", (event) => {
        setGenreProgress(null);
        if (event.payload.message) {
          onToast({
            tone: "danger",
            title: t("Atualização de gêneros falhou"),
            detail: event.payload.message,
          });
        }
        onRefreshLibrary();
      }),
    ])
      .then((fns) => {
        if (disposed) fns.forEach((fn) => fn());
        else disposers.push(...fns);
      })
      .catch(() => {
        /* sem Tauri, a lista continua funcionando */
      });
    void api
      .getGenreTask()
      .then((task) => {
        if (!disposed && task) setGenreProgress(task);
      })
      .catch(() => {});
    return () => {
      disposed = true;
      disposers.forEach((fn) => fn());
    };
  }, [onRefreshLibrary, onToast]);

  const startGenres = async (onlyInstalled: boolean) => {
    setGenreProgress({ done: 0, total: genreCounts.pending, slug: "" });
    try {
      await api.refreshGenres(onlyInstalled, true);
      if (isDemo) {
        setGenreProgress(null);
        onRefreshLibrary();
      }
    } catch (cause) {
      setGenreProgress(null);
      onToast({
        tone: "danger",
        title: t("Não foi possível atualizar os gêneros"),
        detail: errorText(cause),
      });
    }
  };

  const cancelGenres = async () => {
    try {
      await api.cancelGenreRefresh();
    } catch (cause) {
      onToast({
        tone: "danger",
        title: t("Não foi possível cancelar a atualização"),
        detail: errorText(cause),
      });
    }
  };

  const filtered = useMemo(() => {
    const needle = normalize(query.trim());
    const list = games.filter((game) => {
      if (filter === "installed" && !game.installed) return false;
      if (filter === "favorites" && !game.favorite) return false;
      if (runner !== "all" && game.runner !== runner) return false;
      if (service !== "all" && serviceKey(game) !== service) return false;
      if (genre !== "all" && !game.genres.includes(genre)) return false;
      if (needle && !normalize(game.name).includes(needle)) return false;
      return true;
    });
    return [...list].sort((a, b) => {
      if (sort === "recent") return (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0);
      if (sort === "time") return b.playtimeSeconds - a.playtimeSeconds;
      return a.name.localeCompare(b.name, "pt-BR");
    });
  }, [filter, games, genre, query, runner, service, sort]);

  useEffect(() => {
    onResultCount(filtered.length);
  }, [filtered.length, onResultCount]);

  const selected =
    filtered.find((game) => game.id === selectedId) ?? filtered[0] ?? null;

  useEffect(() => {
    if (filtered.length === 0) return;
    if (!filtered.some((game) => game.id === selectedId)) {
      onSelect(filtered[0]);
    }
  }, [filtered, onSelect, selectedId]);

  useEffect(() => {
    onFocusGame(selected);
  }, [onFocusGame, selected]);

  const hasAdvanced =
    runner !== "all" || service !== "all" || genre !== "all" || sort !== "az";

  const chooseFilter = (next: Filter) => {
    setIntentFilter(null);
    setPrefs((current) => ({ ...current, filter: next }));
  };

  const clearAll = () => {
    setIntentFilter(null);
    setPrefs(DEFAULT_PREFS);
    onClearSearch();
  };

  const closeFilters = () => {
    setFiltersOpen(false);
    window.requestAnimationFrame(() => {
      filtersButtonRef.current?.focus({ preventScroll: true });
    });
  };

  if (loading && games.length === 0) {
    return (
      <div className="library library--stage">
        <header className="library-toolbar">
          <div>
            <h1>{t("Biblioteca")}</h1>
            <p>{t("Carregando os jogos do Lutris…")}</p>
          </div>
        </header>
        <div className="library__loading" aria-busy="true">
          <div className="skeleton" />
          <div className="skeleton" />
        </div>
      </div>
    );
  }

  if (games.length === 0) {
    return (
      <div className="library library--stage">
        <EmptyState
          title={t("Sua biblioteca está vazia")}
          message={t("Adicione jogos no Lutris. O Deck lê a mesma biblioteca, sem duplicar nada.")}
          actionLabel={t("Abrir Lutris")}
          onAction={onOpenLutris}
        />
      </div>
    );
  }

  return (
    <div className="library library--stage">
      <header className="library-toolbar">
        <div className="library-toolbar__title">
          <h1>{t("Biblioteca")}</h1>
          <p>
            {t("{count} de {total} jogos", {
              count: filtered.length,
              total: games.length,
            })}
          </p>
        </div>
        <div className="library-toolbar__actions">
          <div className="chips" role="group" aria-label={t("Filtrar biblioteca")}>
            <FilterChip active={filter === "all"} onClick={() => chooseFilter("all")}>
              {t("Todos")}
            </FilterChip>
            <FilterChip
              active={filter === "installed"}
              onClick={() => chooseFilter("installed")}
            >
              {t("Instalados")}
            </FilterChip>
            <FilterChip
              active={filter === "favorites"}
              onClick={() => chooseFilter("favorites")}
            >
              {t("Favoritos")}
            </FilterChip>
          </div>
          <button
            type="button"
            className="btn btn--ghost btn--sm"
            data-focusable
            onClick={onOpenSearch}
          >
            <Search size={16} aria-hidden="true" /> {t("Buscar")}
          </button>
          <button
            type="button"
            className="btn btn--ghost btn--sm"
            data-focusable
            data-add-game
            onClick={onAddGame}
          >
            <Plus size={16} aria-hidden="true" /> {t("Adicionar")}
          </button>
          <button
            type="button"
            ref={filtersButtonRef}
            className={`btn btn--ghost btn--sm ${hasAdvanced ? "is-active" : ""}`}
            data-focusable
            onClick={() => setFiltersOpen(true)}
          >
            <SlidersHorizontal size={16} aria-hidden="true" /> {t("Filtros")}
            {hasAdvanced && <span className="library-toolbar__badge">!</span>}
          </button>
        </div>
      </header>

      {filtered.length === 0 ? (
        <div className="library__empty">
          <p>{t("Nenhum jogo neste filtro.")}</p>
          <button type="button" className="btn btn--ghost" data-focusable onClick={clearAll}>
            {t("Limpar filtros")}
          </button>
        </div>
      ) : (
        <>
          <LibraryShelf
            ref={shelfRef}
            games={filtered}
            selectedId={selected?.id ?? null}
            onSelect={(game) => {
              onSelect(game);
              onFocusGame(game);
            }}
            onPlay={onPlay}
            onDetails={onOpenGame}
          />
          {selected && (
            <LibraryStage
              key={selected.id}
              game={selected}
              onPlay={onPlay}
              onDetails={onOpenGame}
              onOpenLutris={onOpenLutris}
              onRefreshLibrary={onRefreshLibrary}
              onToast={onToast}
            />
          )}
        </>
      )}

      {filtersOpen && (
        <LibraryFilters
          prefs={prefs}
          setPrefs={setPrefs}
          runners={runners}
          services={services}
          genres={genreOptions}
          genreCounts={genreCounts}
          genreProgress={genreProgress}
          onStartGenres={startGenres}
          onCancelGenres={cancelGenres}
          onClear={() => {
            clearAll();
            closeFilters();
          }}
          onClose={closeFilters}
        />
      )}
    </div>
  );
}

function LibraryFilters({
  prefs,
  setPrefs,
  runners,
  services,
  genres,
  genreCounts,
  genreProgress,
  onStartGenres,
  onCancelGenres,
  onClear,
  onClose,
}: {
  prefs: Prefs;
  setPrefs: (update: (current: Prefs) => Prefs) => void;
  runners: string[];
  services: string[];
  genres: Array<[string, number]>;
  genreCounts: { withGenres: number; notFound: number; pending: number };
  genreProgress: GenreProgress | null;
  onStartGenres: (onlyInstalled: boolean) => void;
  onCancelGenres: () => void;
  onClear: () => void;
  onClose: () => void;
}) {
  const panelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    panelRef.current
      ?.querySelector<HTMLElement>("[data-focusable]")
      ?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [onClose]);

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={t("Filtros")}
    >
      <div className="modal-overlay__scrim" onClick={onClose} aria-hidden="true" />
      <div className="modal-panel library-filters" ref={panelRef}>
        <header className="modal-head">
          <h2 className="modal-title">{t("Filtros")}</h2>
          <p className="modal-message">
            {t("Instalados, favoritos, runner, serviço, gênero e ordem.")}
          </p>
        </header>

        <FilterGroup label={t("Mostrar")}>
          <FilterChip
            active={prefs.filter === "all"}
            onClick={() => setPrefs((current) => ({ ...current, filter: "all" }))}
          >
            {t("Todos")}
          </FilterChip>
          <FilterChip
            active={prefs.filter === "installed"}
            onClick={() => setPrefs((current) => ({ ...current, filter: "installed" }))}
          >
            {t("Instalados")}
          </FilterChip>
          <FilterChip
            active={prefs.filter === "favorites"}
            onClick={() => setPrefs((current) => ({ ...current, filter: "favorites" }))}
          >
            {t("Favoritos")}
          </FilterChip>
        </FilterGroup>

        <FilterGroup label={t("Runner")}>
          <FilterChip
            active={prefs.runner === "all"}
            onClick={() => setPrefs((current) => ({ ...current, runner: "all" }))}
          >
            {t("Todos")}
          </FilterChip>
          {runners.map((value) => (
            <FilterChip
              key={value}
              active={prefs.runner === value}
              onClick={() => setPrefs((current) => ({ ...current, runner: value }))}
            >
              {runnerName(value) ?? value}
            </FilterChip>
          ))}
        </FilterGroup>

        <FilterGroup label={t("Serviço")}>
          <FilterChip
            active={prefs.service === "all"}
            onClick={() => setPrefs((current) => ({ ...current, service: "all" }))}
          >
            {t("Todos")}
          </FilterChip>
          {services.map((value) => (
            <FilterChip
              key={value}
              active={prefs.service === value}
              onClick={() => setPrefs((current) => ({ ...current, service: value }))}
            >
              {serviceLabel(value) ?? value}
            </FilterChip>
          ))}
        </FilterGroup>

        <FilterGroup label={t("Gênero")}>
          <FilterChip
            active={prefs.genre === "all"}
            onClick={() => setPrefs((current) => ({ ...current, genre: "all" }))}
          >
            {t("Todos")}
          </FilterChip>
          {genres.map(([name, count]) => (
            <FilterChip
              key={name}
              active={prefs.genre === name}
              onClick={() => setPrefs((current) => ({ ...current, genre: name }))}
            >
              {name} · {count}
            </FilterChip>
          ))}
        </FilterGroup>

        <FilterGroup label={t("Ordem")}>
          {(["az", "recent", "time"] as Sort[]).map((value) => (
            <FilterChip
              key={value}
              active={prefs.sort === value}
              onClick={() => setPrefs((current) => ({ ...current, sort: value }))}
            >
              {t(SORT_LABEL[value])}
            </FilterChip>
          ))}
        </FilterGroup>

        <div className="library-filters__genres">
          <p>
            {t("{withGenres} com gênero · {notFound} sem fonte · {pending} pendentes", {
              withGenres: genreCounts.withGenres,
              notFound: genreCounts.notFound,
              pending: genreCounts.pending,
            })}
          </p>
          {genreProgress ? (
            <div className="library-filters__genre-actions">
              <span>
                {genreProgress.done}/{genreProgress.total}
              </span>
              <button type="button" className="btn btn--ghost btn--sm" data-focusable onClick={onCancelGenres}>
                {t("Cancelar")}
              </button>
            </div>
          ) : (
            genreCounts.pending > 0 && (
              <div className="library-filters__genre-actions">
                <button
                  type="button"
                  className="btn btn--ghost btn--sm"
                  data-focusable
                  onClick={() => onStartGenres(false)}
                >
                  {t("Atualizar")}
                </button>
                <button
                  type="button"
                  className="btn btn--ghost btn--sm"
                  data-focusable
                  onClick={() => onStartGenres(true)}
                >
                  {t("Só instalados")}
                </button>
              </div>
            )
          )}
        </div>

        <div className="modal-actions">
          <button type="button" className="btn" data-focusable onClick={onClear}>
            {t("Limpar filtros")}
          </button>
          <button type="button" className="btn btn--primary" data-focusable data-modal-close onClick={onClose}>
            {t("Fechar")}
          </button>
        </div>
      </div>
    </div>
  );
}

function FilterGroup({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="library-filters__group">
      <p className="library-filters__label">{label}</p>
      <div className="chips">{children}</div>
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
