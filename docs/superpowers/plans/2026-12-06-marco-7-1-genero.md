# Marco 7.1 — Gênero Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Filtrar a Biblioteca por gênero com cache persistente do lutris.net, sem bloquear a UI e sem escrever no `pga.db`.

**Architecture:** Core Rust baixa `/api/games/<slug>` por jogo, grava um cache atômico em `deck_cache_dir()/genres.json` e decora `Game` em todos os comandos. A UI filtra com `ChoiceModal`, mostra um banner de pendentes e atualiza em background com progresso/cancelamento.

**Tech Stack:** Rust 2024, `ureq 2.12`, Tauri 2, React 19, TypeScript 6.

**Spec:** `docs/superpowers/specs/2026-12-06-marco-7-biblioteca-dados-i18n-design.md` (7.1)

## Global Constraints

- Nenhuma escrita no `pga.db` neste subprojeto; só cache JSON e leitura de rede.
- Cache em `LutrisPaths::deck_cache_dir()/genres.json`, escrita atômica, modo `0600`.
- `https://lutris.net/api/games/<slug>`; 404 = `NotFound`; 429/5xx/timeout/rede = erro não cacheado.
- TTL: sucesso 7 dias; `not_found` 1 dia; cache vencido continua sendo exibido/filtrado até atualizar.
- Uma requisição a cada ~300 ms, cancelável em fatias de ~50 ms; máximo de um refresh por vez.
- `Game.genres` e `Game.genreState` (`known`/`not_found`/`missing`) em Rust e TS.
- Decorar `Game` em **todo** comando que o retorna: `list_games`, `get_home`, `get_game`, `set_cover`, `fetch_igdb_cover`, `add_local_game`, `add_rom_game`.
- UI controller-first, `data-focusable`, sem Vitest; gate `cargo test` core/Tauri + `pnpm build`.
- Versão **0.6.0** ao final do 7.1.
- Implementação nativa nesta sessão (sem subagentes paralelos), para não colidir com a outra sessão.

## Review Focus

1. **Jogo local/ROM com 404:** fica `not_found`/`missing`, a UI mostra “Sem gênero” e o banner não fica eterno.
2. **Cache vencido:** o filtro/gênero continua funcionando; “Atualizar” força a re-busca e o TTL não apaga a seleção.
3. **Gêneros após outras ações:** trocar capa, buscar IGDB, add local e add ROM não podem “apagar” os gêneros do `Game` retornado.
4. **Refresh concorrente/cancelamento:** um por vez, cancelar em <100 ms, sair da Biblioteca e voltar restaura o progresso.
5. **Jogo sem nenhum gênero:** aparece em “Sem gênero”, não entra nos filtros de gênero e não quebra as contagens.

---

## Task 0: Contrato de `Game` e tipos (antes do core)

**Files:**
- Modify: `crates/lutris-core/src/model.rs`, `crates/lutris-core/src/db.rs`
- Modify: `src/lib/types.ts`, `src/lib/demo.ts`, `src/lib/api.ts` (literais de `Game`)
- Modify: todos os `Game { ... }` de testes/fixtures

**Interfaces:**
- Produces: `GenreState` (`known|not_found|missing`), `Game.genres: Vec<String>`, `Game.genreState`, TS equivalentes; `GenreProgress`/`GenreTask` types.

- [ ] **Step 1: Adicionar `GenreState` e campos ao `Game`**

