import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  ArrowLeft,
  Download,
  ExternalLink,
  Loader2,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { api, isDemo } from "../lib/api";
import { errorText } from "../lib/errors";
import { getLanguage, t } from "../lib/i18n";
import type { MessageKey } from "../lib/i18n";
import type {
  Pcsx2Graphics,
  Preflight,
  RunnerDone,
  RunnerList,
  RunnerProgress,
  SchemaResponse,
  ToastMessage,
  WineVersionInfo,
} from "../lib/types";
import { ConfirmModal } from "../components/ConfirmModal";

type InstallTarget = {
  version: WineVersionInfo;
  preflight: Preflight;
};

const EMULATOR_SLUGS = [
  "pcsx2",
  "ppsspp",
  "rpcs3",
  "shadps4",
  "dolphin",
  "libretro",
  "dosbox",
  "scummvm",
];

const PHASE_LABEL: Record<string, MessageKey> = {
  checking: "Checando espaço",
  downloading: "Baixando",
  extracting: "Extraindo",
  verifying: "Verificando",
};

function phaseLabel(phase: string): string {
  const key = PHASE_LABEL[phase];
  return key ? t(key) : phase;
}

const MB = 1024 * 1024;

function formatSize(bytes: number | null | undefined): string {
  if (bytes == null || !Number.isFinite(bytes) || bytes <= 0) {
    return t("tamanho desconhecido");
  }
  const megabytes = bytes / MB;
  if (megabytes >= 1024) {
    const gigabytes = megabytes / 1024;
    return `${gigabytes.toLocaleString(getLanguage(), {
      maximumFractionDigits: 1,
    })} GB`;
  }
  return `${Math.max(1, Math.round(megabytes)).toLocaleString(getLanguage())} MB`;
}

function gamesUsingLabel(count: number): string {
  return count === 1
    ? t("1 jogo usa esta versão")
    : t("{count} jogos usam esta versão", { count });
}

function missingBytes(preflight: Preflight): number {
  return Math.max(0, preflight.requiredBytes - preflight.freeBytes);
}

function percentOf(progress: RunnerProgress): number {
  const value = Number.isFinite(progress.percent)
    ? progress.percent
    : progress.total > 0
      ? (progress.downloaded / progress.total) * 100
      : 0;
  return Math.max(0, Math.min(100, Math.round(value)));
}

/** Os campos de `OtherRunner` são exibidos com o rótulo que o backend manda. */
function otherRow(item: { slug: string; name: string; installed: boolean }) {
  return { key: item.slug, label: item.name, installed: item.installed };
}

function installMessage({ version, preflight }: InstallTarget): string {
  const free = formatSize(preflight.freeBytes);
  const required = formatSize(preflight.requiredBytes);
  const download =
    preflight.downloadBytes != null
      ? formatSize(preflight.downloadBytes)
      : "tamanho desconhecido";

  if (!preflight.ok) {
    return t(
      "{folder} precisa de {required} livres para baixar e extrair, mas só há {free}. Faltam {missing}. Libere espaço e verifique de novo — nada foi baixado.",
      {
        folder: version.folder,
        required,
        free,
        missing: formatSize(missingBytes(preflight)),
      },
    );
  }

  return t(
    "Download de {download}. O Deck exige {required} livres (há {free}) e publica a pasta {folder} em runners/wine. Feche o Lutris e encerre qualquer jogo antes de confirmar.",
    { download, required, free, folder: version.folder },
  );
}

function removeMessage(version: WineVersionInfo): string {
  const parts: string[] = [];

  if (version.health === "incomplete") {
    parts.push(
      t("A pasta {folder} está incompleta (sem bin/wine, dist/bin/wine ou files/bin/wine). Remover limpa o que sobrou.", { folder: version.folder }),
    );
  } else {
    parts.push(
      t("A pasta {folder} vai para a lixeira do sistema. O Deck nunca apaga em definitivo.", { folder: version.folder }),
    );
  }

  const used = version.usedBy ?? [];
  if (used.length > 0) {
    parts.push(
      t("Jogos que usam esta versão: {games}. Eles vão precisar de outra versão no Lutris.", {
        games: used.map((game) => game.name).join(", "),
      }),
    );
  } else {
    parts.push(t("Nenhum jogo aponta explicitamente para esta versão."));
  }

  if (version.recommended) {
    parts.push(
      t("Esta é a versão recomendada pelo Lutris: novos jogos podem escolhê-la e ela deixa de aparecer até ser instalada de novo."),
    );
  }

  return parts.join(" ");
}

