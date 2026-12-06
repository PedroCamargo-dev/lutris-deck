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
import type {
  Preflight,
  RunnerDone,
  RunnerList,
  RunnerProgress,
  ToastMessage,
  WineVersionInfo,
} from "../lib/types";
import { ConfirmModal } from "../components/ConfirmModal";

type InstallTarget = {
  version: WineVersionInfo;
  preflight: Preflight;
};

const PHASE_LABEL: Record<string, string> = {
  checking: "Checando espaço",
  downloading: "Baixando",
  extracting: "Extraindo",
  verifying: "Verificando",
};

const MB = 1024 * 1024;

function formatSize(bytes: number | null | undefined): string {
  if (bytes == null || !Number.isFinite(bytes) || bytes <= 0) {
    return "tamanho desconhecido";
  }
  const megabytes = bytes / MB;
  if (megabytes >= 1024) {
    const gigabytes = megabytes / 1024;
    return `${gigabytes.toLocaleString("pt-BR", {
      maximumFractionDigits: 1,
    })} GB`;
  }
  return `${Math.max(1, Math.round(megabytes)).toLocaleString("pt-BR")} MB`;
}

function gamesUsingLabel(count: number): string {
  return count === 1 ? "1 jogo usa esta versão" : `${count} jogos usam esta versão`;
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
    return `${version.folder} precisa de ${required} livres para baixar e extrair, mas só há ${free}. Faltam ${formatSize(
      missingBytes(preflight),
    )}. Libere espaço e verifique de novo — nada foi baixado.`;
  }

  return `Download de ${download}. O Deck exige ${required} livres (há ${free}) e publica a pasta ${version.folder} em runners/wine. Feche o Lutris e encerre qualquer jogo antes de confirmar.`;
}

function removeMessage(version: WineVersionInfo): string {
  const parts: string[] = [];

  if (version.health === "incomplete") {
    parts.push(
      `A pasta ${version.folder} está incompleta (sem bin/wine, dist/bin/wine ou files/bin/wine). Remover limpa o que sobrou.`,
    );
  } else {
    parts.push(
      `A pasta ${version.folder} vai para a lixeira do sistema. O Deck nunca apaga em definitivo.`,
    );
  }

  const used = version.usedBy ?? [];
  if (used.length > 0) {
    parts.push(
      `Jogos que usam esta versão: ${used
        .map((game) => game.name)
        .join(", ")}. Eles vão precisar de outra versão no Lutris.`,
    );
  } else {
    parts.push("Nenhum jogo aponta explicitamente para esta versão.");
  }

  if (version.recommended) {
    parts.push(
      "Esta é a versão recomendada pelo Lutris: novos jogos podem escolhê-la e ela deixa de aparecer até ser instalada de novo.",
    );
  }

  return parts.join(" ");
}

