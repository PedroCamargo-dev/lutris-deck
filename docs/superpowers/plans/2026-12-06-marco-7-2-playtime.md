# Marco 7.2 — Playtime Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Sincronizar o tempo jogado no Deck para `games.playtime` do `pga.db` de forma manual, idempotente, transacional e reversível.

**Architecture:** Um ledger SQLite separado (`playtime-sync.db`) é anexado ao `pga.db` durante um único `BEGIN IMMEDIATE`; cada sessão vira um hash em `applied_sessions`. `preview` e `sync` compartilham `pending_sessions`. Backup via `VACUUM INTO`, restore com `integrity_check`, remoção de `-wal`/`-shm` e um `flock` único para todos os escritores do banco.

**Tech Stack:** Rust 2024, `rusqlite 0.37`, `sha2`, Tauri 2, React 19, TypeScript 6.

**Spec:** `docs/superpowers/specs/2026-12-06-marco-7-biblioteca-dados-i18n-design.md` (7.2)

## Global Constraints

- `pga.db` só é escrito com Lutris **fechado** e nenhum jogo rodando; revalidar no core.
- Sync é sempre **manual**, com prévia e confirmação.
- `games.playtime` está em **horas**: somar `duration_ms / 3_600_000.0`; `lastplayed = max(ended_at)`.
- `db.rs` converte horas → segundos em `Game.playtime_seconds`.
- Recusar `journal_mode=wal` no `pga.db` **ou** no ledger.
- `delta = 0` não abre transação, não cria backup e não altera nada.
- Sessões de jogos removidos são ignoradas com contagem, nunca bloqueiam.
- Backup `0600`; restore valida `integrity_check`, copia para temp, `rename`, remove `-wal`/`-shm`.
- Um `flock` serializa add local/ROM/import e playtime sync.
- Testes nunca tocam o `pga.db` real; smoke em cópia.
- Versão **0.7.0** ao final.

## Review Focus

1. **Unidade:** 3.600.000 ms → +1,0 h no banco e 3600 s na UI; 0,5 h → 1800 s.
2. **Idempotência:** dois syncs seguidos; o segundo devolve zero e não cria backup.
3. **Falha:** erro no meio do UPDATE restaura o backup e o ledger não marca sessões.
4. **Jogo removido:** preview ignora e sync informa `skipped_sessions` sem falhar.
5. **WAL:** recusa com código claro, sem escrever nada.
6. **Concorrência:** add local/ROM e sync não intercalam backup/escrita.

---

## Task 0: Corrigir leitura de playtime (horas → segundos)

**Files:**
- Modify: `crates/lutris-core/src/db.rs`
- Test: `crates/lutris-core/tests/db.rs` (ou fixture existente)

- [ ] **Step 1: Teste que falha**

Fixture com `playtime = 0.5`; esperar `playtime_seconds == 1800.0`.

- [ ] **Step 2: Implementar**

```rust
let playtime_hours: f64 = row.get::<_, Option<f64>>("playtime")?.unwrap_or(0.0);
let playtime_seconds = playtime_hours * 3600.0;
```

- [ ] **Step 3: Rodar** `cargo test --manifest-path crates/lutris-core/Cargo.toml`
- [ ] **Step 4: Commit** `fix: read lutris playtime as hours`

---

## Task 1: Módulo compartilhado `db_write` (lock, backup, restore)

**Files:**
- Create: `crates/lutris-core/src/db_write.rs`
- Modify: `crates/lutris-core/src/lib.rs`, `crates/lutris-core/src/acquisition.rs`
- Test: `crates/lutris-core/tests/db_write.rs`

**Interfaces:**
```rust
pub struct WriteLock { file: File }
impl WriteLock { pub fn acquire(data_dir: &Path) -> Result<Self>; }
pub fn backup_database(db_path: &Path, backup_dir: &Path) -> Result<PathBuf>;
pub fn restore_database(db_path: &Path, backup: &Path) -> Result<()>;
pub fn journal_mode(conn: &Connection) -> Result<String>;
```

- [ ] **Step 1: Testes**

`backup_database` cria um SQLite válido, `0600`, independente do original;
`restore_database` recupera os dados e remove `-wal`/`-shm`; `WriteLock`
bloqueia a segunda aquisição até o drop (usar thread + timeout curto).

- [ ] **Step 2: Implementar**

`backup_database`: abrir `pga.db` read-only, `VACUUM INTO '<backup>'`, `chmod
0600`, fsync. `restore_database`: abrir backup e `PRAGMA integrity_check` =
`ok`; copiar para `<db>.tmp`, fsync, remover `-wal`/`-shm`, `rename`.
`WriteLock`: `flock(LOCK_EX)` em `<data_dir>/pga-write.lock` (`0600`).

- [ ] **Step 3: Migrar `acquisition.rs`**

`with_pga_backup` adquire o lock e usa `db_write::backup_database`/
`restore_database`; remover as versões privadas.

- [ ] **Step 4: Rodar** testes do core.
- [ ] **Step 5: Commit** `refactor: share atomic pga backup and write lock`

---

## Task 2: Core de playtime (`preview`, `sync`)

**Files:**
- Create: `crates/lutris-core/src/playtime.rs`
- Modify: `crates/lutris-core/src/lib.rs`, `crates/lutris-core/src/model.rs`
- Test: `crates/lutris-core/tests/playtime.rs`

