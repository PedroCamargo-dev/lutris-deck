import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import {
  ArrowLeft,
  ChevronRight,
  Download,
  FileCode2,
  FolderSearch,
  Gamepad2,
  Import,
  ListPlus,
  Loader2,
  Search,
} from "lucide-react";
import { api } from "../lib/api";
import { errorText } from "../lib/errors";
import { getLanguage, t } from "../lib/i18n";
import type {
  Game,
  LutrisSearchResult,
  RomImportResult,
  RomPlatform,
  ToastMessage,
} from "../lib/types";
import { TextPrompt } from "../components/settings/TextPrompt";
import { RomManualForm } from "../components/addgames/RomManualForm";

type View = "hub" | "site" | "windows" | "script" | "roms" | "local";

type ActivityTone = "info" | "success" | "danger";

type ActivityEntry = {
  id: number;
  at: number;
  tone: ActivityTone;
  title: string;
  detail?: string;
};

type Log = (tone: ActivityTone, title: string, detail?: string) => void;

const ACTIVITY_KEY = "lutris-deck.addgames.activity";

function loadActivity(): ActivityEntry[] {
  try {
    const raw = localStorage.getItem(ACTIVITY_KEY);
    if (!raw) return [];
    return (JSON.parse(raw) as ActivityEntry[]).slice(-50);
  } catch {
    return [];
  }
}

type Prompt = {
  title: string;
  value: string;
  mode?: "text" | "number" | "path";
  allowEmpty?: boolean;
  onApply: (value: string) => void;
};

function slugify(value: string): string {
  return value
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/(^-|-$)/g, "");
}

function fileStem(path: string): string {
  const file = path.split("/").pop() ?? path;
  return file
    .replace(/\.[^.]+$/, "")
    .replace(/[_.]+/g, " ")
    .replace(/\s*\([^)]*\)\s*$/, "")
    .replace(/\s*\[[^\]]*\]\s*$/, "")
    .replace(/\s+/g, " ")
    .trim();
}