export function RunnersScreen({
  onBack,
  onToast,
  lutrisRunning,
  gameRunning,
}: {
  onBack: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  lutrisRunning: boolean;
  gameRunning: boolean;
}) {
  const [list, setList] = useState<RunnerList | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState("");

  const [progress, setProgress] = useState<RunnerProgress | null>(null);
  const [cancelBusy, setCancelBusy] = useState(false);

  const [preflightBusy, setPreflightBusy] = useState<string | null>(null);
  const [spaceWarning, setSpaceWarning] = useState<Record<string, Preflight>>(
    {},
  );
  const [installTarget, setInstallTarget] = useState<InstallTarget | null>(null);
  const [installing, setInstalling] = useState(false);
  const [removeTarget, setRemoveTarget] = useState<WineVersionInfo | null>(null);
  const [removing, setRemoving] = useState(false);
  const shownDone = useRef(0);

  const demoUnavailable = useCallback(
    (action: string) => {
      onToast({
        tone: "info",
        title: "Indisponível na demonstração",
        detail: `${action} só funciona na janela nativa “Lutris Deck”.`,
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
          detail: done.message || "A versão já está disponível no Lutris.",
        });
      } else if (done.status === "cancelled") {
        onToast({
          tone: "info",
          title: "Instalação cancelada",
          detail: done.message || "Nada foi publicado.",
        });
      } else {
        onToast({
          tone: "danger",
          title: "A instalação falhou",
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
        demoUnavailable("Instalar versões de Wine");
        return;
      }
      if (installBlocked) return;
      if (!version.url) {
        onToast({
          tone: "info",
          title: "Sem link de download",
          detail: "O lutris.net não publicou um endereço para esta versão.",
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
          title: "Não foi possível checar o espaço",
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
      demoUnavailable("Instalar versões de Wine");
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
          message: "Preparando a instalação…",
        },
      );
      onToast({
        tone: "info",
        title: "Instalação iniciada",
        detail: target.version.folder,
      });
    } catch (error) {
      onToast({
        tone: "danger",
        title: "Não foi possível iniciar a instalação",
        detail: errorText(error),
      });
    } finally {
      setInstalling(false);
    }
  }, [demoUnavailable, installTarget, onToast]);

  const cancelInstall = useCallback(async () => {
    if (isDemo) {
      demoUnavailable("Cancelar downloads");
      return;
    }
    setCancelBusy(true);
    try {
      await api.cancelRunnerInstall();
      onToast({
        tone: "info",
        title: "Cancelamento pedido",
        detail: "A instalação para no próximo ponto de checagem e limpa os temporários.",
      });
    } catch (error) {
      onToast({
        tone: "danger",
        title: "Não foi possível cancelar",
        detail: errorText(error),
      });
      setCancelBusy(false);
    }
  }, [demoUnavailable, onToast]);

  const startRemove = useCallback(
    (version: WineVersionInfo) => {
      if (isDemo) {
        demoUnavailable("Remover versões");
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
      demoUnavailable("Remover versões");
      return;
    }
    setRemoving(true);
    try {
      await api.removeWineVersion(target.folder);
      setRemoveTarget(null);
      onToast({
        tone: "success",
        title: `${target.folder} removida`,
        detail: "A pasta foi para a lixeira do sistema.",
      });
      void load();
    } catch (error) {
      const code = (error as { code?: string } | null)?.code;
      onToast({
        tone: "danger",
        title:
          code === "runner_trash_failed"
            ? "A lixeira não aceitou a remoção"
            : "Não foi possível remover",
        detail:
          code === "runner_trash_failed"
            ? `${errorText(error)} Nada foi apagado.`
            : errorText(error),
      });
    } finally {
      setRemoving(false);
    }
  }, [demoUnavailable, load, onToast, removeTarget]);

  const openLutris = useCallback(async () => {
    if (isDemo) {
      demoUnavailable("Abrir o Lutris");
      return;
    }
    try {
      await api.openInLutris();
    } catch (error) {
      onToast({
        tone: "danger",
        title: "Não foi possível abrir o Lutris",
        detail: errorText(error),
      });
    }
  }, [demoUnavailable, onToast]);

  const progressPercent = progress ? percentOf(progress) : 0;

  return (
    <section className="screen runners" aria-label="Runners" data-scroll-root>
      <header className="runners__head">
        <button
          type="button"
          className="btn btn--ghost btn--sm"
          data-focusable
          onClick={onBack}
        >
          <ArrowLeft size={16} aria-hidden="true" /> Voltar
        </button>
        <div className="runners__title">
          <h1>Runners</h1>
          <p>
            Baixe versões do Wine/Proton, veja o espaço em disco e remova para a
            lixeira sem apagar nada em definitivo.
          </p>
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
            {loading ? "Consultando…" : "Recarregar"}
          </button>
        </div>
      </header>

      {isDemo && (
        <p className="runners__note">
          <AlertTriangle size={15} aria-hidden="true" />
          <span>
            Modo demonstração: versões, tamanhos e jogos são inventados. Nenhuma
            ação toca no disco do Lutris.
          </span>
        </p>
      )}

      {lutrisRunning && (
        <p className="runners__warning">
          O Lutris está aberto. Fechar o Lutris libera instalar e remover: ele
          lista as pastas temporárias como se fossem versões.
        </p>
      )}

      {gameRunning && (
        <p className="runners__warning">
          Há um jogo rodando. Instalar e remover ficam bloqueados até o jogo
          encerrar.
        </p>
      )}

      {list?.apiError && (
        <p className="runners__warning">
          Não foi possível consultar o lutris.net: {list.apiError}. A lista
          local continua abaixo.{" "}
          <button
            type="button"
            className="link"
            data-focusable
            onClick={() => void load()}
          >
            Tentar de novo
          </button>
        </p>
      )}

      {progress && (
        <section
          className="runners__progress"
          aria-live="polite"
          aria-label="Progresso da instalação"
        >
          <div className="runners__progress-head">
            <strong>{progress.folder}</strong>
            <span>{PHASE_LABEL[progress.phase] ?? progress.phase}</span>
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
                ? `${formatSize(progress.downloaded)} de ${formatSize(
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
              {cancelBusy ? "Cancelando…" : "Cancelar"}
            </button>
            {progress.phase === "verifying" && (
              <span className="runners__progress-hint">
                A verificação final é rápida; o cancelamento fica desabilitado
                agora.
              </span>
            )}
          </div>
        </section>
      )}

      {loading && !list && !loadError && (
        <p className="runners__status">
          <Loader2 size={16} className="runners__spin" aria-hidden="true" />
          Consultando o lutris.net e as versões instaladas…
        </p>
      )}

      {loadError && !list && (
        <div className="state state--inline" role="alert">
          <div className="state__icon state__icon--danger">
            <AlertTriangle size={28} aria-hidden="true" />
          </div>
          <h2>Não foi possível listar os runners</h2>
          <p>{loadError}</p>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            onClick={() => void load()}
          >
            Tentar de novo
          </button>
        </div>
      )}

      {list && (
        <>
          <section className="runners__section" aria-label="Wine e Proton">
            <div className="runners__section-head">
              <h2>Wine / Proton</h2>
              <p>
                A recomendada segue a regra do Lutris. Instalar exige o Lutris
                fechado; a pasta publicada usa o mesmo nome que o Lutris grava.
              </p>
            </div>

            {unspecified.length > 0 && (
              <p className="runners__note">
                <AlertTriangle size={15} aria-hidden="true" />
                <span>
                  <strong>
                    {unspecified.length === 1
                      ? "1 jogo usa o padrão do Lutris"
                      : `${unspecified.length} jogos usam o padrão do Lutris`}
                  </strong>{" "}
                  — {unspecified.map((game) => game.name).join(", ")}. Esses
                  jogos não são atribuídos a nenhum cartão.
                </span>
              </p>
            )}

            {versions.length === 0 ? (
              <p className="runners__empty">
                Nenhuma versão de Wine foi encontrada — nem na API, nem em
                runners/wine.
              </p>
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
                            <span className="runners-badge runners-badge--recommended">
                              recomendada
                            </span>
                          )}
                          {complete && (
                            <span className="runners-badge runners-badge--installed">
                              instalada
                            </span>
                          )}
                          {incomplete && (
                            <span className="runners-badge runners-badge--incomplete">
                              incompleta
                            </span>
                          )}
                        </div>
                        <p className="runners-card__meta">
                          {present
                            ? `${formatSize(version.sizeBytes)} em disco`
                            : "Não instalada"}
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
                              Espaço insuficiente: precisa de{" "}
                              {formatSize(warning.requiredBytes)}, livre{" "}
                              {formatSize(warning.freeBytes)} (faltam{" "}
                              {formatSize(missingBytes(warning))}).
                            </span>
                            <button
                              type="button"
                              className="link"
                              data-focusable
                              disabled={busy}
                              onClick={() => void startInstall(version)}
                            >
                              Verificar de novo
                            </button>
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
                            {incomplete ? "Limpar" : "Remover"}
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
                              ? "Checando…"
                              : version.url
                                ? "Instalar"
                                : "Sem link"}
                          </button>
                        )}
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </section>

          <section className="runners__section" aria-label="Outros runners">
            <div className="runners__section-head">
              <h2>Outros runners</h2>
              <p>
                PCSX2, PPSSPP, RPCS3 e ShadPS4 são gerenciados pelo próprio
                Lutris. Aqui o Deck só mostra o que existe e abre a porta.
              </p>
            </div>
            {others.length === 0 ? (
              <p className="runners__empty">
                Nenhum runner extra encontrado em runners/.
              </p>
            ) : (
              <div className="runners__others">
                {others.map((runner) => (
                  <div key={runner.key} className="runners__other">
                    <div className="runners__other-text">
                      <strong>{runner.label}</strong>
                      <small>
                        {runner.installed ? "Instalado" : "Não instalado"}
                      </small>
                    </div>
                    <button
                      type="button"
                      className="btn btn--ghost btn--sm"
                      data-focusable
                      onClick={() => void openLutris()}
                    >
                      <ExternalLink size={15} aria-hidden="true" />
                      Abrir no Lutris
                    </button>
                  </div>
                ))}
              </div>
            )}
          </section>
        </>
      )}

      {installTarget && (
        <ConfirmModal
          title={
            installTarget.preflight.ok
              ? `Instalar ${installTarget.version.version}?`
              : "Espaço insuficiente"
          }
          message={installMessage(installTarget)}
          confirmLabel={
            installTarget.preflight.ok ? "Baixar e instalar" : "Fechar"
          }
          cancelLabel={installTarget.preflight.ok ? "Cancelar" : "Voltar"}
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
              ? "Limpar pasta incompleta?"
              : `Remover ${removeTarget.version}?`
          }
          message={removeMessage(removeTarget)}
          confirmLabel={
            removeTarget.health === "incomplete"
              ? "Mover para a lixeira"
              : "Remover"
          }
          cancelLabel="Cancelar"
          tone="danger"
          busy={removing}
          onConfirm={() => void confirmRemove()}
          onCancel={() => setRemoveTarget(null)}
        />
      )}
    </section>
  );
}
