import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { isDemo } from "./api";
import type { GameExitedEvent, GameRunningEvent, GamepadMessage } from "./types";

export function useGamepad(handler: (message: GamepadMessage) => void) {
  useEffect(() => {
    if (isDemo) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    listen<GamepadMessage>("gamepad://event", (event) => handler(event.payload))
      .then((dispose) => {
        if (cancelled) dispose();
        else unlisten = dispose;
      })
      .catch(() => {
        /* sem Tauri, o teclado continua funcionando */
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [handler]);
}

export function useGameEvents(
  onRunning: (event: GameRunningEvent) => void,
  onExited: (event: GameExitedEvent) => void,
) {
  useEffect(() => {
    if (isDemo) return;
    let disposed = false;
    const disposers: Array<() => void> = [];

    Promise.all([
      listen<GameRunningEvent>("game://running", (event) => onRunning(event.payload)),
      listen<GameExitedEvent>("game://exited", (event) => onExited(event.payload)),
    ])
      .then((fns) => {
        if (disposed) fns.forEach((fn) => fn());
        else disposers.push(...fns);
      })
      .catch(() => {});

    return () => {
      disposed = true;
      disposers.forEach((fn) => fn());
    };
  }, [onRunning, onExited]);
}

export function useKeyboard(handler: (event: KeyboardEvent) => void) {
  useEffect(() => {
    const listener = (event: KeyboardEvent) => handler(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, [handler]);
}