export function AddGamesScreen({
  onBack,
  onToast,
  onLibraryChanged,
}: {
  onBack: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onLibraryChanged: () => void;
}) {
  const [view, setView] = useState<View>("hub");
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const [activity, setActivity] = useState<ActivityEntry[]>(loadActivity);

  useEffect(() => {
    try {
      localStorage.setItem(ACTIVITY_KEY, JSON.stringify(activity.slice(-50)));
    } catch {
      /* sem armazenamento persistente; a sessão atual continua funcionando */
    }
  }, [activity]);

  const log = useCallback<Log>((tone, title, detail) => {
    setActivity((current) => [
      ...current.slice(-49),
      { id: Date.now() + Math.random(), at: Date.now(), tone, title, detail },
    ]);
  }, []);

  const openPrompt = useCallback((next: Prompt) => setPrompt(next), []);

  const title = useMemo(() => {
    switch (view) {
      case "site":
        return t("Buscar no Lutris");
      case "windows":
        return t("Instalar jogo do Windows");
      case "script":
        return t("Instalar de um script");
      case "roms":
        return t("Importar ROMs");
      case "local":
        return t("Adicionar jogo local");
      default:
        return t("Adicionar jogos");
    }
  }, [view]);

  return (
    <section className="addgames" aria-label={t("Adicionar jogos")}>
      <header className="addgames__head">
        <button
          type="button"
          className="btn btn--ghost"
          data-focusable
          onClick={() => (view === "hub" ? onBack() : setView("hub"))}
        >
          <ArrowLeft size={17} aria-hidden="true" />
          {view === "hub" ? t("Voltar") : t("Menu")}
        </button>
        <div>
          <h1>{title}</h1>
          <p>{t("Instale, importe ou cadastre um jogo no Lutris.")}</p>
        </div>
      </header>

      <div className="addgames__body" data-scroll-root>
        {view === "hub" && (
          <div className="addgames__list">
            <AddRow
              icon={<Search size={20} />}
              title={t("Procurar instaladores no site do Lutris")}
              subtitle={t("Busque jogos da comunidade e abra o instalador.")}
              onClick={() => setView("site")}
            />
            <AddRow
              icon={<Download size={20} />}
              title={t("Instalar jogo do Windows a partir de um executável")}
              subtitle={t("Crie um prefixo Wine e rode o instalador .exe.")}
              onClick={() => setView("windows")}
            />
            <AddRow
              icon={<FileCode2 size={20} />}
              title={t("Instalar de um script de instalação local")}
              subtitle={t("Execute um arquivo YAML do Lutris.")}
              onClick={() => setView("script")}
            />
            <AddRow
              icon={<Import size={20} />}
              title={t("Importar ROMs")}
              subtitle={t("Identifique ROMs por MD5 (TOSEC, No-Intro, Redump).")}
              onClick={() => setView("roms")}
            />
            <AddRow
              icon={<ListPlus size={20} />}
              title={t("Adicionar jogo local ou ROM de emulador")}
              subtitle={t("Configure um executável ou cadastre uma ROM manualmente.")}
              onClick={() => setView("local")}
            />
          </div>
        )}

        {view === "site" && (
          <SiteSearch
            onToast={onToast}
            onPrompt={openPrompt}
            onLog={log}
            onBack={() => setView("hub")}
          />
        )}
        {view === "windows" && (
          <WindowsForm
            onToast={onToast}
            onPrompt={openPrompt}
            onLog={log}
            onBack={() => setView("hub")}
          />
        )}
        {view === "script" && (
          <ScriptForm
            onToast={onToast}
            onLog={log}
            onBack={() => setView("hub")}
          />
        )}
        {view === "roms" && (
          <RomImport
            onToast={onToast}
            onLog={log}
            onLibraryChanged={onLibraryChanged}
            onBack={() => setView("hub")}
          />
        )}
        {view === "local" && (
          <LocalGameForm
            onToast={onToast}
            onPrompt={openPrompt}
            onLog={log}
            onLibraryChanged={onLibraryChanged}
            onBack={() => setView("hub")}
          />
        )}
      </div>

      <ActivityLog entries={activity} onToast={onToast} />

      {prompt && (
        <TextPrompt
          title={prompt.title}
          value={prompt.value}
          mode={prompt.mode}
          allowEmpty={prompt.allowEmpty}
          onApply={(value) => {
            prompt.onApply(value);
            setPrompt(null);
          }}
          onCancel={() => setPrompt(null)}
        />
      )}
    </section>
  );
}

