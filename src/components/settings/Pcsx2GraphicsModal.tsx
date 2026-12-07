import { useCallback, useEffect, useState } from "react";
import { api } from "../../lib/api";
import { errorText } from "../../lib/errors";
import { t } from "../../lib/i18n";
import type { Pcsx2Graphics, ToastMessage } from "../../lib/types";

const SCALES = [1, 2, 3, 4, 5, 6];

export function Pcsx2GraphicsModal({
  open,
  onClose,
  onToast,
}: {
  open: boolean;
  onClose: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
  const [graphics, setGraphics] = useState<Pcsx2Graphics | null>(null);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    let disposed = false;
    setLoading(true);
    setGraphics(null);
    api
      .pcsx2Graphics()
      .then((loaded) => {
        if (!disposed) setGraphics(loaded);
      })
      .catch((error) => {
        if (disposed) return;
        onToast({
          tone: "danger",
          title: t("Não foi possível ler os gráficos do PCSX2"),
          detail: errorText(error),
        });
        onClose();
      })
      .finally(() => {
        if (!disposed) setLoading(false);
      });
    return () => {
      disposed = true;
    };
    // O modal recarrega só ao abrir; callbacks são estáveis o bastante.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const save = useCallback(async () => {
    if (!graphics) return;
    setSaving(true);
    try {
      const saved = await api.savePcsx2Graphics(graphics.upscaleMultiplier);
      setGraphics(saved);
      onToast({
        tone: "success",
        title: t("Gráficos do PCSX2 salvos"),
        detail: t("Reinicie o PCSX2 para ver a mudança."),
      });
      onClose();
    } catch (error) {
      onToast({
        tone: "danger",
        title: t("Não foi possível salvar os gráficos do PCSX2"),
        detail: errorText(error),
      });
    } finally {
      setSaving(false);
    }
  }, [graphics, onClose, onToast]);

  if (!open) return null;

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={t("Gráficos do PCSX2")}
    >
      <div
        className="modal-overlay__scrim"
        onClick={saving ? undefined : onClose}
        aria-hidden="true"
      />
      <div className="modal-panel pcsx2-graphics">
        <header className="modal-head">
          <h2 className="modal-title">{t("Gráficos do PCSX2")}</h2>
          <p className="modal-message">{t("Resolução interna (upscaling)")}</p>
        </header>

        {loading && <p className="modal-hint">{t("Carregando gráficos…")}</p>}

        {!loading && graphics && (
          <>
            {graphics.running && (
              <p className="notice notice--warning" role="status">
                {t("Feche o PCSX2 para alterar os gráficos.")}
              </p>
            )}
            <div
              className="pcsx2-scale"
              role="group"
              aria-label={t("Resolução interna (upscaling)")}
            >
              {SCALES.map((scale) => (
                <button
                  key={scale}
                  type="button"
                  className={`chip chip--button ${
                    graphics.upscaleMultiplier === scale ? "chip--active" : ""
                  }`}
                  data-focusable
                  aria-pressed={graphics.upscaleMultiplier === scale}
                  onClick={() => setGraphics({ ...graphics, upscaleMultiplier: scale })}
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
            <code className="modal-path">
              {t("Arquivo: {path}", { path: graphics.path })}
            </code>
          </>
        )}

        {!loading && !graphics && (
          <p className="modal-hint">{t("Não foi possível ler os gráficos do PCSX2")}</p>
        )}

        <div className="modal-actions">
          <button
            type="button"
            className="btn"
            data-focusable
            data-modal-close
            disabled={saving}
            onClick={onClose}
          >
            {t("Cancelar")}
          </button>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            disabled={!graphics || graphics.running || saving || loading}
            onClick={() => void save()}
          >
            {saving ? t("Salvando…") : t("Aplicar upscaling")}
          </button>
        </div>
      </div>
    </div>
  );
}
