/**
 * Avisos sonoros opcionais de navegação (Web Audio).
 *
 * Tudo é tolerante a falha: sem suporte, sem gesto do usuário ou com o áudio
 * desligado, `play` vira no-op. Nenhum caminho escreve em `console`.
 */

export type Sound = "focus" | "confirm" | "back" | "error";

const SOURCES: Record<Sound, string> = {
  focus: "/sounds/focus.wav",
  confirm: "/sounds/confirm.wav",
  back: "/sounds/back.wav",
  error: "/sounds/error.wav",
};

const SOUNDS = Object.keys(SOURCES) as Sound[];

/** O repeat do gamepad é ~110 ms; 40 ms basta para não empilhar o foco. */
const FOCUS_DEDUPE_MS = 40;
/** Os WAVs já saem com ganho baixo; o mestre só nivela o conjunto. */
const MASTER_GAIN = 0.9;

type AudioContextConstructor = typeof AudioContext;

let enabled = false;
let context: AudioContext | null = null;
let master: GainNode | null = null;
const buffers = new Map<Sound, AudioBuffer>();
let loading: Promise<void> | null = null;
let gestureArmed = false;
let lastFocusAt = 0;

function audioContextConstructor(): AudioContextConstructor | null {
  if (typeof window === "undefined") return null;
  const scope = window as Window & {
    webkitAudioContext?: AudioContextConstructor;
  };
  return window.AudioContext ?? scope.webkitAudioContext ?? null;
}

function now(): number {
  return typeof performance !== "undefined" ? performance.now() : Date.now();
}

function ensureContext(): AudioContext | null {
  if (context && context.state !== "closed") return context;

  if (context) {
    // Contexto fechado por fora (política do navegador, por exemplo).
    context = null;
    master = null;
    loading = null;
    buffers.clear();
  }

  const Constructor = audioContextConstructor();
  if (!Constructor) return null;

  try {
    const created = new Constructor();
    const gain = created.createGain();
    gain.gain.value = MASTER_GAIN;
    gain.connect(created.destination);
    context = created;
    master = gain;
    return created;
  } catch {
    return null;
  }
}

async function decodeAll(ctx: AudioContext): Promise<void> {
  await Promise.all(
    SOUNDS.map(async (sound) => {
      if (buffers.has(sound)) return;
      try {
        const response = await fetch(SOURCES[sound]);
        if (!response.ok) return;
        const data = await response.arrayBuffer();
        const decoded = await ctx.decodeAudioData(data);
        if (ctx === context) buffers.set(sound, decoded);
      } catch {
        /* som indisponível: segue sem ele */
      }
    }),
  );
}

function ensureBuffers(ctx: AudioContext): Promise<void> {
  if (SOUNDS.every((sound) => buffers.has(sound))) return Promise.resolve();
  if (loading) return loading;

  const task = decodeAll(ctx).catch(() => {});
  loading = task;
  void task.finally(() => {
    if (loading === task) loading = null;
  });
  return task;
}

function emit(ctx: AudioContext, sound: Sound): void {
  const buffer = buffers.get(sound);
  if (!buffer || !master || ctx.state !== "running") return;
  try {
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(master);
    source.start();
    source.onended = () => {
      try {
        source.disconnect();
      } catch {
        /* já desconectado */
      }
    };
  } catch {
    /* falha de áudio é silenciosa */
  }
}

async function startSound(ctx: AudioContext, sound: Sound): Promise<void> {
  try {
    if (ctx.state !== "running") await ctx.resume();
    if (!enabled || ctx !== context || ctx.state !== "running") return;
    if (!buffers.has(sound)) await ensureBuffers(ctx);
    if (!enabled || ctx !== context) return;
    emit(ctx, sound);
  } catch {
    /* falha de áudio é silenciosa */
  }
}

function armGestures(): void {
  if (gestureArmed || typeof window === "undefined") return;
  gestureArmed = true;
  window.addEventListener("pointerdown", onGesture, {
    capture: true,
    passive: true,
  });
  window.addEventListener("keydown", onGesture, { capture: true });
}

function disarmGestures(): void {
  if (!gestureArmed) return;
  gestureArmed = false;
  if (typeof window === "undefined") return;
  window.removeEventListener("pointerdown", onGesture, { capture: true });
  window.removeEventListener("keydown", onGesture, { capture: true });
}

function onGesture(): void {
  disarmGestures();
  void unlock();
}

function teardown(): void {
  disarmGestures();
  loading = null;
  buffers.clear();
  lastFocusAt = 0;

  const ctx = context;
  context = null;
  master = null;
  if (!ctx) return;
  try {
    void ctx.close().catch(() => {});
  } catch {
    /* contexto já fechado */
  }
}

/** Liga/desliga o módulo. Desligar fecha o contexto e limpa os buffers. */
export function configure({ enabled: next }: { enabled: boolean }): void {
  enabled = next;
  if (!next) {
    teardown();
    return;
  }
  armGestures();
}

/**
 * Prepara o áudio no primeiro gesto (`pointerdown`/`keydown`).
 * Também pode ser chamado direto; é idempotente.
 */
export async function unlock(): Promise<void> {
  if (!enabled) return;
  const ctx = ensureContext();
  if (!ctx) return;
  try {
    if (ctx.state !== "running") await ctx.resume();
  } catch {
    return;
  }
  if (!enabled || ctx !== context) return;
  disarmGestures();
  await ensureBuffers(ctx);
}

/** Toca um aviso. Sem gesto do usuário, a tentativa de `resume()` pode falhar. */
export function play(sound: Sound): void {
  if (!enabled) return;

  const stamp = now();
  if (sound === "focus") {
    if (stamp - lastFocusAt < FOCUS_DEDUPE_MS) return;
    lastFocusAt = stamp;
  }

  const ctx = ensureContext();
  if (!ctx) return;
  void startSound(ctx, sound);
}

/** Botão "Testar som": usa o mesmo caminho de `play`, respeitando o ligado/desligado. */
export function test(): void {
  play("confirm");
}