function ActivityLog({
  entries,
  onToast,
}: {
  entries: ActivityEntry[];
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
  return (
    <section className="addgames__activity" aria-label={t("Atividade de adicionar jogos")}>
      <div className="addgames__activity-head">
        <h2>{t("Atividade")}</h2>
        <button
          type="button"
          className="btn btn--ghost btn--sm"
          data-focusable
          onClick={() => {
            api.openLutrisLog().catch((cause) =>
              onToast({
                tone: "danger",
                title: t("Log do Lutris indisponível"),
                detail: errorText(cause),
              }),
            );
          }}
        >{t("Abrir log do Lutris")}</button>
      </div>
      {entries.length === 0 ? (
        <p className="addgames__hint">{t("As ações desta tela aparecem aqui. Para o progresso de um instalador, abra o log do Lutris.")}</p>
      ) : (
        <ol className="addgames__activity-list">
          {entries
            .slice()
            .reverse()
            .map((entry) => (
              <li key={entry.id} className={`addgames__activity-item is-${entry.tone}`}>
                <time>{new Date(entry.at).toLocaleTimeString(getLanguage())}</time>
                <strong>{entry.title}</strong>
                {entry.detail && <code>{entry.detail}</code>}
              </li>
            ))}
        </ol>
      )}
    </section>
  );
}

function AddRow({
  icon,
  title,
  subtitle,
  onClick,
}: {
  icon: ReactNode;
  title: string;
  subtitle: string;
  onClick: () => void;
}) {
  return (
    <button type="button" className="addgame-row" data-focusable onClick={onClick}>
      <span className="addgame-row__icon">{icon}</span>
      <span className="addgame-row__text">
        <strong>{title}</strong>
        <small>{subtitle}</small>
      </span>
      <ChevronRight size={18} aria-hidden="true" />
    </button>
  );
}

function SiteSearch({
  onToast,
  onPrompt,
  onLog,
  onBack,
}: {
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onPrompt: (prompt: Prompt) => void;
  onLog: Log;
  onBack: () => void;
}) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<LutrisSearchResult[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const search = async (term: string) => {
    setQuery(term);
    if (!term.trim()) {
      setResults([]);
      return;
    }
    setBusy(true);
    setError("");
    try {
      const found = await api.searchLutrisGames(term);
      setResults(found);
      onLog(
        "info",
        t("Busca no Lutris"),
        t('{count} resultado(s) para "{term}".', { count: found.length, term }),
      );
    } catch (cause) {
      const detail = errorText(cause);
      setError(detail);
      onLog("danger", t("Busca no Lutris falhou"), detail);
    } finally {
      setBusy(false);
    }
  };

  const install = async (game: LutrisSearchResult) => {
    try {
      await api.openInstaller(game.slug);
      onLog(
        "info",
        t("Instalador aberto no Lutris"),
        t("{name} ({slug}); acompanhe no log do Lutris.", { name: game.name, slug: game.slug }),
      );
      onToast({
        tone: "info",
        title: t("Instalador aberto no Lutris"),
        detail: t("Conclua a instalação e volte ao Deck."),
      });
    } catch (cause) {
      onLog("danger", t("Instalador não abriu"), errorText(cause));
      onToast({
        tone: "danger",
        title: t("Não foi possível abrir o instalador"),
        detail: errorText(cause),
      });
    }
  };

  return (
    <div className="addgames__form">
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() =>
          onPrompt({
            title: t("Buscar no Lutris"),
            value: query,
            onApply: (value) => void search(value),
          })
        }
      >
        <Search size={16} aria-hidden="true" /> {query || t("Digite o nome do jogo")}
      </button>
      {busy && <p className="addgames__status"><Loader2 size={16} />{t("Buscando…")}</p>}
      {error && <p className="addgames__error">{error}</p>}
      <div className="addgames__results">
        {results.map((game) => (
          <button
            key={game.slug}
            type="button"
            className="addgames__result"
            data-focusable
            onClick={() => void install(game)}
          >
            <span>
              <strong>{game.name}</strong>
              <small>
                {[game.year, game.platforms.join(", ")].filter(Boolean).join(" · ")}
              </small>
            </span>
            <ChevronRight size={18} aria-hidden="true" />
          </button>
        ))}
        {!busy && query && results.length === 0 && !error && (
          <p className="addgames__status">{t("Nenhum instalador encontrado.")}</p>
        )}
      </div>
      <button type="button" className="btn btn--ghost" data-focusable onClick={onBack}>{t("Voltar ao menu")}</button>
    </div>
  );
}

