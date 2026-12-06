# Marco 4 — Hardening 0.3.1

**Goal:** Fechar as três lacunas de confiança do Marco 4 antes do Marco 5.

**Spec:** `docs/superpowers/specs/2026-12-05-marco-4-runners-design.md`

## Task 1: Resultado persistente e task de remoção invisível

**Files:** `crates/lutris-core/src/runners.rs`, `src-tauri/src/lib.rs`

- `RunnerDone` ganha `finished_at: i64` (Unix ms).
- `RunnerState` ganha `last_done: Mutex<Option<RunnerDone>>`.
- Ao terminar a instalação: guardar `done.clone()` em `last_done` e depois emitir.
- Novo comando `take_runner_done(state) -> Option<RunnerDone>` (take/clear).
- `get_runner_task` só devolve `kind == Install` (remoção não aparece como download cancelável).
- Registrar `take_runner_done`.

## Task 2: UI mostra o resultado ao voltar

**Files:** `src/lib/types.ts`, `src/lib/api.ts`, `src/screens/Runners.tsx`

- `RunnerDone` TS ganha `finishedAt: number`.
- `api.takeRunnerDone()` (demo → null).
- `RunnersScreen`: extrair `handleDone(done)` com toast + reload; usar no listener e no mount via `takeRunnerDone`; deduplicar por `finishedAt`; o listener limpa o resultado com `takeRunnerDone`.
- Demo: lista/toasts coerentes.

## Task 3: Smokes reais isolados

- **Lixeira:** exemplo em `/tmp` com `XDG_DATA_HOME` temporário, versão fake, `remove_wine_version` real; conferir `Trash/files/<folder>` e que a versão saiu do runner dir; apagar o temp.
- **Segundo layout:** instalar `wine-staging` (Kron4ek) em `/tmp`, verificar `Complete`.
- **Cancelamento:** instalar `wine-lutris-4.21` em outro `/tmp`, setar a flag na fase `Extracting`; conferir `is_cancellation`, ausência de `.install-*`/`.download-*` e da pasta final.
- Nada toca `~/.local/share/lutris` real.

## Task 4: 0.3.1 e release

- Versão `0.3.1` em `package.json`, `src-tauri/Cargo.toml`, `tauri.conf.json`.
- Gate completo, README (contagem de testes/limite do feedback) e commit.
- `git tag v0.3.1`, push, CI/Release verdes e assets conferidos.
