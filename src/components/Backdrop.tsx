import { useEffect, useRef, useState } from "react";
import { Cover } from "./Cover";

type Art = { path: string | null; version: number };

/**
 * Fundo dinâmico: a arte do jogo em foco vira a luz da sala.
 * Duas camadas fazem crossfade quando o foco muda. A imagem vem do mesmo
 * `Cover` (IPC/data URL), então funciona no WebKitGTK mesmo quando o
 * protocolo asset:// recusa o caminho.
 */
export function Backdrop({ path, version }: Art) {
  const [current, setCurrent] = useState<Art>({ path, version });
  const [previous, setPrevious] = useState<Art | null>(null);
  const currentRef = useRef<Art>({ path, version });

  useEffect(() => {
    if (path === currentRef.current.path && version === currentRef.current.version) {
      return;
    }
    setPrevious(currentRef.current);
    const next = { path, version };
    setCurrent(next);
    currentRef.current = next;
  }, [path, version]);

  return (
    <div className="backdrop" aria-hidden="true">
      {previous?.path && (
        <div className="backdrop__layer">
          <Cover path={previous.path} version={previous.version} />
        </div>
      )}
      {current.path && (
        <div
          key={`${current.path}#${current.version}`}
          className="backdrop__layer backdrop__layer--in"
        >
          <Cover path={current.path} version={current.version} />
        </div>
      )}
      <div className="backdrop__scrim" />
    </div>
  );
}