function WindowsForm({
  onToast,
  onPrompt,
  onLog,
  onBack,
}: {
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onPrompt: (prompt: Prompt) => void;
  onLog: Log;
  onBack: () => void;
}) {
  const [name, setName] = useState("");
  const [preset, setPreset] = useState("win10");
  const [locale, setLocale] = useState("pt_BR.UTF-8");
  const [busy, setBusy] = useState(false);
  const presets = ["win11", "win10", "win7", "winxp", "win98"];

  const submit = async () => {
    if (!name.trim()) {
      onToast({ tone: "info", title: t("Informe o nome do jogo") });
      return;
    }
    setBusy(true);
    try {
      await api.installWindowsExe({
        name,
        slug: slugify(name),
        preset,
        locale,
      });
      onLog("info", t("Instalador Windows aberto"), `${name} · ${preset} · ${locale}`);
      onToast({
        tone: "info",
        title: t("Instalador do Windows aberto"),
        detail: t("Escolha o .exe e conclua no Lutris."),
      });
    } catch (cause) {
      onLog("danger", t("Instalador Windows falhou"), errorText(cause));
      onToast({
        tone: "danger",
        title: t("Não foi possível abrir o instalador"),
        detail: errorText(cause),
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="addgames__form">
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() =>
          onPrompt({
            title: t("Nome do jogo"),
            value: name,
            onApply: setName,
          })
        }
      >
        <Gamepad2 size={16} aria-hidden="true" /> {name || t("Nome do jogo")}
      </button>
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() => setPreset(presets[(presets.indexOf(preset) + 1) % presets.length])}
      >
        Windows: {preset}
      </button>
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() =>
          onPrompt({
            title: t("Locale do instalador"),
            value: locale,
            onApply: setLocale,
          })
        }
      >
        Locale: {locale}
      </button>
      <button type="button" className="btn btn--primary" data-focusable disabled={busy} onClick={() => void submit()}>
        {busy ? t("Abrindo…") : t("Abrir instalador")}
      </button>
      <button type="button" className="btn btn--ghost" data-focusable onClick={onBack}>{t("Voltar ao menu")}</button>
    </div>
  );
}