export function RunnersScreen({
  onBack,
  onToast,
  onConfigureRunner,
  lutrisRunning,
  gameRunning,
}: {
  onBack: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onConfigureRunner: (slug: string) => void;
  lutrisRunning: boolean;
  gameRunning: boolean;
}) {
  const [list, setList] = useState<RunnerList | null>(null);
  const [schema, setSchema] = useState<SchemaResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState("");

  const [progress, setProgress] = useState<RunnerProgress | null>(null);
  const [cancelBusy, setCancelBusy] = useState(false);

  const [preflightBusy, setPreflightBusy] = useState<string | null>(null);
  const [spaceWarning, setSpaceWarning] = useState<Record<string, Preflight>>(
    {},
  );
  const [pcsx2, setPcsx2] = useState<Pcsx2Graphics | null>(null);
  const [pcsx2Open, setPcsx2Open] = useState(false);
  const [pcsx2Saving, setPcsx2Saving] = useState(false);
  const [installTarget, setInstallTarget] = useState<InstallTarget | null>(null);
  const [installing, setInstalling] = useState(false);
  const [removeTarget, setRemoveTarget] = useState<WineVersionInfo | null>(null);
  const [removing, setRemoving] = useState(false);
  const shownDone = useRef(0);

  const demoUnavailable = useCallback(
    (action: string) => {
      onToast({
        tone: "info",
        title: t("Indisponível na demonstração"),
        detail: t("{action} só funciona na janela nativa “Lutris Deck”.", { action }),
      });
    },
    [onToast],
  );

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError("");
    try {
      const data = await api.listWineVersions();
      setList(data);
    } catch (error) {
      setList(null);
      setLoadError(errorText(error));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    api
      .configSchema()
      .then(setSchema)
      .catch(() => setSchema(null));
  }, []);

  const handleDone = useCallback(
    (done: RunnerDone) => {
      if (done.finishedAt && shownDone.current === done.finishedAt) return;
      shownDone.current = done.finishedAt;
      setProgress(null);
      setCancelBusy(false);
      if (done.status === "success") {
        onToast({
          tone: "success",
          title: `${done.folder} instalada`,
          detail: done.message || t("A versão já está disponível no Lutris."),
        });
      } else if (done.status === "cancelled") {
        onToast({
          tone: "info",
          title: t("Instalação cancelada"),
          detail: done.message || "Nada foi publicado.",
        });
      } else {
        onToast({
          tone: "danger",
          title: t("A instalação falhou"),
          detail: done.message,
        });
      }
      void load();
    },
    [load, onToast],
  );

  useEffect(() => {
    if (isDemo) return;
    let disposed = false;
    const disposers: Array<() => void> = [];

    Promise.all([
      listen<RunnerProgress>("runner-progress", (event) => {
        setProgress(event.payload);
      }),
      listen<RunnerDone>("runner-done", (event) => {
        handleDone(event.payload);
        void api.takeRunnerDone();
      }),
    ])
      .then((fns) => {
        if (disposed) fns.forEach((fn) => fn());
        else disposers.push(...fns);
      })
      .catch(() => {
        /* sem Tauri, a tela continua mostrando a lista local */
      });

    return () => {
      disposed = true;
      disposers.forEach((fn) => fn());
    };
  }, [handleDone]);

  useEffect(() => {
    if (isDemo) return;
    let disposed = false;
    api
      .getRunnerTask()
      .then((task) => {
        if (disposed || !task) return;
        setProgress(task);
      })
      .catch(() => {
        /* retomar é conveniência: falhar aqui não quebra a tela */
      });
    api
      .takeRunnerDone()
      .then((done) => {
        if (disposed || !done) return;
        handleDone(done);
      })
      .catch(() => {
        /* o resultado perdido não pode quebrar a lista */
      });
    return () => {
      disposed = true;
    };
  }, [handleDone]);

  const installBlocked = lutrisRunning || gameRunning;
  const actionLocked = Boolean(progress) || installing || removing;

  const versions = useMemo(() => {
    if (!list) return [];
    return [...list.versions].sort(
      (a, b) =>
        Number(b.recommended) - Number(a.recommended) ||
        Number(b.installed) - Number(a.installed) ||
        a.version.localeCompare(b.version, "pt-BR"),
    );
  }, [list]);

  const others = useMemo(() => {
    if (!list) return [];
    return (list.others ?? []).map(otherRow);
  }, [list]);

  const emulators = useMemo(() => {
    const bySlug = new Map<
      string,
      { slug: string; label: string; installed: boolean; configurable: boolean }
    >();
    for (const runner of schema?.runners ?? []) {
      if (!EMULATOR_SLUGS.includes(runner.slug)) continue;
      bySlug.set(runner.slug, {
        slug: runner.slug,
        label: runner.label,
        installed: others.some((item) => item.key === runner.slug && item.installed),
        configurable: !runner.error && (runner.runner?.length ?? 0) > 0,
      });
    }
    for (const other of others) {
      if (!EMULATOR_SLUGS.includes(other.key) || bySlug.has(other.key)) continue;
      bySlug.set(other.key, {
        slug: other.key,
        label: other.label,
        installed: other.installed,
        configurable: false,
      });
    }
    return [...bySlug.values()].sort(
      (a, b) => EMULATOR_SLUGS.indexOf(a.slug) - EMULATOR_SLUGS.indexOf(b.slug),
    );
  }, [others, schema]);

  const unspecified = useMemo(() => {
    if (!list) return [];
    const seen = new Map<number, string>();
    for (const version of list.versions) {
      for (const game of version.unspecifiedUsers ?? []) {
        seen.set(game.id, game.name);
      }
    }
    return [...seen.entries()].map(([id, name]) => ({ id, name }));
  }, [list]);

  const startInstall = useCallback(
    async (version: WineVersionInfo) => {
      if (isDemo) {
        demoUnavailable(t("Instalar versões de Wine"));
        return;
      }
      if (installBlocked) return;
      if (!version.url) {
        onToast({
          tone: "info",
          title: t("Sem link de download"),
          detail: t("O lutris.net não publicou um endereço para esta versão."),
        });
        return;
      }
      setPreflightBusy(version.folder);
      try {
        const preflight = await api.preflightWineInstall(version.url);
        setSpaceWarning((current) => {
          const next = { ...current };
          if (preflight.ok) delete next[version.folder];
          else next[version.folder] = preflight;
          return next;
        });
        setInstallTarget({ version, preflight });
      } catch (error) {
        onToast({
          tone: "danger",
          title: t("Não foi possível checar o espaço"),
          detail: errorText(error),
        });
      } finally {
        setPreflightBusy(null);
      }
    },
    [demoUnavailable, installBlocked, onToast],
  );

  const confirmInstall = useCallback(async () => {
    const target = installTarget;
    if (!target || !target.preflight.ok || !target.version.url) {
      setInstallTarget(null);
      return;
    }
    if (isDemo) {
      setInstallTarget(null);
      demoUnavailable(t("Instalar versões de Wine"));
      return;
    }
    setInstalling(true);
    try {
      await api.installWineVersion(target.version.folder, target.version.url);
      setInstallTarget(null);
      setProgress((current) =>
        current ?? {
          folder: target.version.folder,
          phase: "checking",
          downloaded: 0,
          total: 0,
          percent: 0,
          message: t("Preparando a instalação…"),
        },
      );
      onToast({
        tone: "info",
        title: t("Instalação iniciada"),
        detail: target.version.folder,
      });
    } catch (error) {
      onToast({
        tone: "danger",
        title: t("Não foi possível iniciar a instalação"),
        detail: errorText(error),
      });
    } finally {
      setInstalling(false);
    }
  }, [demoUnavailable, installTarget, onToast]);

  const cancelInstall = useCallback(async () => {
    if (isDemo) {
      demoUnavailable(t("Cancelar downloads"));
      return;
    }
    setCancelBusy(true);
    try {
      await api.cancelRunnerInstall();
      onToast({
        tone: "info",
        title: t("Cancelamento pedido"),
        detail: t("A instalação para no próximo ponto de checagem e limpa os temporários."),
      });
    } catch (error) {
      onToast({
        tone: "danger",
        title: t("Não foi possível cancelar"),
        detail: errorText(error),
      });
      setCancelBusy(false);
    }
  }, [demoUnavailable, onToast]);

  const startRemove = useCallback(
    (version: WineVersionInfo) => {
      if (isDemo) {
        demoUnavailable(t("Remover versões"));
        return;
      }
      if (installBlocked) return;
      setRemoveTarget(version);
    },
    [demoUnavailable, installBlocked],
  );

  const confirmRemove = useCallback(async () => {
    const target = removeTarget;
    if (!target) return;
    if (isDemo) {
      setRemoveTarget(null);
      demoUnavailable(t("Remover versões"));
      return;
    }
    setRemoving(true);
    try {
      await api.removeWineVersion(target.folder);
      setRemoveTarget(null);
      onToast({
        tone: "success",
        title: t("{folder} removida", { folder: target.folder }),
        detail: t("A pasta foi para a lixeira do sistema."),
      });
      void load();
    } catch (error) {
      const code = (error as { code?: string } | null)?.code;
      onToast({
        tone: "danger",
        title:
          code === "runner_trash_failed"
            ? t("A lixeira não aceitou a remoção")
            : t("Não foi possível remover"),
        detail:
          code === "runner_trash_failed"
            ? t("{message} Nada foi apagado.", { message: errorText(error) })
            : errorText(error),
      });
    } finally {
      setRemoving(false);
    }
  }, [demoUnavailable, load, onToast, removeTarget]);

  const openLutris = useCallback(async () => {
    if (isDemo) {
      demoUnavailable(t("Abrir o Lutris"));
      return;
    }
    try {
      await api.openInLutris();
    } catch (error) {
      onToast({
        tone: "danger",
        title: t("Não foi possível abrir o Lutris"),
        detail: errorText(error),
      });
    }
  }, [demoUnavailable, onToast]);

  const openPcsx2Graphics = useCallback(async () => {
    setPcsx2Open(true);
    setPcsx2(null);
    try {
      setPcsx2(await api.pcsx2Graphics());
    } catch (error) {
      setPcsx2Open(false);
      onToast({
        tone: "danger",
        title: t("Não foi possível ler os gráficos do PCSX2"),
        detail: errorText(error),
      });
    }
  }, [onToast]);

  const savePcsx2Graphics = useCallback(async () => {
    if (!pcsx2) return;
    setPcsx2Saving(true);
    try {
      const saved = await api.savePcsx2Graphics(pcsx2.upscaleMultiplier);
      setPcsx2(saved);
      setPcsx2Open(false);
      onToast({
        tone: "success",
        title: t("Gráficos do PCSX2 salvos"),
        detail: t("Reinicie o PCSX2 para ver a mudança."),
      });
    } catch (error) {
      onToast({
        tone: "danger",
        title: t("Não foi possível salvar os gráficos do PCSX2"),
        detail: errorText(error),
      });
    } finally {
      setPcsx2Saving(false);
    }
  }, [onToast, pcsx2]);

  const progressPercent = progress ? percentOf(progress) : 0;

  return (
    <section className="screen runners" aria-label={t("Runners")} data-scroll-root>
      <header className="runners__head">
        <button
          type="button"
          className="btn btn--ghost btn--sm"
          data-focusable
          onClick={onBack}
        >
          <ArrowLeft size={16} aria-hidden="true" />{t("Voltar")}</button>
        <div className="runners__title">
          <h1>{t("Runners")}</h1>
          <p>{t("Baixe versões do Wine/Proton, veja o espaço em disco e remova para a lixeira sem apagar nada em definitivo.")}</p>
        </div>
        <div className="runners__actions">
          <button
            type="button"
            className="btn btn--ghost btn--sm"
            data-focusable
            disabled={loading}
            onClick={() => void load()}
          >
            <RefreshCw size={15} aria-hidden="true" />
            {loading ? t("Consultando…") : t("Recarregar")}
          </button>
        </div>
      </header>

      {isDemo && (
        <p className="runners__note">
          <AlertTriangle size={15} aria-hidden="true" />
          <span>{t("Modo demonstração: versões, tamanhos e jogos são inventados. Nenhuma ação toca no disco do Lutris.")}</span>
        </p>
      )}

      {lutrisRunning && (
        <p className="runners__warning">{t("O Lutris está aberto. Fechar o Lutris libera instalar e remover: ele lista as pastas temporárias como se fossem versões.")}</p>
      )}

      {gameRunning && (
        <p className="runners__warning">{t("Há um jogo rodando. Instalar e remover ficam bloqueados até o jogo encerrar.")}</p>
      )}

      {list?.apiError && (
        <p className="runners__warning">
          {t("Não foi possível consultar o lutris.net: {error}. A lista local continua abaixo.", {
            error: list.apiError,
          })}{" "}
          <button
            type="button"
            className="link"
            data-focusable
            onClick={() => void load()}
          >{t("Tentar de novo")}</button>
        </p>
      )}

      {progress && (
        <section
          className="runners__progress"
          aria-live="polite"
          aria-label={t("Progresso da instalação")}
        >
          <div className="runners__progress-head">
            <strong>{progress.folder}</strong>
            <span>{phaseLabel(progress.phase)}</span>
          </div>
          <div
            className="runners__bar"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={progressPercent}
          >
            <span style={{ width: `${progressPercent}%` }} />
          </div>
          <div className="runners__progress-meta">
            <span>{progress.message}</span>
            <span>
              {progress.total > 0
                ? `${formatSize(progress.downloaded)} ${t("de")} ${formatSize(
                    progress.total,
                  )}`
                : formatSize(progress.downloaded)}{" "}
              · {progressPercent}%
            </span>
          </div>
          <div className="runners__progress-actions">
            <button
              type="button"
              className="btn btn--danger btn--sm"
              data-focusable
              data-runner-cancel
              disabled={progress.phase === "verifying" || cancelBusy}
              onClick={() => void cancelInstall()}
            >
              {cancelBusy ? t("Cancelando…") : t("Cancelar")}
            </button>
            {progress.phase === "verifying" && (
              <span className="runners__progress-hint">{t("A verificação final é rápida; o cancelamento fica desabilitado agora.")}</span>
            )}
          </div>
        </section>
      )}

      {loading && !list && !loadError && (
        <p className="runners__status">
          <Loader2 size={16} className="runners__spin" aria-hidden="true" />{t("Consultando o lutris.net e as versões instaladas…")}</p>
      )}

      {loadError && !list && (
        <div className="state state--inline" role="alert">
          <div className="state__icon state__icon--danger">
            <AlertTriangle size={28} aria-hidden="true" />
          </div>
          <h2>{t("Não foi possível listar os runners")}</h2>
          <p>{loadError}</p>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            onClick={() => void load()}
          >{t("Tentar de novo")}</button>
        </div>
      )}

      {list && (
        <>
          <section className="runners__section" aria-label="Wine e Proton">
            <div className="runners__section-head">
              <h2>{t("Wine / Proton")}</h2>
              <p>{t("A recomendada segue a regra do Lutris. Instalar exige o Lutris fechado; a pasta publicada usa o mesmo nome que o Lutris grava.")}</p>
            </div>

            {unspecified.length > 0 && (
              <p className="runners__note">
                <AlertTriangle size={15} aria-hidden="true" />
                <span>
                  <strong>
                    {unspecified.length === 1
                      ? t("1 jogo usa o padrão do Lutris")
                      : t("{count} jogos usam o padrão do Lutris", { count: unspecified.length })}
                  </strong>{" "}
                  — {t("{names}. Esses jogos não são atribuídos a nenhum cartão.", { names: unspecified.map((game) => game.name).join(", ") })}
                </span>
              </p>
            )}

            {versions.length === 0 ? (
              <p className="runners__empty">{t("Nenhuma versão de Wine foi encontrada — nem na API, nem em runners/wine.")}</p>
            ) : (
              <div className="runners__cards">
                {versions.map((version) => {
                  const complete = version.health === "complete";
                  const incomplete = version.health === "incomplete";
                  const present = version.health !== null;
                  const usedBy = version.usedBy ?? [];
                  const busy = preflightBusy === version.folder;
                  const warning = spaceWarning[version.folder];

                  return (
                    <article
                      key={version.folder}
                      className={`runners-card${
                        version.recommended ? " is-recommended" : ""
                      }`}
                    >
                      <div className="runners-card__main">
                        <div className="runners-card__title">
                          <h3>{version.version}</h3>
                          <span className="mono">{version.architecture}</span>
                          {version.recommended && (
                            <span className="runners-badge runners-badge--recommended">{t("recomendada")}</span>
                          )}
                          {complete && (
                            <span className="runners-badge runners-badge--installed">{t("instalada")}</span>
                          )}
                          {incomplete && (
                            <span className="runners-badge runners-badge--incomplete">{t("incompleta")}</span>
                          )}
                        </div>
                        <p className="runners-card__meta">
                          {present
                            ? t("{size} em disco", { size: formatSize(version.sizeBytes) })
                            : t("Não instalada")}
                          {usedBy.length > 0
                            ? ` · ${gamesUsingLabel(usedBy.length)}`
                            : ""}
                        </p>
                        {usedBy.length > 0 && (
                          <p className="runners-card__games">
                            {usedBy.map((game) => game.name).join(", ")}
                          </p>
                        )}
                        {warning && (
                          <p className="runners-card__warning">
                            <AlertTriangle size={14} aria-hidden="true" />
                            <span>
                              {t("Espaço insuficiente: precisa de {required}, livre {free} (faltam {missing}).", {
                                required: formatSize(warning.requiredBytes),
                                free: formatSize(warning.freeBytes),
                                missing: formatSize(missingBytes(warning)),
                              })}
                            </span>
                            <button
                              type="button"
                              className="link"
                              data-focusable
                              disabled={busy}
                              onClick={() => void startInstall(version)}
                            >{t("Verificar de novo")}</button>
                          </p>
                        )}
                      </div>

                      <div className="runners-card__actions">
                        {present ? (
                          <button
                            type="button"
                            className="btn btn--danger btn--sm"
                            data-focusable
                            disabled={installBlocked || actionLocked}
                            onClick={() => startRemove(version)}
                          >
                            <Trash2 size={15} aria-hidden="true" />
                            {incomplete ? t("Limpar") : t("Remover")}
                          </button>
                        ) : (
                          <button
                            type="button"
                            className="btn btn--primary btn--sm"
                            data-focusable
                            disabled={
                              installBlocked ||
                              actionLocked ||
                              busy ||
                              Boolean(warning) ||
                              !version.url
                            }
                            onClick={() => void startInstall(version)}
                          >
                            {busy ? (
                              <Loader2
                                size={15}
                                className="runners__spin"
                                aria-hidden="true"
                              />
                            ) : (
                              <Download size={15} aria-hidden="true" />
                            )}
                            {busy
                              ? t("Checando…")
                              : version.url
                                ? t("Instalar")
                                : t("Sem link")}
                          </button>
                        )}
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </section>

          <section className="runners__section" aria-label={t("Emuladores")}>
            <div className="runners__section-head">
              <h2>{t("Emuladores")}</h2>
              <p>{t("Configuração global do runner. Instalar ou atualizar abre o Lutris.")}</p>
            </div>
            {emulators.length === 0 ? (
              <p className="runners__empty">{t("Nenhum emulador encontrado em runners/.")}</p>
            ) : (
              <div className="runners__others">
                {emulators.map((runner) => (
                  <div key={runner.slug} className="runners__other">
                    <div className="runners__other-text">
                      <strong>{runner.label}</strong>
                      <small>
                        {runner.installed ? t("Instalado") : t("Não instalado")}
                        {runner.configurable ? "" : ` · ${t("sem catálogo de opções")}`}
                      </small>
                    </div>
                    <div className="runners__other-actions">
                      {runner.slug === "pcsx2" && (
                        <button
                          type="button"
                          className="btn btn--ghost btn--sm"
                          data-focusable
                          onClick={() => void openPcsx2Graphics()}
                        >
                          {t("Gráficos")}
                        </button>
                      )}
                      <button
                        type="button"
                        className="btn btn--primary btn--sm"
                        data-focusable
                        disabled={!runner.configurable}
                        onClick={() => onConfigureRunner(runner.slug)}
                      >
                        {t("Configurar")}
                      </button>
                      <button
                        type="button"
                        className="btn btn--ghost btn--sm"
                        data-focusable
                        onClick={() => void openLutris()}
                      >
                        <ExternalLink size={15} aria-hidden="true" /> {t("Abrir no Lutris")}
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>
        </>
      )}

      {pcsx2Open && (
        <div
          className="modal-overlay"
          role="dialog"
          aria-modal="true"
          aria-label={t("Gráficos do PCSX2")}
        >
          <div
            className="modal-overlay__scrim"
            onClick={pcsx2Saving ? undefined : () => setPcsx2Open(false)}
            aria-hidden="true"
          />
          <div className="modal-panel pcsx2-graphics">
            <header className="modal-head">
              <h2 className="modal-title">{t("Gráficos do PCSX2")}</h2>
              <p className="modal-message">{t("Resolução interna (upscaling)")}</p>
            </header>

            {pcsx2 ? (
              <>
                {pcsx2.running && (
                  <p className="notice notice--warning" role="status">
                    {t("Feche o PCSX2 para alterar os gráficos.")}
                  </p>
                )}
                <div
                  className="pcsx2-scale"
                  role="group"
                  aria-label={t("Resolução interna (upscaling)")}
                >
                  {[1, 2, 3, 4, 5, 6].map((scale) => (
                    <button
                      key={scale}
                      type="button"
                      className={`chip chip--button ${
                        pcsx2.upscaleMultiplier === scale ? "chip--active" : ""
                      }`}
                      data-focusable
                      aria-pressed={pcsx2.upscaleMultiplier === scale}
                      onClick={() =>
                        setPcsx2({ ...pcsx2, upscaleMultiplier: scale })
                      }
                    >
                      {scale}x{scale === 1 ? ` (${t("Nativo")})` : ""}
                    </button>
                  ))}
                </div>
                <p className="modal-hint">
                  {t("Aumentar a resolução interna melhora a imagem, mas pesa mais na GPU.")}{" "}
                  {t("3x–4x costuma dar um bom ganho de imagem.")}
                </p>
                <p className="modal-hint">{t("A mudança vale para todos os jogos PCSX2.")}</p>
                <code className="modal-path">{t("Arquivo: {path}", { path: pcsx2.path })}</code>
              </>
            ) : (
              <p className="modal-hint">
                {t("Não foi possível ler os gráficos do PCSX2")}
              </p>
            )}

            <div className="modal-actions">
              <button
                type="button"
                className="btn"
                data-focusable
                data-modal-close
                disabled={pcsx2Saving}
                onClick={() => setPcsx2Open(false)}
              >
                {t("Cancelar")}
              </button>
              <button
                type="button"
                className="btn btn--primary"
                data-focusable
                disabled={!pcsx2 || pcsx2.running || pcsx2Saving}
                onClick={() => void savePcsx2Graphics()}
              >
                {pcsx2Saving ? t("Salvando…") : t("Aplicar upscaling")}
              </button>
            </div>
          </div>
        </div>
      )}

      {installTarget && (
        <ConfirmModal
          title={
            installTarget.preflight.ok
              ? t("Instalar {version}?", { version: installTarget.version.version })
              : t("Espaço insuficiente")
          }
          message={installMessage(installTarget)}
          confirmLabel={
            installTarget.preflight.ok ? t("Baixar e instalar") : t("Fechar")
          }
          cancelLabel={installTarget.preflight.ok ? t("Cancelar") : t("Voltar")}
          tone={installTarget.preflight.ok ? "normal" : "danger"}
          busy={installing}
          onConfirm={() => void confirmInstall()}
          onCancel={() => setInstallTarget(null)}
        />
      )}

      {removeTarget && (
        <ConfirmModal
          title={
            removeTarget.health === "incomplete"
              ? t("Limpar pasta incompleta?")
              : t("Remover {version}?", { version: removeTarget.version })
          }
          message={removeMessage(removeTarget)}
          confirmLabel={
            removeTarget.health === "incomplete"
              ? t("Mover para a lixeira")
              : t("Remover")
          }
          cancelLabel={t("Cancelar")}
          tone="danger"
          busy={removing}
          onConfirm={() => void confirmRemove()}
          onCancel={() => setRemoveTarget(null)}
        />
      )}
    </section>
  );
}
