import { forwardRef, useCallback, useImperativeHandle, useState } from "react";
import { SlidersHorizontal } from "lucide-react";
import { SettingsHeader } from "../components/settings/SettingsHeader";
import { SettingsTabs } from "../components/settings/SettingsTabs";
import type { DeckSettings, Game, PhysicalButton, ToastMessage } from "../lib/types";

export type SettingsTab = "system" | "runner" | "deck" | "game";

export interface SettingsHandle {
  requestClose: () => void;
  switchTab: (delta: number) => void;
  isDirty: () => boolean;
}

export interface PhysicalPress {
  button: PhysicalButton;
  seq: number;
}

export const SettingsScreen = forwardRef<
  SettingsHandle,
  {
    game: Game | null;
    onBack: () => void;
    onOpenLutris: () => void;
    onToast: (toast: Omit<ToastMessage, "id">) => void;
    onDeckSettingsChange: (settings: DeckSettings) => void;
    physicalPress: PhysicalPress | null;
    lutrisRunning: boolean;
  }
>(function SettingsScreen({ game, onBack, onOpenLutris }, ref) {
  const [tab, setTab] = useState<SettingsTab>("system");
  const tabs: Array<{ id: SettingsTab; label: string }> = game
    ? [
        { id: "game", label: "Jogo" },
        { id: "runner", label: game.runner ?? "Runner" },
        { id: "system", label: "Sistema" },
      ]
    : [
        { id: "system", label: "Sistema" },
        { id: "runner", label: "Runners" },
        { id: "deck", label: "Deck" },
      ];

  const switchTab = useCallback(
    (delta: number) => {
      setTab((current) => {
        const index = tabs.findIndex((item) => item.id === current);
        return tabs[(index + delta + tabs.length) % tabs.length].id;
      });
      window.setTimeout(() => {
        document
          .querySelector<HTMLElement>(".settings-tab[aria-selected='true']")
          ?.focus();
      }, 0);
    },
    [tabs],
  );

  useImperativeHandle(
    ref,
    () => ({
      requestClose: onBack,
      switchTab,
      isDirty: () => false,
    }),
    [onBack, switchTab],
  );

  return (
    <section className="settings" aria-label="Ajustes">
      <SettingsHeader
        title={game ? `${game.name} · Configuração` : "Ajustes"}
        subtitle={
          game
            ? "As mudanças vão apenas para o arquivo deste jogo."
            : "Sistema, runners e comportamento do Deck."
        }
        onBack={onBack}
        onOpenLutris={onOpenLutris}
      />
      <SettingsTabs tabs={tabs} active={tab} onChange={setTab} />
      <div className="settings__body">
        <p className="settings__placeholder">
          <SlidersHorizontal size={18} aria-hidden="true" />
          As opções deste arquivo aparecem aqui.
        </p>
      </div>
    </section>
  );
});