Rust `model.rs`:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GenreState { Known, NotFound, #[default] Missing }
```
`Game` ganha `#[serde(default)] pub genres: Vec<String>` e
`#[serde(default)] pub genre_state: GenreState`. `db.rs` preenche
`Vec::new()`/`Missing`.

- [ ] **Step 2: Atualizar todos os construtores de `Game`**

Rodar `cargo test` e corrigir cada fixture/teste que não compila (adapter,
launch, acquisition, runners, settings).

- [ ] **Step 3: TS**

`types.ts`: `GenreState`, `Game.genres: string[]`, `Game.genreState`; demo
`game()` defaults (`genres: []`, `genreState: "missing"`); literais em
`api.ts` (`demoAddLocalGame`/`demoAddRomGame`) idem.

- [ ] **Step 4: Verificar**

`cargo test --manifest-path crates/lutris-core/Cargo.toml` e
`PATH=... pnpm build` — PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/lutris-core/src/model.rs crates/lutris-core/src/db.rs src/lib/types.ts src/lib/demo.ts src/lib/api.ts
git commit -m "feat: add genre state to game contract"
```

---

## Task 1: Core de gêneros — cache, fetch, decoração e enriquecimento

**Files:**
- Create: `crates/lutris-core/src/genres.rs`
- Modify: `crates/lutris-core/src/lib.rs`
- Test: `crates/lutris-core/tests/genres.rs`

**Interfaces:**
- Consumes: Task 0.
- Produces:
```rust
pub enum GenreFetch { Found(Vec<String>), NotFound }
pub struct GenreEntry { pub genres: Vec<String>, pub fetched_at: i64, pub not_found: bool }
pub struct GenreCache { pub version: u32, pub games: HashMap<String, GenreEntry> }
pub struct GenreProgress { pub done: usize, pub total: usize, pub slug: String }
pub fn load_cache(paths: &LutrisPaths) -> GenreCache;
pub fn save_cache(paths: &LutrisPaths, cache: &GenreCache) -> Result<()>;
pub fn fetch_genre(slug: &str) -> Result<GenreFetch>;
#[doc(hidden)] pub fn parse_genre_body(body: &str) -> Result<GenreFetch>;
pub fn decorate_game(game: &mut Game, cache: &GenreCache);
pub fn decorate_games(games: &mut [Game], cache: &GenreCache);
pub fn genre_counts(games: &[Game]) -> (usize, usize, usize); // com gênero, not_found, missing
pub fn enrich_missing_with<F>(paths, games, only_installed, force, cancel, fetch: F, progress)
    -> Result<usize> where F: Fn(&str) -> Result<GenreFetch>;
```

- [ ] **Step 1: Testes de cache**

`genres.json` ausente → vazio; escrita atômica `0600`; round-trip; entrada
`not_found`; cache de outra versão → vazio.

- [ ] **Step 2: Testes de parsing/404 com fetcher injetado**

`parse_genre_body` com `{genres:[{name}]}` e `{genres:["X"]}` → `Found`;
corpo inválido → `Err`. Em `enrich_missing_with`, um fetcher falso devolve
`NotFound` para 404 e `Err` para 429/500/timeout; `fetch_genre` real usa
`ureq::Error::Status(404, _)` para `NotFound`.

- [ ] **Step 3: Testes de decoração/estado**

`Found([..])` → `Known` + genres; `Found([])` → `Known` sem genres;
`NotFound` → `NotFound`; sem entrada → `Missing`; cache vencido ainda decora
(stale-while-revalidate).

- [ ] **Step 4: Testes de `enrich_missing_with`**

`force=false` pula entradas válidas; `force=true` re-busca; `only_installed`;
cancela em fatias de 50 ms; grava o cache por item; progresso `done/total`.

- [ ] **Step 5: Implementar o core**

`fetch_genre` com `ureq::AgentBuilder::timeout(15s)`; 404 via
`ureq::Error::Status(404, _)`; JSON tolerante; cache path
`paths.deck_cache_dir().join("genres.json")`; atomic temp+rename+sync+`0600`;
sleep de 300 ms fatiado com `cancel`.

- [ ] **Step 6: Rodar**

`cargo test --manifest-path crates/lutris-core/Cargo.toml --test genres` — PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/lutris-core/src/genres.rs crates/lutris-core/src/lib.rs crates/lutris-core/tests/genres.rs
git commit -m "feat: add genre cache and enrichment"
```

---

## Task 2: Tauri — comandos, estado e decoração global

**Files:**
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Task 1.
- Produces: `refresh_genres(app,state,only_installed,force)`,
  `cancel_genre_refresh`, `get_genre_task`; `genre-progress`/`genre-done`;
  todo comando que devolve `Game` decorado.

- [ ] **Step 1: Estado da task**

`GenreStateTask { cancel: Arc<AtomicBool>, last_progress: Option<GenreProgress> }`
em `AppState` (um refresh por vez); guard `Drop` limpa; `get_genre_task`.

- [ ] **Step 2: Refresh em background**

`refresh_genres` com `spawn_blocking`, `genres::enrich_missing_with` (fetcher
real), eventos `genre-progress`/`genre-done` (`Success|Cancelled|Error`), sem
travar o comando; recusa se já houver task.

- [ ] **Step 3: Decorar todo `Game`**

Carregar o cache uma vez por comando e chamar `decorate_games`/`decorate_game`
em: `list_games`, `get_home` (antes de `home_from_games`), `get_game`,
`set_cover`, `fetch_igdb_cover`, `add_local_game`, `add_rom_game`.
Teste: `get_home` com 30 jogos e gêneros após truncate.

- [ ] **Step 4: Registrar comandos e testar**

`cargo test --manifest-path src-tauri/Cargo.toml` — PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/lib.rs
git commit -m "feat: expose genre refresh and decorate games"
```

---

## Task 3: UI — filtro, banner, progresso e GamePage

**Files:**
- Modify: `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/demo.ts`
- Modify: `src/screens/Library.tsx`, `src/screens/GamePage.tsx`
- Modify: `src/lib/format.ts` (gêneros no meta, se necessário)
- Modify: `src/styles/app.css`

**Interfaces:**
- Consumes: Task 0–2.
- Produces: `api.refreshGenres(onlyInstalled, force)`, `api.cancelGenreRefresh()`,
  `api.getGenreTask()`; `Prefs.genre`; banner e progresso.

- [ ] **Step 1: API/demo**

Métodos e stubs de demo: `listRomPlatforms` já existe; adicionar
`refreshGenres` (demo: atualiza gêneros de 2 jogos e retorna),
`cancelGenreRefresh`, `getGenreTask` (demo `null`). Eventos no preview.

- [ ] **Step 2: `Prefs.genre`**

Adicionar `genre: string` ao `Prefs`; `loadPrefs` valida contra a lista de
gêneros conhecidos? (não no load, que não tem a lista) — validar após o merge
em um `useEffect`; resetar para `"all"` se o gênero sumir; incluir no
`resetKey`.

- [ ] **Step 3: Filtro**

Botão **Gênero: <atual>** abre `ChoiceModal` com `Rótulo · N jogos`; opção
“Todos”; filtrar por `game.genres.includes(genre)`; combinar com
instalado/favorito/runner/serviço.

- [ ] **Step 4: Banner e progresso**

Contar `com gênero`, `sem fonte` (`notFound`), `pendentes` (`missing`).
Mostrar banner só se `pendentes > 0`; botões **Atualizar** (`force=true`,
todos), **Só instalados** e **Cancelar**; assinar `genre-progress`/
`genre-done`, restaurar via `getGenreTask`, recarregar após done.

- [ ] **Step 5: `GamePage`**

Mostrar “Gêneros” quando `game.genres.length > 0`; “Sem gênero” caso
contrário; sem quebrar o layout.

- [ ] **Step 6: Demo**

`demoGames` com alguns gêneros e `demoRefreshGenres` para a UI exercitar o
banner/progresso; os filtros funcionam no preview.

- [ ] **Step 7: Build/gate**

`pnpm build`; manual no preview: filtro, banner, atualizar, sem overflow.

- [ ] **Step 8: Commit**

```bash
git add src/lib/types.ts src/lib/api.ts src/lib/demo.ts src/screens/Library.tsx src/screens/GamePage.tsx src/lib/format.ts src/styles/app.css
git commit -m "feat: add genre filter and refresh banner"
```

---

## Task 4: Docs, versão e release 0.6.0

**Files:**
- Modify: `README.md`, `docs/PLAN.md`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.lock`

- [ ] **Step 1: Docs**

README: filtro de gênero, cache/TTL, atualizar/só instalados, “sem gênero”.
PLAN: Marco 7.1 concluído; 7.2/7.3 pendentes.

- [ ] **Step 2: Versão e gate**

`0.6.0`; `cargo test` core/Tauri; `cargo build`; `pnpm build`.

- [ ] **Step 3: Release**

Commit, push, tag `v0.6.0`, CI/Release verdes, assets conferidos.

- [ ] **Step 4: Smoke real**

Abrir a Biblioteca real; conferir 2–3 gêneros, filtro e banner; não escrever
no `pga.db`.
