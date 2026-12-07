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
 * Cache em memória por caminho+versão com LRU **por bytes**: 1000 capas cheias
 * em base64 passam fácil de centenas de MB, então o orçamento de 48 MB e o
 * limite de 240 entradas mantêm o RSS do WebKit previsível. O `touch` no get
 * renova a entrada usada tanto no inicializador do `useState` quanto no efeito.
 */
const CACHE_BUDGET_BYTES = 48 * 1024 * 1024;
const CACHE_MAX_ENTRIES = 240;

type CacheEntry = { src: string; bytes: number };
const cache = new Map<string, CacheEntry>();
let cacheBytes = 0;

function cacheKey(path: string, version: number): string {
  return `full:${path}#${version}`;
}

function cacheGet(key: string): string | null {
  const entry = cache.get(key);
  if (!entry) return null;
  // Map preserva a ordem de inserção: re-inserir marca como usado recentemente.
  cache.delete(key);
  cache.set(key, entry);
  return entry.src;
}

function cacheSet(key: string, src: string): void {
  const previous = cache.get(key);
  if (previous) {
    cacheBytes -= previous.bytes;
    cache.delete(key);
  }
  const bytes = src.length;
  cache.set(key, { src, bytes });
  cacheBytes += bytes;

  // Evita despejar a entrada recém-adicionada mesmo se ela sozinha passar do
  // orçamento (uma imagem gigante ainda precisa renderizar).
  while (
    cache.size > 1 &&
    (cacheBytes > CACHE_BUDGET_BYTES || cache.size > CACHE_MAX_ENTRIES)
  ) {
    const oldest = cache.keys().next().value;
    if (oldest === undefined) break;
    const entry = cache.get(oldest);
    if (!entry) {
      cache.delete(oldest);
      continue;
    }
    cache.delete(oldest);
    cacheBytes -= entry.bytes;
  }
}

function cacheStats(): {
  bytes: number;
  entries: number;
  budgetBytes: number;
  maxEntries: number;
} {
  return {
    bytes: cacheBytes,
    entries: cache.size,
    budgetBytes: CACHE_BUDGET_BYTES,
    maxEntries: CACHE_MAX_ENTRIES,
  };
}

if (import.meta.env.DEV) {
  (
    window as unknown as {
      __coverCacheStats?: typeof cacheStats;
    }
  ).__coverCacheStats = cacheStats;
}

export function Cover({
  path,
  version = 0,
  className,
  alt = "",
  eager = false,
  onNaturalSize,
}: {
  path: string | null | undefined;
  version?: number;
  className?: string;
  alt?: string;
  eager?: boolean;
  onNaturalSize?: (width: number, height: number) => void;
}) {
  const key = path ? cacheKey(path, version) : null;
  const [src, setSrc] = useState<string | null>(() => (key ? cacheGet(key) : null));

  useEffect(() => {
    if (!path || !key) {
      setSrc(null);
      return;
    }

    const cached = cacheGet(key);
    if (cached) {
      // Não zera o `src` já carregado: re-render não deve piscar a capa.
      setSrc(cached);
      return;
    }

    let cancelled = false;
    setSrc(null);

    const load = async () => {
      try {
        const dataUrl = await api.readImage(path);
        if (cancelled) return;
        cacheSet(key, dataUrl);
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
        cacheSet(key, asset);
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
      onLoad={(event) =>
        onNaturalSize?.(
          event.currentTarget.naturalWidth,
          event.currentTarget.naturalHeight,
        )
      }
      onError={() => setSrc(null)}
    />
  );
}
