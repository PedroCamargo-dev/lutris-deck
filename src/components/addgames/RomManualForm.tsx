import { useEffect, useState } from "react";
import type { ReactElement } from "react";
import { FileSearch, Gamepad2, ListTree, Loader2 } from "lucide-react";
import { api } from "../../lib/api";
import { errorText } from "../../lib/errors";
import { t } from "../../lib/i18n";
import type { Choice, Game, RomPlatform, ToastMessage } from "../../lib/types";
import { ChoiceModal } from "../settings/ChoiceModal";
import { TextPrompt } from "../settings/TextPrompt";

export type RomManualSeed = {
  file: string;
  name: string;
  platform: string | null;
};

type Log = (tone: "info" | "success" | "danger", title: string, detail?: string) => void;

export function RomManualForm({
  seed,
  onToast,
  onLog,
  onCreated,
  onCancel,
}: {
  seed?: RomManualSeed | null;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onLog: Log;
  onCreated: (game: Game) => void;
  onCancel?: () => void;
}): ReactElement {
  const [platforms, setPlatforms] = useState<RomPlatform[]>([]);
  const [file, setFile] = useState(seed?.file ?? "");
  const [name, setName] = useState(seed?.name ?? "");
  const [platform, setPlatform] = useState(seed?.platform ?? "");
  const [nameEdited, setNameEdited] = useState(false);
  const [platformEdited, setPlatformEdited] = useState(false);
  const [busy, setBusy] = useState(false);
  const [namePrompt, setNamePrompt] = useState(false);
  const [platformPicker, setPlatformPicker] = useState(false);

  useEffect(() => {
    api
      .listRomPlatforms()
      .then(setPlatforms)
      .catch((cause) => {
        const detail = errorText(cause);
        onLog("danger", t("Plataformas indisponíveis"), detail);
        onToast({ tone: "danger", title: t("Plataformas indisponíveis"), detail });
      });
  }, [onLog, onToast]);

  const seedFile = seed?.file ?? "";
  const seedName = seed?.name ?? "";
  const seedPlatform = seed?.platform ?? "";

  useEffect(() => {
    setFile(seedFile);
    setName(seedName);
    setPlatform(seedPlatform);
    setNameEdited(false);
    setPlatformEdited(false);
  }, [seedFile, seedName, seedPlatform]);

  const currentPlatform = platforms.find((item) => item.id === platform);

  const pickFile = async () => {
    const path = await api.pickPath(false);
    if (!path) return;
    setFile(path);
    try {
      const inspection = await api.inspectRom(path);
      if (!nameEdited) setName(inspection.name);
      // Se a plataforma veio do seed/sugestão, o novo arquivo manda; se o
      // usuário escolheu manualmente, a escolha dele prevalece.
      if (!platformEdited) setPlatform(inspection.platform ?? "");
    } catch (cause) {
      onLog("danger", t("Não foi possível ler a ROM"), errorText(cause));
    }
  };

  const submit = async () => {
    if (!file || !name.trim() || !platform) {
      onToast({
        tone: "info",
        title: t("Escolha o arquivo, o nome e a plataforma"),
      });
      return;
    }
    setBusy(true);
    try {
      const game = await api.addRomGame({
        file,
        name: name.trim(),
        platform,
      });
      onLog(
        "success",
        t("ROM adicionada"),
        `${game.name} · ${game.platform ?? currentPlatform?.label ?? platform}`,
      );
      onToast({
        tone: "success",
        title: t("{name} adicionada", { name: game.name }),
        detail: t("A biblioteca foi atualizada."),
      });
      onCreated(game);
      setFile("");
      setName("");
      setPlatform("");
      setNameEdited(false);
      setPlatformEdited(false);
    } catch (cause) {
      const detail = errorText(cause);
      onLog("danger", t("Adicionar ROM falhou"), detail);
      onToast({
        tone: "danger",
        title: t("Não foi possível adicionar a ROM"),
        detail,
      });
    } finally {
      setBusy(false);
    }
  };

  const choices: Choice[] = platforms.map((item) => ({
    value: item.id,
    label: `${item.label} · ${item.runner}`,
  }));

  return (
    <div className="addgames__form">
      <p className="addgames__hint">{t("Cadastre a ROM manualmente quando o hash não for reconhecido. O Lutris usa o instalador padrão da plataforma.")}</p>
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        data-rom-first
        onClick={() => void pickFile()}
      >
        <FileSearch size={16} aria-hidden="true" />
        {file || t("Selecionar arquivo da ROM")}
      </button>
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() => setNamePrompt(true)}
      >
        <Gamepad2 size={16} aria-hidden="true" />
        {name || t("Nome do jogo")}
      </button>
      <button
        type="button"
        className="btn btn--ghost"
        data-focusable
        onClick={() => setPlatformPicker(true)}
      >
        <ListTree size={16} aria-hidden="true" />
        {currentPlatform ? `${currentPlatform.label} · ${currentPlatform.runner}` : t("Escolher plataforma")}
      </button>
      <button
        type="button"
        className="btn btn--primary"
        data-focusable
        disabled={busy}
        onClick={() => void submit()}
      >
        {busy ? <Loader2 size={16} aria-hidden="true" /> : null}
        {busy ? t("Adicionando…") : t("Adicionar à biblioteca")}
      </button>
      {onCancel && (
        <button
          type="button"
          className="btn btn--ghost"
          data-focusable
          data-modal-close
          onClick={onCancel}
        >{t("Cancelar")}</button>
      )}

      {namePrompt && (
        <TextPrompt
          title={t("Nome do jogo")}
          value={name}
          onApply={(value) => {
            setName(value);
            setNameEdited(true);
            setNamePrompt(false);
          }}
          onCancel={() => setNamePrompt(false)}
        />
      )}
      {platformPicker && (
        <ChoiceModal
          title={t("Plataforma")}
          choices={choices}
          current={platform}
          onPick={(value) => {
            setPlatform(String(value));
            setPlatformEdited(true);
            setPlatformPicker(false);
          }}
          onClose={() => setPlatformPicker(false)}
        />
      )}
    </div>
  );
}