function ScriptForm({
  onToast,
  onLog,
  onBack,
}: {
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onLog: Log;
  onBack: () => void;
}) {
  const [busy, setBusy] = useState(false);

  const choose = async () => {
    const path = await api.pickPath(false);
    if (!path) return;
    setBusy(true);
    try {
      await api.installScript(path);
      onLog("info", t("Script aberto no Lutris"), path);
      onToast({
        tone: "info",
        title: t("Instalador aberto no Lutris"),
        detail: t("Conclua a instalação e volte ao Deck."),
      });
    } catch (cause) {
      onLog("danger", t("Script não abriu"), `${path}: ${errorText(cause)}`);
      onToast({
        tone: "danger",
        title: t("Não foi possível abrir o script"),
        detail: errorText(cause),
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="addgames__form">
      <p className="addgames__hint">
        {t("Selecione um arquivo .yml ou .yaml de instalador do Lutris.")}
      </p>
      <button type="button" className="btn btn--primary" data-focusable disabled={busy} onClick={() => void choose()}>
        <FileCode2 size={16} aria-hidden="true" /> {busy ? t("Abrindo…") : t("Escolher script")}
      </button>
      <button type="button" className="btn btn--ghost" data-focusable onClick={onBack}>{t("Voltar ao menu")}</button>
    </div>
  );
}

function RomImport({
  onToast,
  onLog,
  onLibraryChanged,
  onBack,
}: {
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onLog: Log;
  onLibraryChanged: () => void;
  onBack: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [results, setResults] = useState<RomImportResult[]>([]);
  const [directory, setDirectory] = useState("");
  const [fixing, setFixing] = useState<RomImportResult | null>(null);
  const [platforms, setPlatforms] = useState<RomPlatform[]>([]);
  const manualRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    void api
      .listRomPlatforms()
      .then(setPlatforms)
      .catch(() => {
        /* a lista de resultados ainda funciona com os ids */
      });
  }, []);

  useEffect(() => {
    if (!fixing) return;
    manualRef.current?.scrollIntoView({ block: "nearest" });
    manualRef.current
      ?.querySelector<HTMLElement>("[data-rom-first]")
      ?.focus();
  }, [fixing?.file]);

  const platformName = (id: string | null | undefined) => {
    if (!id) return null;
    return platforms.find((item) => item.id === id)?.label ?? id;
  };

  const choose = async () => {
    const path = await api.pickPath(true);
    if (!path) return;
    setDirectory(path);
    setBusy(true);
    try {
      const imported = await api.importRoms(path);
      setResults(imported);
      const ok = imported.filter((item) => !item.error).length;
      onLog(
        ok > 0 ? "success" : "info",
        t("Importação de ROMs: {ok} de {total}", { ok, total: imported.length }),
        path,
      );
      imported
        .filter((item) => item.error)
        .slice(0, 5)
        .forEach((item) => onLog("danger", t("ROM não importada"), `${item.file}: ${item.error}`));
      onToast({
        tone: ok > 0 ? "success" : "info",
        title: t("{ok} ROM(s) importada(s)", { ok }),
        detail: ok
          ? t("A biblioteca foi atualizada.")
          : t("Nenhum hash foi reconhecido. Use “Adicionar manualmente” para cadastrar cada ROM."),
      });
      if (ok > 0) onLibraryChanged();
    } catch (cause) {
      onLog("danger", t("Importação de ROMs falhou"), `${path}: ${errorText(cause)}`);
      onToast({
        tone: "danger",
        title: t("Não foi possível importar as ROMs"),
        detail: errorText(cause),
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="addgames__form">
      <p className="addgames__hint">{t("O Lutris identifica ROMs por MD5 e consulta TOSEC/No-Intro/Redump.")}</p>
      <button type="button" className="btn btn--primary" data-focusable disabled={busy} onClick={() => void choose()}>
        <FolderSearch size={16} aria-hidden="true" /> {busy ? t("Importando…") : t("Escolher pasta de ROMs")}
      </button>
      {directory && <code className="addgames__path">{directory}</code>}
      {busy && <p className="addgames__status"><Loader2 size={16} />{t("Lendo e identificando…")}</p>}
      {fixing && (
        <section
          ref={manualRef}
          className="addgames__manual"
          role="dialog"
          aria-label={t("Adicionar ROM manualmente")}
        >
          <header className="addgames__manual-head">
            <h2>{t("Adicionar ROM manualmente")}</h2>
            <button
              type="button"
              className="btn btn--ghost btn--sm"
              data-focusable
              data-modal-close
              onClick={() => setFixing(null)}
            >{t("Fechar")}</button>
          </header>
          <RomManualForm
            seed={{
              file: fixing.file,
              name: fixing.suggestedName ?? fileStem(fixing.file),
              platform: fixing.suggestedPlatform ?? null,
            }}
            onToast={onToast}
            onLog={onLog}
            onCreated={(game) => {
              setResults((current) =>
                current.map((item) =>
                  item.file === fixing.file
                    ? {
                        ...item,
                        name: game.name,
                        platform: game.platform,
                        id: game.id,
                        error: null,
                      }
                    : item,
                ),
              );
              setFixing(null);
              onLibraryChanged();
            }}
            onCancel={() => setFixing(null)}
          />
        </section>
      )}
      <div className="addgames__results">
        {results.map((item) => (
          <div key={item.file} className={`addgames__result ${item.error ? "is-error" : ""}`}>
            <span>
              <strong>{item.name ?? item.file.split("/").pop()}</strong>
              <small>
                {item.error ? (
                  <>
                    {item.error}
                    {item.suggestedPlatform
                      ? ` · ${t("plataforma sugerida: {platform}", { platform: platformName(item.suggestedPlatform) ?? "" })}`
                      : ""}
                  </>
                ) : (
                  <>
                    {t("Importado")}
                    {item.platform ? ` · ${platformName(item.platform)}` : ""}
                  </>
                )}
              </small>
            </span>
            {item.error && (
              <button
                type="button"
                className="btn btn--ghost btn--sm"
                data-focusable
                onClick={() => setFixing(item)}
              >{t("Adicionar manualmente")}</button>
            )}
          </div>
        ))}
      </div>
      <button type="button" className="btn btn--ghost" data-focusable onClick={onBack}>{t("Voltar ao menu")}</button>
    </div>
  );
}

function LocalGameForm({
  onToast,
  onPrompt,
  onLog,
  onLibraryChanged,
  onBack,
}: {
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onPrompt: (prompt: Prompt) => void;
  onLog: Log;
  onLibraryChanged: () => void;
  onBack: () => void;
}) {
  const [name, setName] = useState("");
  const [runner, setRunner] = useState<"wine" | "linux">("wine");
  const [executable, setExecutable] = useState("");
  const [directory, setDirectory] = useState("");
  const [args, setArgs] = useState("");
  const [prefix, setPrefix] = useState("");
  const [busy, setBusy] = useState(false);
  const [created, setCreated] = useState<Game | null>(null);
  const [mode, setMode] = useState<"game" | "rom">("game");

  const pick = async (kind: "executable" | "directory" | "prefix") => {
    const path = await api.pickPath(kind !== "executable");
    if (!path) return;
    if (kind === "executable") setExecutable(path);
    else if (kind === "directory") setDirectory(path);
    else setPrefix(path);
  };

  const submit = async () => {
    if (!name.trim() || !executable || !directory) {
      onToast({
        tone: "info",
        title: t("Preencha nome, executável e diretório"),
      });
      return;
    }
    setBusy(true);
    try {
      const game = await api.addLocalGame({
        name,
        runner,
        executable,
        directory,
        args: args || null,
        prefix: prefix || null,
      });
      onLog(
        "success",
        "Jogo adicionado",
        `${game.name} · id ${game.id} · ${game.configPath ?? "sem YAML"}`,
      );
      onToast({
        tone: "success",
        title: t("{name} adicionado", { name: game.name }),
        detail: t("A biblioteca foi atualizada."),
      });
      setCreated(game);
      onLibraryChanged();
    } catch (cause) {
      onLog("danger", t("Adicionar jogo falhou"), errorText(cause));
      onToast({
        tone: "danger",
        title: t("Não foi possível adicionar o jogo"),
        detail: errorText(cause),
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="addgames__form">
      <div className="addgames__modes" role="tablist" aria-label={t("Tipo de jogo")}>
        <button
          type="button"
          className="btn btn--ghost"
          data-focusable
          aria-current={mode === "game" ? "true" : undefined}
          onClick={() => setMode("game")}
        >{t("Jogo instalado")}</button>
        <button
          type="button"
          className="btn btn--ghost"
          data-focusable
          aria-current={mode === "rom" ? "true" : undefined}
          onClick={() => setMode("rom")}
        >{t("ROM/Emulador")}</button>
      </div>
      {mode === "rom" ? (
        <RomManualForm
          onToast={onToast}
          onLog={onLog}
          onCreated={() => onLibraryChanged()}
        />
      ) : (
        <>
      {created && (
        <div className="addgames__success" role="status">
          <strong>{t("{name} foi adicionado à biblioteca.", { name: created.name })}</strong>
          <code>{created.configPath ?? t("configuração sem arquivo YAML")}</code>
          <small>{t("O backup do banco está no log de atividade abaixo.")}</small>
        </div>
      )}
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() => onPrompt({ title: t("Nome do jogo"), value: name, onApply: setName })}
      >
        {name || t("Nome do jogo")}
      </button>
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() => setRunner((current) => (current === "wine" ? "linux" : "wine"))}
      >
        Runner: {runner === "wine" ? "Wine" : "Linux"}
      </button>
      <button type="button" className="btn btn--ghost" data-focusable onClick={() => void pick("executable")}>
        <FolderSearch size={16} aria-hidden="true" /> {executable || t("Executável")}
      </button>
      <button type="button" className="btn btn--ghost" data-focusable onClick={() => void pick("directory")}>
        <FolderSearch size={16} aria-hidden="true" /> {directory || t("Diretório de trabalho")}
      </button>
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() => onPrompt({ title: t("Argumentos"), value: args, allowEmpty: true, onApply: setArgs })}
      >
        {t("Argumentos")}: {args || t("nenhum")}
      </button>
      {runner === "wine" && (
        <button type="button" className="btn btn--ghost" data-focusable onClick={() => void pick("prefix")}>
          <FolderSearch size={16} aria-hidden="true" /> {prefix || t("Prefixo Wine (opcional)")}
        </button>
      )}
      <button type="button" className="btn btn--primary" data-focusable disabled={busy} onClick={() => void submit()}>
        {busy ? t("Adicionando…") : t("Adicionar à biblioteca")}
      </button>
      <button type="button" className="btn btn--ghost" data-focusable onClick={onBack}>{t("Voltar ao menu")}</button>
        </>
      )}
    </div>
  );
}
