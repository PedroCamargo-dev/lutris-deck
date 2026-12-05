# Marco 4 — Adicionar jogos: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implementar a tela **Adicionar jogos** com os cinco fluxos do Lutris, escrevendo no `pga.db` apenas via módulos do Lutris, com backup e rollback.

**Architecture:** Um módulo `acquisition` no core expõe busca na API, execução de instaladores via CLI, add local e importação de ROMs. Add local/ROM chamam helpers Python embutidos (`include_str!`) que usam os módulos do Lutris; o Rust faz backup/restore do `pga.db` e valida Lutris fechado. O Tauri expõe IPC tipado; o React ganha a rota `add` com o hub e subviews.

**Tech Stack:** Rust 2024, Tauri 2, rusqlite (leitura/backup), ureq, Python 3 do Lutris, React 19/TS, Vite.

**Spec:** `docs/superpowers/specs/2026-12-05-marco-4-aquisicao-de-jogos-design.md`

## Global Constraints

- `pga.db` só é escrito em `add_local_game` e `import_roms`, via Python do Lutris, com Lutris fechado, backup `0600` e rollback.
- Toda operação de escrita chama `lutris_running()` antes de tocar no banco.
- O helper Python recebe JSON e imprime **somente JSON** no stdout; logs vão para stderr.
- `XDG_DATA_HOME`/`XDG_CONFIG_HOME` são derivados de `LutrisPaths` para o helper usar o banco certo.
- Instaladores interativos nunca são reimplementados: site → `lutris:install/<slug>`, Windows/YAML → `lutris -i`.
- Nenhum arquivo de jogo é apagado; ROMs são apenas referenciadas.
- UI pt-BR, tema escuro, controller-first, alvos ≥44 px; sem Vitest.
- Gate: `cargo test` (core + src-tauri), `cargo build`, `pnpm build`, smoke nativo com Lutris fechado.

## Review Focus

1. Backup/rollback do `pga.db` quando o helper falha ou devolve JSON inválido.
2. Add local com Lutris aberto: recusa antes de qualquer escrita.
3. Slug duplicado: erro claro, sem segundo jogo.
4. Importação de ROM com arquivo não reconhecido: retorna erro por arquivo, não derruba o lote.
5. Instalador externo que sai imediatamente/abre outra instância: o Deck não trava e atualiza a biblioteca ao voltar.

---

## Task 1: Add local nativo (core + helper Python)

**Files:**
- Create: `crates/lutris-core/src/acquisition.rs`
- Create: `crates/lutris-core/src/add_game.py`
- Modify: `crates/lutris-core/src/lib.rs`
- Test: `crates/lutris-core/tests/acquisition.rs`

**Interfaces:**
- `pub struct NewGameInput { name: String, runner: String, executable: String, directory: String, args: Option<String>, prefix: Option<String>, year: Option<i64> }`
- `pub fn add_local_game(paths: &LutrisPaths, input: &NewGameInput) -> Result<Game>`
- `pub(crate) fn add_local_game_with(paths, input, helper: impl FnOnce(&NewGameInput) -> Result<()>) -> Result<()>` (backup/guard/rollback testável)
- Helper Python output: `{"id": i64, "slug": String, "configpath": String}`
- `LutrisPaths::xdg_env()` novo helper privado? Use `paths.data_dir.parent()` e `paths.config_dir`.

- [ ] **Step 1: Write failing tests**
  - helper fake de sucesso: `add_local_game_with` cria backup `pga.db-*` `0600` e chama o helper uma vez.
  - helper fake de erro: restaura o `pga.db` original, remove YAML `<slug>-*.yml`, devolve erro.
  - `LutrisPaths` com `data_dir`/`config_dir` temporários.

- [ ] **Step 2: Run and see RED**
  `cargo test --manifest-path crates/lutris-core/Cargo.toml --test acquisition`

- [ ] **Step 3: Implement**
  - `NewGameInput` com validação: nome/slug, runner `wine`/`linux`, executable existe, directory existe; prefix só wine.
  - `add_local_game`:
    1. `lutris_running()` → `LutrisRunningConfig`.
    2. Backup do `pga.db` em `deck_data_dir/backups/pga.db-<timestamp>` (0600, fsync, dir fsync).
    3. `python3 -I -c ADD_GAME_PY <json>` com env `XDG_DATA_HOME`/`XDG_CONFIG_HOME`; stdout JSON; timeout 30s.
    4. Em erro/JSON inválido: restore backup, remover `games/<slug>-*.yml`, devolver erro.
    5. Devolver `Library::open(paths)?.game(id)`.
  - `add_game.py`: `Game` + `LutrisConfig(level="game")`, slug único, `write_game_config`/`game.save()`, print JSON. Criar `game` section e `wine.prefix` quando wine.

- [ ] **Step 4: GREEN + build**
  - `cargo test ... --test acquisition`
  - `cargo test --manifest-path crates/lutris-core/Cargo.toml --lib`

