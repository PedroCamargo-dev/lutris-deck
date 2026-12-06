import { errorMessageFor } from "./i18n";

/** Texto legível para um erro vindo do IPC ou de uma chamada local. */
export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object") {
    const candidate = error as { message?: unknown; code?: unknown };
    const translated = errorMessageFor(
      typeof candidate.code === "string" ? candidate.code : undefined,
    );
    if (translated) return translated;
    if (typeof candidate.message === "string") return candidate.message;
    try {
      return JSON.stringify(error);
    } catch {
      return String(error);
    }
  }
  return String(error);
}
