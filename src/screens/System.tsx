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
          <h1>Sistema</h1>
          <p>O que o Deck encontrou no seu Lutris. Nada aqui é inventado.</p>
        </div>
        <div className="system__actions">
          <button type="button" className="btn btn--ghost" data-focusable onClick={onRefresh}>
            <RefreshCw size={17} aria-hidden="true" /> Recarregar
          </button>
          <button type="button" className="btn btn--ghost" data-focusable onClick={onOpenLutris}>
            <ExternalLink size={17} aria-hidden="true" /> Abrir Lutris
          </button>
        </div>
      </header>

      {!environment && (
        <p className="system__warning">
          O ambiente ainda não foi carregado. Use “Recarregar” para tentar de novo.
        </p>
      )}

      {environment && !environment.dbExists && (
        <p className="system__warning">
          O banco <code>pga.db</code> não existe em <code>{environment.dbPath}</code>.
          Abra o Lutris uma vez para criá-lo.
        </p>
      )}

      {environment?.lutrisRunning && (
        <p className="system__warning">
          O Lutris está aberto. O Deck só lê o banco; configurações e backups
          ficam bloqueados até você fechar o Lutris.
        </p>
      )}

      <div className="system__grid">
        <Section title="Lutris">
          <Fact label="Versão">
            <span className="mono">{version ?? environment?.lutrisVersion ?? "Não verificada"}</span>
            <button type="button" className="link" onClick={onCheckVersion}>
              Verificar
            </button>
          </Fact>
          <Fact label="Binário">
            <span className="mono">{environment?.lutrisBinary ?? "Não encontrado"}</span>
          </Fact>
          <Fact label="Instalação">{environment?.flatpak ? "Flatpak" : "Nativa"}</Fact>
          <Fact label="Biblioteca">
            {environment?.gameCount ?? 0} jogos no banco
          </Fact>
          <Fact label="Runners">
            <button
              type="button"
              className="btn btn--ghost btn--sm"
              data-focusable
              data-open-runners
              onClick={onOpenRunners}
            >
              <Wrench size={15} aria-hidden="true" /> Gerenciar runners
            </button>
          </Fact>
        </Section>

        <Section title="Caminhos">
          <PathFact label="Dados" path={environment?.dataDir} onOpenPath={onOpenPath} />
          <PathFact label="Config" path={environment?.configDir} onOpenPath={onOpenPath} />
          <PathFact label="Banco" path={environment?.dbPath} onOpenPath={onOpenPath} />
          <PathFact label="Jogos (YAML)" path={environment?.gamesDir} onOpenPath={onOpenPath} />
          <PathFact label="Runners" path={environment?.runnersDir} onOpenPath={onOpenPath} />
          <PathFact label="Capas" path={environment?.coverartDir} onOpenPath={onOpenPath} />
          <PathFact label="Banners" path={environment?.bannersDir} onOpenPath={onOpenPath} />
        </Section>

        <Section title="Controle">
          <Fact label="Detectado">
            {environment?.gamepad.connected ? "Sim" : "Não"}
          </Fact>
          <Fact label="Nome">{environment?.gamepad.name ?? "—"}</Fact>
          <Fact label="Família">
            {environment?.gamepad.family ?? (family === "keyboard" ? "Teclado" : family)}
          </Fact>
          {!environment?.gamepad.connected && (
            <p className="system__hint">
              Conecte um controle USB ou Bluetooth. O Deck detecta sozinho. Se
              ele aparecer no sistema mas não aqui, confira a permissão de
              leitura em <code>/dev/input</code> (grupo <code>input</code>).
            </p>
          )}
        </Section>

        <section className="system__section">
          <h2>IGDB (capas)</h2>
          {isDemo && (
            <p className="system__warning">
              Modo demonstração: banco, capas e IGDB são simulados no navegador.
              Use a janela nativa “Lutris Deck” para a biblioteca real.
            </p>
          )}
          <dl className="system__facts">
            <div className="fact">
              <dt>Status</dt>
              <dd>
                {isDemo
                  ? "Demonstração (simulado)"
                  : igdb === null
                    ? "Verificando..."
                    : igdb.configured
                      ? `Configurado (${igdb.source})`
                      : "Não configurado"}
              </dd>
            </div>
          </dl>
          <p className="system__hint">
            Crie um app em <code>dev.twitch.tv/console/apps</code> e cole Client
            ID/Secret. Salvos em <code>~/.config/lutris-deck/igdb.json</code>{" "}
            (0600). Também aceita <code>IGDB_CLIENT_ID</code>/
            <code>IGDB_CLIENT_SECRET</code> no ambiente.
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
              {savingIgdb ? "Salvando..." : "Salvar IGDB"}
            </button>
          </div>
          {igdbError && <p className="system__warning">{igdbError}</p>}
        </section>

        <Section title="Última sessão">
          {lastSession ? (
            <>
              <Fact label="Jogo">{lastSession.gameName}</Fact>
              <Fact label="Duração">{formatDuration(lastSession.durationMs)}</Fact>
              <Fact label="Quando">{formatLastPlayed(lastSession.endedAt)}</Fact>
              <Fact label="Código de saída">
                {lastSession.exitCode == null ? "Sinal" : lastSession.exitCode}
              </Fact>
              {lastSession.logPath && (
                <PathFact label="Log" path={lastSession.logPath} onOpenPath={onOpenPath} />
              )}
            </>
          ) : (
            <p className="system__hint">Nenhuma sessão registrada ainda.</p>
          )}
        </Section>

        <Section title="Decisões do Deck">
          <p className="system__hint">
            Leitura do <code>pga.db</code> em modo somente leitura, lançamento
            pelo script autocontido do Lutris e supervisão do processo real. O
            Deck não grava no banco do Lutris. Sessões ficam em{" "}
            <code>~/.local/share/lutris-deck/sessions.jsonl</code>.
          </p>
          <p className="system__hint">
            O gerenciador de runners baixa versões do Wine/Proton direto do
            lutris.net e remove para a lixeira. Runners não-Wine (PCSX2, PPSSPP,
            RPCS3, ShadPS4) continuam delegados ao Lutris.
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
            aria-label={`Abrir ${label}`}
            onClick={() => onOpenPath(path)}
          >
            <FolderOpen size={15} aria-hidden="true" />
          </button>
        )}
      </dd>
    </div>
  );
}
