import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { listen } from "@tauri-apps/api/event";
import { Search, Plus } from "lucide-react";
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
import { CoverGrid, type GridHandle } from "../components/CoverGrid";
import { ChoiceModal } from "../components/settings/ChoiceModal";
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
  onRefreshLibrary,
  onToast,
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
  onRefreshLibrary: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  searchActive?: boolean;
  /** Filtro one-shot pedido pela Home (“Ver todos”). */
  intent?: LibraryIntent;
  onIntentConsumed?: () => void;
  /** A lista completa ainda está carregando em segundo plano. */
  loading?: boolean;
}) {
  const [prefs, setPrefs] = useState<Prefs>(loadPrefs);
  const { sort, runner, service, genre } = prefs;
  const [genrePicker, setGenrePicker] = useState(false);
  const [genreProgress, setGenreProgress] = useState<GenreProgress | null>(null);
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
    setGenrePicker(false);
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

  const hasFilters =
    filter !== "all" ||
    runner !== "all" ||
    service !== "all" ||
    genre !== "all" ||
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
            <h1>{t("Biblioteca")}</h1>
            <p>{t("Carregando os jogos do Lutris…")}</p>
          </div>
        </div>
      </div>
    );
  }

  if (games.length === 0) {
    return (
      <div className="library">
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
    <div className="library">
      <div className="library__head">
        <div className="library__title">
          <h1>{t("Biblioteca")}</h1>
          <p>
            {t("{count} de {total} jogos", { count: filtered.length, total: games.length })}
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
            <Plus size={16} aria-hidden="true" /> {t("Adicionar")}
          </button>

          <button
            type="button"
            className="btn btn--ghost btn--sm library__search"
            data-focusable
            onClick={onOpenSearch}
          >
            <Search size={16} aria-hidden="true" /> {t("Buscar")}
          </button>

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

          <div className="chips" role="group" aria-label={t("Filtros avançados")}>
            <CycleChip
              label={t("Gênero")}
              value={genre === "all" ? t("Todos") : genre}
              active={genre !== "all"}
              onClick={() => setGenrePicker(true)}
            />
            <CycleChip
              label={t("Runner")}
              value={runner === "all" ? t("Todos") : runnerName(runner) ?? runner}
              active={runner !== "all"}
              onClick={() => setPrefs((c) => ({ ...c, runner: nextValue(runners, c.runner) }))}
            />
            <CycleChip
              label={t("Serviço")}
              value={service === "all" ? t("Todos") : serviceLabel(service) ?? service}
              active={service !== "all"}
              onClick={() => setPrefs((c) => ({ ...c, service: nextValue(services, c.service) }))}
            />
            <CycleChip
              label={t("Ordem")}
              value={t(SORT_LABEL[sort])}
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
                {t("Limpar")}
              </button>
            )}
          </div>
        </div>
      </div>

      {genreCounts.pending > 0 && (
        <div className="genre-banner" role="status">
          <p className="genre-banner__text">
            {t("{withGenres} com gênero · {notFound} sem fonte · {pending} pendentes", {
              withGenres: genreCounts.withGenres,
              notFound: genreCounts.notFound,
              pending: genreCounts.pending,
            })}
          </p>
          {genreProgress ? (
            <div className="genre-banner__actions">
              <span className="genre-banner__progress">
                {genreProgress.done}/{genreProgress.total}
              </span>
              <button
                type="button"
                className="btn btn--ghost btn--sm"
                data-focusable
                onClick={cancelGenres}
              >
                {t("Cancelar")}
              </button>
            </div>
          ) : (
            <div className="genre-banner__actions">
              <button
                type="button"
                className="btn btn--ghost btn--sm"
                data-focusable
                onClick={() => startGenres(false)}
              >
                {t("Atualizar")}
              </button>
              <button
                type="button"
                className="btn btn--ghost btn--sm"
                data-focusable
                onClick={() => startGenres(true)}
              >
                {t("Só instalados")}
              </button>
            </div>
          )}
        </div>
      )}

      {filtered.length === 0 ? (
        <div className="library__empty">
          <p>{t("Nenhum jogo neste filtro.")}</p>
          <button type="button" className="btn btn--ghost" data-focusable onClick={clearAll}>
            {t("Limpar filtros")}
          </button>
        </div>
      ) : (
        <CoverGrid
          ref={gridRef}
          games={filtered}
          resetKey={`${filter}:${sort}:${runner}:${service}:${genre}:${query}`}
          paused={searchActive}
          onActivate={onOpenGame}
          onContext={onDetails}
          onFocusGame={onFocusGame}
          onExitUp={focusHeader}
        />
      )}

      {genrePicker && (
        <ChoiceModal
          title={t("Filtro por gênero")}
          current={genre}
          choices={[
            { label: t("Todos"), value: "all" },
            ...genreOptions.map(([name, count]) => ({
              label: count === 1
                ? t("{name} · {count} jogo", { name, count })
                : t("{name} · {count} jogos", { name, count }),
              value: name,
            })),
          ]}
          onPick={(value) => {
            setPrefs((current) => ({ ...current, genre: String(value) }));
            setGenrePicker(false);
          }}
          onClose={() => setGenrePicker(false)}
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
      aria-label={t("{label}: {value}. Clique para alternar.", { label, value })}
      onClick={onClick}
    >
      {label}: {value}
    </button>
  );
}
