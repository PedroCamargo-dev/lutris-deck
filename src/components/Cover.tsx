import { useEffect, useState } from "react";
import { api, art } from "../lib/api";

/**
 * Capa do jogo.
 *
 * O `asset://` do Tauri é rápido, mas no WebKitGTK ele pode recusar caminhos
 * com cache/escopo e falhar silenciosamente. Por isso a leitura via IPC
 * (`read_image`, que devolve um data URL) é o caminho principal: é o mesmo
 * arquivo que o backend já validou como capa/banner. O `asset://` fica como
 * reserva e o monograma como último recurso.
 *
 * Cache em memória por caminho+versão evita re-codificar a mesma imagem a cada
 * montagem da grade.
 */
const cache = new Map<string, string>();

export function Cover({
  path,
  version = 0,
  className,
  alt = "",
  eager = false,
}: {
  path: string | null | undefined;
  version?: number;
  className?: string;
  alt?: string;
  eager?: boolean;
}) {
  const key = path ? `${path}#${version}` : null;
  const [src, setSrc] = useState<string | null>(key ? (cache.get(key) ?? null) : null);

  useEffect(() => {
    if (!path || !key) {
      setSrc(null);
      return;
    }

    const cached = cache.get(key);
    if (cached) {
      setSrc(cached);
      return;
    }

    let cancelled = false;
    setSrc(null);

    const load = async () => {
      try {
        const dataUrl = await api.readImage(path);
        if (cancelled) return;
        cache.set(key, dataUrl);
        setSrc(dataUrl);
        return;
      } catch {
        // Sem IPC (demonstração ou fora do escopo): tenta o protocolo asset.
      }

      const asset = art(path, version);
      if (cancelled || !asset) return;
      // Só marca como carregada quando o WebKit decodificar de fato.
      const probe = new Image();
      probe.onload = () => {
        if (cancelled) return;
        cache.set(key, asset);
        setSrc(asset);
      };
      probe.onerror = () => {
        if (!cancelled) setSrc(null);
      };
      probe.src = asset;
    };

    void load();
    return () => {
      cancelled = true;
    };
  }, [path, key, version]);

  if (!path) return null;

  return (
    <img
      src={src ?? undefined}
      alt={alt}
      className={className}
      loading={eager ? "eager" : "lazy"}
      draggable={false}
      onError={() => setSrc(null)}
    />
  );
}