**Interfaces:**
```rust
pub struct PlaytimePreview {
    pub game_id: i64, pub name: String,
    pub db_seconds: f64, pub pending_ms: u64,
    pub new_seconds: f64, pub last_ended_at: Option<i64>,
}
pub struct PlaytimeSyncResult {
    pub games: usize, pub sessions: usize,
    pub added_ms: u64, pub skipped_sessions: usize,
}
pub fn pending_sessions(sessions: &Path, ledger: &Path) -> Result<Vec<SessionRecord>>;
pub fn preview(paths: &LutrisPaths, sessions: &Path, ledger: &Path) -> Result<Vec<PlaytimePreview>>;
pub fn sync(paths: &LutrisPaths, sessions: &Path, ledger: &Path,
            backup_dir: &Path, game_running: bool) -> Result<PlaytimeSyncResult>;
```

- [ ] **Step 1: Testes de `pending_sessions`**

Journal sintético; ledger com hash de uma sessão → só a outra é pendente;
sessão duplicada idêntica conta uma vez; linha corrompida é ignorada.

- [ ] **Step 2: Testes de `preview`**

Soma por jogo; `db_seconds = playtime_horas * 3600`; ignora jogo inexistente
(marcado como ignorado, não entra na prévia); `new_seconds = db + pending/1000`.

- [ ] **Step 3: Testes de `sync`**

`3.600.000 ms` → `+1.0` h e `lastplayed` correto; segundo sync = zero e sem
backup novo; `WAL` recusa; Lutris/jogo rodando recusa; jogo removido →
`skipped_sessions=1`; falha injetada restaura backup e não grava
`applied_sessions`.

- [ ] **Step 4: Implementar**

Criar ledger `0600` e `journal_mode=delete`; abrir `pga.db` leitura/escrita;
checar WAL de ambos; `ATTACH DATABASE ?1 AS deck` fora da transação;
`BEGIN IMMEDIATE`; por jogo `UPDATE games SET playtime=COALESCE(playtime,0)+?,
lastplayed=MAX(COALESCE(lastplayed,0),?) WHERE id=?`; upsert em
`playtime_sync`; `INSERT` dos hashes; `COMMIT`; `DETACH`. Hash SHA-256 de
`(game_id, started_at, ended_at, duration_ms, log_path)`.

- [ ] **Step 5: Rodar** testes do core.
- [ ] **Step 6: Commit** `feat: add idempotent playtime sync ledger`

---

## Task 3: Tauri — comandos e `SessionStats`

**Files:**
- Modify: `src-tauri/src/lib.rs`, `crates/lutris-core/src/launch.rs`, `crates/lutris-core/src/model.rs`

**Interfaces:**
- `PlaytimePreview`/`PlaytimeSyncResult` serializados em camelCase.
- `SessionStats { total_ms, count, last, synced_ms, pending_ms }`.
- Comandos `playtime_preview`, `sync_playtime`.

- [ ] **Step 1: `SessionStats` / `session_stats`**

`launch.rs` calcula `synced_ms`/`pending_ms` consultando o ledger; se o ledger
não existir, `synced=0` e `pending=total`.

- [ ] **Step 2: Comandos**

`playtime_preview(state)` e `sync_playtime(state)`; `sync` recebe `game_running`
do estado real do Deck; usam `sessions_path()`, ledger em
`deck_data_dir().join("playtime-sync.db")`, backup em `backups/`.

- [ ] **Step 3: Testes** do `src-tauri` (demo/estado) verdes.
- [ ] **Step 4: Commit** `feat: expose playtime preview and sync`

---

## Task 4: UI — painel, prévia, confirmação e GamePage

**Files:**
- Modify: `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/demo.ts`
- Modify: `src/components/settings/DeckPane.tsx`, `src/screens/Settings.tsx`, `src/App.tsx`
- Modify: `src/components/GamePage.tsx`, `src/styles/app.css`

- [ ] **Step 1: Tipos/demo**

`PlaytimePreview`, `PlaytimeSyncResult`; `SessionStats.syncedMs/pendingMs`;
demo com prévia e sync simulados (delta aplicado aos `playtimeSeconds`).

- [ ] **Step 2: `DeckPane`**

Seção **Tempo jogado** com **Sincronizar tempo do Deck**; desabilitar se
`lutrisRunning`/`gameRunning`; abrir prévia (tabela jogo / no Lutris / do Deck
/ depois); confirmar → sync; toast; recarregar dados.

- [ ] **Step 3: GamePage**

“No Lutris”, “Sessões do Deck”, “Já sincronizado”, “Pendente” sem somar
duplicado.

- [ ] **Step 4: Build e demo** `pnpm build`; fluxo no preview.
- [ ] **Step 5: Commit** `feat: add playtime sync panel`

---

## Task 5: Docs, versão e release 0.7.0

- [ ] README: playtime em horas, sync manual, ledger, backup/rollback.
- [ ] PLAN: 7.2 concluído; 7.3 pendente.
- [ ] Versão `0.7.0`; gate completo.
- [ ] Smoke em **cópia** do `pga.db`: prévia, sync, idempotência e restauração.
- [ ] Commit, push, tag `v0.7.0`, CI/Release verdes, assets conferidos.