- [ ] **Step 5: Commit**
  `feat(core): add local games through Lutris with backup`

## Task 2: Busca no Lutris e comandos de instalação

**Files:**
- Modify: `crates/lutris-core/src/acquisition.rs`
- Modify: `crates/lutris-core/src/cli.rs` (se necessário)
- Test: `crates/lutris-core/tests/acquisition.rs`

**Interfaces:**
- `pub struct LutrisSearchResult { name, slug, year: Option<i64>, platforms: Vec<String>, cover_url: Option<String> }`
- `pub fn search_lutris(query: &str) -> Result<Vec<LutrisSearchResult>>` (GET `/api/games?search=`)
- `pub fn install_lutris_game(paths: &LutrisPaths, slug: &str) -> Result<()>` → `lutris lutris:install/<slug>`
- `pub fn install_script(paths: &LutrisPaths, path: &Path) -> Result<()>` → `lutris -i <path>`
- `pub fn install_windows_exe(paths: &LutrisPaths, name, slug, preset, locale, temp_dir) -> Result<PathBuf>` → gera YAML e chama `-i`.

- [ ] **Step 1: Tests**
  - parse de JSON de busca com resultado vazio/2 itens.
  - geração do YAML de Windows contém `setupfile`, `wineexec`, preset.
  - validação de extensão YAML.
  - comandos não são executados nos testes (helper de spawn fake).

- [ ] **Step 2: RED; implement; GREEN; commit**
  `feat(core): search Lutris and launch installers`

## Task 3: Importação de ROMs

**Files:**
- Create: `crates/lutris-core/src/rom_import.py`
- Modify: `crates/lutris-core/src/acquisition.rs`
- Test: `crates/lutris-core/tests/acquisition.rs`

**Interfaces:**
- `pub struct RomImportResult { file: String, name: Option<String>, platform: Option<String>, id: Option<i64>, error: Option<String> }`
- `pub fn import_roms(paths, directory) -> Result<Vec<RomImportResult>>`
- Helper Python: hash MD5, `search_tosec_by_md5`, `DEFAULT_INSTALLERS`, `write_game_config`, `add_game`; imprime JSON array.

- [ ] **Step 1: Test helper contract** com `rom_import.py` fake retornando JSON; rollback em erro total.
- [ ] **Step 2: Implement; test; commit**
  `feat(core): import ROMs through Lutris`

## Task 4: IPC e contrato frontend

**Files:**
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/demo.ts`, `src/lib/errors.ts` se necessário.

**Interfaces:**
- Commands: `search_lutris_games(query)`, `install_lutris_game(slug)`, `install_script(path)`, `install_windows_exe(input)`, `add_local_game(input)`, `import_roms(directory)`, `open_add_games()` fallback.
- TS types mirroring the Rust structs, camelCase; demo fixtures.
- `api.*` methods with `isDemo` (demo returns empty/example, never writes).
- `add_local_game` returns `Game`; refresh via `api.games()`.

- [ ] Steps: types → api/demo → `pnpm build` → commit.
  `feat: expose game acquisition IPC`

## Task 5: UI hub + local add

**Files:**
- Create: `src/screens/AddGames.tsx`
- Create: `src/components/add/AddGameRow.tsx`
- Create: `src/components/add/LocalGameForm.tsx`
- Modify: `src/App.tsx`, `src/screens/Library.tsx`, `src/styles/app.css`, `src/lib/types.ts` (`Route`).

**Interfaces:**
- `AddGamesScreen({ onBack, onToast, onLibraryChanged })`
- Hub rows with keys `site`, `windows`, `script`, `roms`, `local`.
- Local form fields; uses `pickPath`; `api.addLocalGame`; success returns to Library and refreshes.
- Route `add`; Library button `data-add-game`.

- [ ] Steps: route/hub → local form → CSS → `pnpm build` → preview → commit.
  `feat(ui): add games hub and local game form`

## Task 6: UI search / Windows / YAML / ROM

**Files:**
- Create: `src/components/add/SiteSearch.tsx`
- Create: `src/components/add/WindowsForm.tsx`
- Create: `src/components/add/ScriptForm.tsx`
- Create: `src/components/add/RomImport.tsx`
- Modify: `AddGames.tsx`, `App.tsx`, `styles/app.css`.

- [ ] Steps: site search/list → Windows form → YAML picker → ROM picker/results → build/preview → commit.
  `feat(ui): complete add games flows`

## Task 7: Docs, tests and release

**Files:**
- Modify: `docs/PLAN.md`, `README.md`, `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`.

- [ ] Full suite, isolated smoke (copy Lutris data), docs, bump 0.2.0, tag `v0.2.0`.
- [ ] `docs: finish milestone 4`

## Execution Handoff

Plano salvo em `docs/superpowers/plans/2026-12-05-marco-4-aquisicao-de-jogos.md`.
