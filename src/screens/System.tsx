import {
  ExternalLink,
  FolderOpen,
  RefreshCw,
  Wrench,
} from "lucide-react";
import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { api, isDemo } from "../lib/api";
import { formatDuration, formatLastPlayed } from "../lib/format";
import { t } from "../lib/i18n";
import type {
  EnvironmentInfo,
  GlyphFamily,
  IgdbStatus,
  SessionRecord,
} from "../lib/types";

export function System({
  environment,
  version,
  lastSession,
  family,
  onRefresh,
  onCheckVersion,
  onOpenLutris,
  onOpenPath,
  onOpenRunners,
}: {
  environment: EnvironmentInfo | null;
  version: string | null;
  lastSession: SessionRecord | null;
  family: GlyphFamily;
  onRefresh: () => void;
  onCheckVersion: () => void;
  onOpenLutris: () => void;
  onOpenPath: (path: string) => void;
  onOpenRunners: () => void;
}) {
  const [igdb, setIgdb] = useState<IgdbStatus | null>(null);
  const [clientId, setClientId] = useState("");
  const [clientSecret, setClientSecret] = useState("");
  const [igdbError, setIgdbError] = useState("");
  const [savingIgdb, setSavingIgdb] = useState(false);

  useEffect(() => {
    api
      .igdbStatus()
      .then(setIgdb)
      .catch(() => setIgdb(null));
  }, []);

  const saveIgdb = async () => {
    setSavingIgdb(true);
    setIgdbError("");
    try {
      const status = await api.saveIgdbCredentials(
        clientId.trim(),
        clientSecret,
      );
      setIgdb(status);
      setClientSecret("");
    } catch (error) {
      const message =
        error && typeof error === "object" && "message" in error
          ? String((error as { message: unknown }).message)
          : String(error);
      setIgdbError(message);
    } finally {
      setSavingIgdb(false);
    }
  };

  return (
    <div className="screen screen--system system" data-scroll-root>
      <header className="system__head">
        <div>
          <h1>{t("Sistema")}</h1>
          <p>{t("O que o Deck encontrou no seu Lutris. Nada aqui é inventado.")}</p>
        </div>
        <div className="system__actions">
          <button type="button" className="btn btn--ghost" data-focusable onClick={onRefresh}>
            <RefreshCw size={17} aria-hidden="true" />{t("Recarregar")}</button>
          <button type="button" className="btn btn--ghost" data-focusable onClick={onOpenLutris}>
            <ExternalLink size={17} aria-hidden="true" />{t("Abrir Lutris")}</button>
        </div>
      </header>

      {!environment && (
        <p className="system__warning">{t("O ambiente ainda não foi carregado. Use “Recarregar” para tentar de novo.")}</p>
      )}

      {environment && !environment.dbExists && (
        <p className="system__warning">
          {t("O banco pga.db não existe em {path}. Abra o Lutris uma vez para criá-lo.", {
            path: environment.dbPath,
          })}
        </p>
      )}

      {environment?.lutrisRunning && (
        <p className="system__warning">{t("O Lutris está aberto. O Deck só lê o banco; configurações e backups ficam bloqueados até você fechar o Lutris.")}</p>
      )}

      <div className="system__grid">
        <Section title={t("Lutris")}>
          <Fact label={t("Versão")}>
            <span className="mono">{version ?? environment?.lutrisVersion ?? t("Não verificada")}</span>
            <button type="button" className="link" onClick={onCheckVersion}>{t("Verificar")}</button>
          </Fact>
          <Fact label={t("Binário")}>
            <span className="mono">{environment?.lutrisBinary ?? t("Não encontrado")}</span>
          </Fact>
          <Fact label={t("Instalação")}>{environment?.flatpak ? "Flatpak" : t("Nativa")}</Fact>
          <Fact label={t("Biblioteca")}>
            {t("{count} jogos no banco", { count: environment?.gameCount ?? 0 })}
          </Fact>
          <Fact label={t("Runners")}>
            <button
              type="button"
              className="btn btn--ghost btn--sm"
              data-focusable
              data-open-runners
              onClick={onOpenRunners}
            >
              <Wrench size={15} aria-hidden="true" />{t("Gerenciar runners")}</button>
          </Fact>
        </Section>

        <Section title={t("Caminhos")}>
          <PathFact label={t("Dados")} path={environment?.dataDir} onOpenPath={onOpenPath} />
          <PathFact label={t("Config")} path={environment?.configDir} onOpenPath={onOpenPath} />
          <PathFact label={t("Banco")} path={environment?.dbPath} onOpenPath={onOpenPath} />
          <PathFact label={t("Jogos (YAML)")} path={environment?.gamesDir} onOpenPath={onOpenPath} />
          <PathFact label={t("Runners")} path={environment?.runnersDir} onOpenPath={onOpenPath} />
          <PathFact label={t("Capas")} path={environment?.coverartDir} onOpenPath={onOpenPath} />
          <PathFact label={t("Banners")} path={environment?.bannersDir} onOpenPath={onOpenPath} />
        </Section>

        <Section title={t("Controle")}>
          <Fact label={t("Detectado")}>
            {environment?.gamepad.connected ? t("Sim") : t("Não")}
          </Fact>
          <Fact label={t("Nome")}>{environment?.gamepad.name ?? "—"}</Fact>
          <Fact label={t("Família")}>
            {environment?.gamepad.family ?? (family === "keyboard" ? t("Teclado") : family)}
          </Fact>
          {!environment?.gamepad.connected && (
            <p className="system__hint">
              {t("Conecte um controle USB ou Bluetooth. O Deck detecta sozinho. Se ele aparecer no sistema mas não aqui, confira a permissão de leitura em /dev/input (grupo input).")}
            </p>
          )}
        </Section>

        <section className="system__section">
          <h2>{t("IGDB (capas)")}</h2>
          {isDemo && (
            <p className="system__warning">{t("Modo demonstração: banco, capas e IGDB são simulados no navegador. Use a janela nativa “Lutris Deck” para a biblioteca real.")}</p>
          )}
          <dl className="system__facts">
            <div className="fact">
              <dt>{t("Status")}</dt>
              <dd>
                {isDemo
                  ? t("Demonstração (simulado)")
                  : igdb === null
                    ? t("Verificando...")
                    : igdb.configured
                      ? t("Configurado ({source})", { source: igdb.source ?? "" })
                      : t("Não configurado")}
              </dd>
            </div>
          </dl>
          <p className="system__hint">
            {t("Crie um app em dev.twitch.tv/console/apps e cole Client ID/Secret. Salvos em ~/.config/lutris-deck/igdb.json (0600). Também aceita IGDB_CLIENT_ID/IGDB_CLIENT_SECRET no ambiente.")}
          </p>
          <div className="igdb-form">
            <input
              data-focusable
              disabled={isDemo}
              value={clientId}
              onChange={(event) => setClientId(event.target.value)}
              placeholder="Client ID"
              autoComplete="off"
              spellCheck={false}
              aria-label="IGDB Client ID"
            />
            <input
              data-focusable
              disabled={isDemo}
              type="password"
              value={clientSecret}
              onChange={(event) => setClientSecret(event.target.value)}
              placeholder="Client Secret"
              autoComplete="off"
              aria-label="IGDB Client Secret"
            />
            <button
              type="button"
              className="btn btn--ghost btn--sm"
              data-focusable
              onClick={saveIgdb}
              disabled={
                isDemo || savingIgdb || !clientId.trim() || !clientSecret.trim()
              }
            >
              {savingIgdb ? t("Salvando...") : t("Salvar IGDB")}
            </button>
          </div>
          {igdbError && <p className="system__warning">{igdbError}</p>}
        </section>

        <Section title={t("Última sessão")}>
          {lastSession ? (
            <>
              <Fact label={t("Jogo")}>{lastSession.gameName}</Fact>
              <Fact label={t("Duração")}>{formatDuration(lastSession.durationMs)}</Fact>
              <Fact label={t("Quando")}>{formatLastPlayed(lastSession.endedAt)}</Fact>
              <Fact label={t("Código de saída")}>
                {lastSession.exitCode == null ? t("Sinal") : lastSession.exitCode}
              </Fact>
              {lastSession.logPath && (
                <PathFact label={t("Log")} path={lastSession.logPath} onOpenPath={onOpenPath} />
              )}
            </>
          ) : (
            <p className="system__hint">{t("Nenhuma sessão registrada ainda.")}</p>
          )}
        </Section>

        <Section title={t("Decisões do Deck")}>
          <p className="system__hint">
            {t("Leitura do pga.db em modo somente leitura, lançamento pelo script autocontido do Lutris e supervisão do processo real. O Deck não grava no banco do Lutris. Sessões ficam em ~/.local/share/lutris-deck/sessions.jsonl.")}
          </p>
          <p className="system__hint">
            {t("O gerenciador de runners baixa versões do Wine/Proton direto do lutris.net e remove para a lixeira. Runners não-Wine (PCSX2, PPSSPP, RPCS3, ShadPS4) continuam delegados ao Lutris.")}
          </p>
        </Section>
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="system__section">
      <h2>{title}</h2>
      <dl className="system__facts">{children}</dl>
    </section>
  );
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="fact">
      <dt>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}

function PathFact({
  label,
  path,
  onOpenPath,
}: {
  label: string;
  path: string | null | undefined;
  onOpenPath: (path: string) => void;
}) {
  return (
    <div className="fact fact--path">
      <dt>{label}</dt>
      <dd>
        <span className="mono">{path ?? "—"}</span>
        {path && (
          <button
            type="button"
            className="link link--icon"
            aria-label={t("Abrir {label}", { label })}
            onClick={() => onOpenPath(path)}
          >
            <FolderOpen size={15} aria-hidden="true" />
          </button>
        )}
      </dd>
    </div>
  );
}
