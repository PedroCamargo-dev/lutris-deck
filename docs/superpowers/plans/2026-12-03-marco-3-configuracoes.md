# Marco 3 — Configurações completas: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Editar `system.yml`, `runners/<runner>.yml` e `games/<config>.yml` pelo Deck com valor efetivo/origem, diff, backup, journal, undo, YAML bruto e bloqueio do Lutris, mais mapeamento de controle.

**Architecture:** O core Rust resolve o alvo, lê as camadas, calcula proveniência e aplica mudanças em um único arquivo com escrita atômica e journal. O catálogo de opções é extraído do Python do Lutris instalado e cacheado. A UI React é um formulário controlado por rascunho por arquivo, com overlays de teclado/escolha/diff/histórico.

**Tech Stack:** Rust 2024, Tauri 2, serde_yaml, serde_json, sha2, Python 3 + Lutris modules, React 19, TypeScript, Vite, Vitest, Lucide.

**Spec:** `docs/superpowers/specs/2026-12-03-marco-3-configuracoes-design.md`

## Global Constraints

- **Nunca** abrir `pga.db` em modo escrita; nenhuma sincronização de playtime neste marco.
- **Nunca** gravar com o Lutris aberto; a checagem é server-side, não só na UI.
- **Uma gravação = um arquivo**: backup + temporário no mesmo diretório + `fsync` + `rename` + `fsync` do diretório + journal + undo.
- Arquivos novos e backups/journal em `0600`; preservar o modo do arquivo existente.
- Preservar `script:`, `name`, `slug`, `year` e chaves desconhecidas do YAML do jogo.
- A UI é pt-BR e navegável por controle; tema claro, i18n e sons ficam no Marco 5.
- Texto/YAML bruto pode exigir teclado; o resto funciona com D-pad/A/B/X/Y.
- O projeto **não é um repositório git**. Cada tarefa termina em checkpoint de testes/build; se virar git, use a mensagem indicada.
- Testes: `cargo test --manifest-path crates/lutris-core/Cargo.toml`, `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `pnpm test`, `pnpm build`.

## Review Focus

- **Ajuste de jogo não pode tocar arquivos globais.** Um teste em Task 4 compara os bytes de `system.yml` e do YAML do runner antes/depois de um save de jogo.
- **`env` mescla por chave; `overrides` substitui o mapa inteiro.** Task 2 testa os dois com o mesmo fixture; o writer de Task 4 repete no arquivo.
- **Hash obsoleto ou Lutris aberto abortam sem escrever.** Task 4 verifica conteúdo, backup e journal ausentes nesses dois casos.
- **Metadados do instalador sobrevivem.** Task 4 grava `game.args` em um YAML com `script`, `name`, `slug` e compara o restante.
- **Padrão de sistema é por runner.** Task 2 e Task 7 usam um mapa de defaults onde o runner inverte o padrão base e verificam o valor efetivo.

---

### Task 1: Alvos de configuração

**Files:**
- Modify: `crates/lutris-core/src/paths.rs`
- Test: `crates/lutris-core/tests/settings.rs` (novo)

**Interfaces:**
- Produces:
  - `LutrisPaths::config_root(&self) -> PathBuf`
  - `LutrisPaths::system_yml_target(&self) -> PathBuf`
  - `LutrisPaths::runner_config_target(&self, runner: &str) -> Option<PathBuf>`
  - `is_valid_runner_slug(runner: &str) -> bool`

- [ ] **Step 1: Write the failing tests**

```rust
use std::path::{Path, PathBuf};
use lutris_core::paths::{is_valid_runner_slug, LutrisPaths};

fn test_paths(root: &Path, config: Option<PathBuf>, system: Option<PathBuf>) -> LutrisPaths {
    LutrisPaths {
        data_dir: root.to_path_buf(),
        config_dir: config,
        db_path: root.join("pga.db"),
        games_dir: Some(root.join("games")),
        runners_dir: Some(root.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: system,
        flatpak: false,
    }
}

#[test]
fn runner_target_resolves_even_when_file_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(dir.path(), None, None);
    assert_eq!(
        paths.runner_config_target("wine"),
        Some(dir.path().join("runners/wine.yml"))
    );
}

#[test]
fn system_target_falls_back_to_config_root() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(dir.path(), None, None);
    assert_eq!(paths.system_yml_target(), dir.path().join("system.yml"));
}

#[test]
fn rejects_invalid_runner_slugs() {
    assert!(is_valid_runner_slug("wine"));
    assert!(is_valid_runner_slug("pcsx2"));
    for bad in ["", "../wine", "Wine", "a/b", "wine yml"] {
        assert!(!is_valid_runner_slug(bad), "{bad} should be invalid");
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: FAIL — methods/functions não existem.

- [ ] **Step 3: Implement the methods**

`config_root()` devolve `config_dir.clone().unwrap_or_else(|| data_dir.clone())`.
`system_yml_target()` devolve o `system_yml` existente ou `config_root().join("system.yml")`.
`runner_config_target` valida o slug com `is_valid_runner_slug` e devolve
`Some(config_root().join("runners").join(format!("{runner}.yml")))` **sem** exigir existência.
`is_valid_runner_slug` aceita `^[a-z0-9_]+$` e rejeita vazio.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (3 testes).

- [ ] **Step 5: Checkpoint**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: todos os testes existentes + 3 novos passam.

---

### Task 2: Tipos, proveniência e `ConfigView`

**Files:**
- Create: `crates/lutris-core/src/settings.rs`
- Modify: `crates/lutris-core/src/lib.rs` (exportar `settings`)
- Modify: `crates/lutris-core/Cargo.toml` (`sha2 = "0.10"`)
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Produces:
  - `ConfigScope`, `Origin`, `Choice`, `OptionDef`, `ConfigEntry`, `ConfigGroup`, `ConfigView`, `ConfigTarget`, `ConfigLevel`, `ConfigLayers`, `ConfigChange`
  - `build_view(target: &ConfigTarget, defs: &[OptionDef], defaults: &BTreeMap<String, Value>, layers: &ConfigLayers, exists: bool, hash: String) -> Result<ConfigView>`
  - `sha256_hex(bytes: &[u8]) -> String`
- Consumes: nada de tarefas anteriores.

- [ ] **Step 1: Write the failing tests**

```rust
fn def(section: &str, option: &str, default: Option<Value>) -> OptionDef {
    OptionDef {
        section: section.into(), option: option.into(),
        kind: "bool".into(), label: option.into(), help: String::new(),
        group: "Geral".into(), default, choices: None,
        advanced: false, dynamic_default: false, dynamic_choices: false,
    }
}

#[test]
fn view_uses_game_over_runner_over_system() {
    // system: gamemode=true, runner: gamemode=false, game: gamemode=true
    // game view => effective true, origin Game, local true, overridden true
    // runner view => effective false, origin Runner
    // system view => effective true, origin System
}

#[test]
fn env_merges_per_key_and_tracks_origin() {
    // system.env {A:1,B:2}, runner.env {B:3}, game.env {C:4}
    // effective {A:1,B:3,C:4}; origins System, Runner, Game
}

#[test]
fn overrides_is_replaced_whole() {
    // runner overrides {x:1,y:2}, game overrides {z:3}
    // effective {z:3}, origin Game; não {x,y,z}
}

#[test]
fn default_and_unset_origins() {
    // def default true + nenhum layer => Default
    // def default None + nenhum layer => Unset
}

#[test]
fn local_override_flag_only_reflects_current_file() {
    // jogo não define; runner define => effective Runner, local None, overridden false
}

#[test]
fn groups_follow_schema_order() {
    // defs [Gráficos/dxvk, Geral/args, Gráficos/esync]
    // groups => ["Gráficos", "Geral"] com 2 e 1 entradas
}

#[test]
fn runner_system_default_overrides_base() {
    // def system.gamemode default true; defaults map {"gamemode": false}
    // sem camadas => effective false, origin Default
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: FAIL — módulo/tipos não existem.

- [ ] **Step 3: Implement the types and `build_view`**

Defina os tipos exatamente como no spec §6.1, com `serde(rename_all = "camelCase")`.
`ConfigTarget` carrega `scope`, `path`, `level`, `runner`, `runner_path`,
`system_path`, `sections`. `ConfigLayers` carrega `local`, `runner`, `system`
como `serde_yaml::Mapping`.

`build_view`:
1. Para cada def, escolha a camada mais alta que define `section.option`:
   - `game` só olha o arquivo local;
   - `<runner>` olha jogo → runner;
   - `system` olha jogo → runner → sistema.
2. `local`/`overridden` olham **somente** o arquivo do nível atual.
3. `env` (section `system`, option `env`): mescle os mapas de baixo para cima,
   guarde `effective_origins` por chave e use o mapa local para `local`.
4. `overrides`: escolha o mapa inteiro da camada mais alta; **não** mescle.
5. Sem valor em camada alguma: use `defaults.get(option).or(def.default)`;
   origem `Default`; senão `Unset`.
6. Agrupe por `def.group` preservando a ordem de primeira aparição.
7. `sha256_hex` usa `sha2::Sha256` + hex manual.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (10 testes: 3 da Task 1 + 7 novos).

- [ ] **Step 5: Checkpoint**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: PASS.

---

### Task 3: Escrita atômica com modo e `fsync` de diretório

**Files:**
- Modify: `crates/lutris-core/src/config.rs`
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Consumes: `atomic_write_with_backup(target, content, backup_dir)`.
- Produces: mesma assinatura, agora preservando modo e sincronizando o diretório.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn write_preserves_existing_mode_and_creates_0600_backup() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system:\n  gamemode: true\n").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
    let backups = dir.path().join("backups");

    let backup = lutris_core::config::atomic_write_with_backup(
        &target, b"system:\n  gamemode: false\n", &backups,
    ).unwrap().unwrap();

    assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o644);
    assert_eq!(std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "system:\n  gamemode: true\n");
}

#[test]
fn new_file_is_created_0600() {
    // target inexistente => modo 0o600, backup None
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings write_`
Expected: FAIL — backup/mode ainda não são 0600.

- [ ] **Step 3: Implement**

Em `atomic_write_with_backup`:
- leia `target.metadata().permissions().mode() & 0o777` antes; use 0o600 se ausente;
- crie o backup com `std::fs::copy` e depois `set_permissions(0o600)`;
- aplique o modo ao temporário antes do `rename`;
- depois do `rename`, abra o diretório pai com `std::fs::File::open` e `sync_all()`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings write_`
Expected: PASS.

- [ ] **Step 5: Checkpoint**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: PASS (testes de capa e YAML existentes continuam).

---

### Task 4: Aplicar mudanças + journal

**Files:**
- Modify: `crates/lutris-core/src/settings.rs`
- Modify: `crates/lutris-core/src/error.rs`
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Consumes: `build_view`, `atomic_write_with_backup`, `sha256_hex`.
- Produces:
  - `ConfigChange { section, key, subkey, value, remove }`
  - `JournalChange { section, key, subkey, before, after, remove }`
  - `JournalEntry { id, at, scope, target_path, kind, changes, backup, created, result_hash, undoes }`
  - `apply_changes(target: &ConfigTarget, changes: &[ConfigChange], expected_hash: &str, journal_path: &Path, backup_dir: &Path, guard: impl FnOnce() -> Result<()>) -> Result<JournalEntry>`
  - `append_journal(path: &Path, entry: &JournalEntry) -> Result<()>`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn game_change_only_touches_game_file() {
    // system.yml e runner.yml com bytes conhecidos
    // aplica game.args no YAML do jogo
    // assert bytes de system/runner idênticos; game contém args
}

#[test]
fn apply_preserves_installer_metadata() {
    // YAML com script, name, slug, year, game.exe
    // aplica game.args
    // assert script/name/slug/year continuam iguais
}

#[test]
fn env_subkey_and_overrides_map_are_written() {
    // system.system.env.A = "1" via subkey
    // runner.overrides = {x: "1"} via mapa inteiro
}

#[test]
fn remove_key_cleans_empty_section() {
    // remove a única chave de game => seção game some, script fica
}

#[test]
fn stale_hash_aborts_without_write_or_backup() {
    // expected_hash errado => Err; bytes iguais; backup_dir vazio; journal ausente
}

#[test]
fn guard_error_aborts_without_write() {
    // guard devolve Err(LutrisRunningConfig) => nada muda
}

#[test]
fn symlink_target_is_refused() {
    // symlink => Err(ConfigSymlink); alvo original intacto
}

#[test]
fn journal_entry_has_backup_result_hash_and_diff() {
    // apply => entry.backup Some, result_hash == sha256 do arquivo, before/after corretos
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings apply_`
Expected: FAIL — `apply_changes` não existe.

- [ ] **Step 3: Implement**

1. `guard()?`; `symlink_metadata(target.path)?.file_type().is_symlink()` → `ConfigSymlink`.
2. Leia bytes (vazio se ausente), compare `sha256_hex` com `expected_hash`
   (arquivo ausente = hash de `b""`); diferente → `ConfigStale`.
3. Parse YAML; raiz precisa ser mapping (`ConfigParse`).
4. Para cada change: `section` precisa estar em `target.sections`; crie/obtenha o
   mapping; se `subkey`, o valor da chave precisa ser mapping (ou ausente) e
   set/remove a subchave; senão set/remove a chave.
5. Remova seções vazias. Serialize com `serde_yaml` e newline final.
6. `atomic_write_with_backup` com `backup_dir`.
7. Monte `JournalEntry` (`id` = timestamp nanos + contador; `scope` =
   `system|runner:<slug>|game:<id>`; `before` = valor local anterior;
   `after` = novo; `created`; `result_hash`).
8. `append_journal` (create/append, 0600).
9. Devolva a entry.

Adicione em `error.rs`: `ConfigStale`, `ConfigSymlink`, `ConfigParse`,
`ConfigLocked`, `ConfigNotFound`, `LutrisRunningConfig` (+ códigos estáveis).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (todos os testes de view + 8 de escrita).

- [ ] **Step 5: Checkpoint**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: PASS.

---

### Task 5: Undo + histórico

**Files:**
- Modify: `crates/lutris-core/src/settings.rs`
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Consumes: `apply_changes`, `append_journal`, `atomic_write_with_backup`.
- Produces:
  - `read_journal(path: &Path, target_path: &str) -> Result<Vec<JournalEntry>>`
  - `undo_last(target: &ConfigTarget, journal_path: &Path, backup_dir: &Path, guard: impl FnOnce() -> Result<()>) -> Result<JournalEntry>`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn undo_restores_previous_bytes() {
    // apply; undo; bytes == antes; journal tem apply + undo
}

#[test]
fn undo_of_created_file_removes_it() {
    // target inexistente; apply cria; undo remove; backup do estado atual existe
}

#[test]
fn undo_refuses_after_external_change() {
    // apply; escreve outro conteúdo; undo => ConfigStale; conteúdo externo intacto
}

#[test]
fn undo_skips_already_undone_entries() {
    // apply1, apply2, undo (apply2); undo de novo desfaz apply1
}

#[test]
fn read_journal_skips_malformed_lines() {
    // linha inválida no meio; devolve as válidas do target
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings undo_`
Expected: FAIL.

- [ ] **Step 3: Implement**

`read_journal` lê linha a linha, ignora inválidas, filtra `target_path`.
`undo_last`:
1. `guard()?`; ache a última entry `kind != "undo"` cujo id não aparece em
   nenhum `undoes`.
2. Hash atual ≠ `entry.result_hash` → `ConfigStale`.
3. Se `entry.created`: backup do estado atual e remova o arquivo.
   Senão: backup do atual e `restore_backup(entry.backup, target)`.
4. Anexe entry `kind: "undo"`, `undoes: Some(entry.id)`, `result_hash` novo,
   `changes: []`, `created: entry.created`.
5. Devolva a entry de undo.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS.

- [ ] **Step 5: Checkpoint**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: PASS.

---

### Task 6: Catálogo dinâmico do Lutris + cache

**Files:**
- Create: `src-tauri/src/schema.py`
- Create: `src-tauri/src/schema.rs`
- Modify: `src-tauri/src/lib.rs` (mod + comandos depois)
- Modify: `src-tauri/Cargo.toml` (`wait-timeout = "0.2"`)
- Test: `src-tauri/src/schema.rs` (`#[cfg(test)]`)

**Interfaces:**
- Produces:
  - `SchemaResponse { lutris_version, generated_at, degraded, reason, system, system_defaults, system_defaults_by_runner, runners }`
  - `RunnerSchema { slug, label, game, runner, error }`
  - `schema_candidates(paths: &LutrisPaths, db_runners: &[String]) -> Vec<String>`
  - `parse_schema_json(json: &str) -> Result<SchemaPayload>`
  - `load_or_extract(paths: &LutrisPaths, db_runners: &[String], force: bool, cache_path: &Path) -> Result<SchemaResponse>`
  - `load_with_extractor(paths, db_runners, force, cache_path, extractor: impl FnOnce(&[String]) -> Result<String>) -> Result<SchemaResponse>`

- [ ] **Step 1: Write the failing tests**

```rust
const FIXTURE: &str = r#"{
  "ok": true, "lutris_version": "0.5.22",
  "system": [{"section":"system","option":"gamemode","kind":"bool","label":"Habilitar o Feral GameMode","help":"","group":"Sistema","default":true,"choices":null,"advanced":false,"dynamicDefault":false,"dynamicChoices":false}],
  "system_defaults": {"gamemode": true},
  "system_defaults_by_runner": {"wine": {"gamemode": false}},
  "runners": [{"slug":"wine","label":"Wine","game":[],"runner":[{"section":"wine","option":"dxvk","kind":"bool","label":"Habilitar DXVK","help":"","group":"Gráficos","default":true,"choices":null,"advanced":false,"dynamicDefault":false,"dynamicChoices":false}],"error":null}]
}"#;

#[test]
fn parses_translated_schema_and_defaults_by_runner() {
    let parsed = parse_schema_json(FIXTURE).unwrap();
    assert_eq!(parsed.system[0].label, "Habilitar o Feral GameMode");
    assert_eq!(parsed.system_defaults_by_runner["wine"]["gamemode"], json!(false));
}

#[test]
fn candidates_are_union_sorted_and_always_include_wine_and_linux() {
    // db ["wine","linux"], dirs ["wine","pcsx2"], yml ["rpcs3"]
    // => ["linux","pcsx2","rpcs3","wine"]
}

#[test]
fn cache_round_trips_and_extractor_failure_is_degraded() {
    // load_with_extractor grava cache; segunda chamada não chama extractor
    // extractor Err => degraded true, options vazias, cache não escrito
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib schema`
Expected: FAIL — módulo não existe.

- [ ] **Step 3: Implement**

- `schema.py`: `gi.require_version("Gtk","3.0")`; gettext pt_BR; lê
  `sysoptions.system_options` e `with_runner_overrides(runner)`; importa cada
  runner; normaliza `kind` (`choice_with_entry` → `choiceWithEntry`,
  `command_line` → `commandLine`); `group` = `section` traduzida ou
  `Sistema`/`Jogo`/`Geral`; resolve default/choices chamáveis com try/except;
  imprime **só JSON** no stdout.
- `schema_candidates`: união de `db_runners`, nomes de subpastas de
  `<data>/runners`, stems de `config_root/runners/*.yml`, `wine`, `linux`;
  valida slug, ordena, deduplica.
- `load_with_extractor`: lê cache (se versão, lista e `schema_version`
  batem e `force == false`); senão chama o extractor, parseia, grava cache
  atômico 0600. Erro → `SchemaResponse { degraded: true, reason, options
  vazias }`.
- `run_python`: `Command::new("python3").args(["-I","-c",SCHEMA_PY,"--",...])`
  com env allowlist; `wait_timeout(5s)`; stdout JSON; stderr ignorado.
- Flatpak: tenta `flatpak run --command=python3 net.lutris.Lutris`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib schema`
Expected: PASS (3 testes).

- [ ] **Step 5: Smoke real (manual, fora do CI)**

Run: `LUTRIS_DECK_SCHEMA_SMOKE=1 cargo test --manifest-path src-tauri/Cargo.toml --lib real_schema -- --ignored`
Expected: PASS, com `system` >= 30 opções e `wine` >= 20 opções.

- [ ] **Step 6: Checkpoint**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`
Expected: PASS.

---

### Task 7: IPC, resolução de alvo e lock

**Files:**
- Modify: `src-tauri/src/lib.rs`
- Modify: `crates/lutris-core/src/settings.rs` (`read_raw`, `read_layers`)
- Test: `crates/lutris-core/tests/settings.rs`, `src-tauri/src/lib.rs` (`#[cfg(test)]`)

**Interfaces:**
- Produces:
  - `resolve_target(paths: &LutrisPaths, scope: &ConfigScope) -> Result<ConfigTarget>`
  - `pick_defs(schema, scope) -> Vec<OptionDef>`
  - `defaults_for(schema, runner: Option<&str>) -> BTreeMap<String, Value>`
  - `with_config_lock<T>(paths, f: impl FnOnce() -> Result<T>) -> Result<T>`
  - comandos: `get_config_schema`, `get_config`, `apply_config_changes`, `get_raw_config`, `save_raw_config`, `get_config_history`, `undo_last_config`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn defaults_for_uses_runner_override() {
    // schema.system_defaults.gamemode = true; by_runner.wine = false
    // defaults_for(Some("wine"))["gamemode"] == false
}

#[test]
fn pick_defs_for_game_includes_game_runner_and_system() {
    // game defs + runner defs + system defs, nessa ordem
}

#[test]
fn target_for_game_requires_config_path() {
    // jogo sem config_path => ConfigNotFound
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`
Expected: FAIL — funções não existem.

- [ ] **Step 3: Implement**

- `read_layers(target)`: lê `target.path` (local), `runner_path` e
  `system_path`; devolve `ConfigLayers`, `exists`, `hash`.
- `read_raw(target)`: `RawConfig { path, exists, hash, text }`.
- `resolve_target`:
  - `System`: path = `system_yml_target`.
  - `Runner { runner }`: valida slug; path = `runner_config_target`;
    `runner_path = Some(path)`, `system_path = system_yml_target`;
    sections = `[runner, "system"]`.
  - `Game { id }`: `Library::open(paths)?.game(id)?`; exige `config_path`;
    `runner` do jogo; `runner_path = runner_config_target`; seções
    `[runner, "game", "system"]`.
- `pick_defs`: system → system; runner → runner.runner + system; game →
  runner.game + runner.runner + system.
- Comandos: `get_config` monta `build_view` com `read_layers`.
  `apply_config_changes`/`save_raw_config`/`undo_last_config` usam
  `with_config_lock` + guard `|| { if paths.lutris_running() {
  Err(LutrisRunningConfig) } else { Ok(()) } }`.
- `with_config_lock`: cria `~/.cache/lutris-deck/config.lock`, `flock`
  exclusivo via `libc`; `ConfigLocked` se ocupado.
- `get_config_schema` é `async` e usa `spawn_blocking`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`
Expected: PASS.

- [ ] **Step 5: Build**

Run: `cargo build --manifest-path src-tauri/Cargo.toml`
Expected: compila sem warnings novos.

- [ ] **Step 6: Checkpoint**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml && cargo test --manifest-path src-tauri/Cargo.toml --lib`
Expected: PASS.

---

### Task 8: Ajustes do Deck + mapeamento de controle

**Files:**
- Create: `src-tauri/src/deck_settings.rs`
- Modify: `src-tauri/src/gamepad.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/src/deck_settings.rs` / `gamepad.rs` (`#[cfg(test)]`)

**Interfaces:**
- Produces:
  - `DeckSettings { version, controller, behavior }`
  - `ControllerMap { confirm, back, context, secondary, menu, view, lb, rb, lt, rt }`
  - `BehaviorSettings { confirmDestructive, reduceMotion }`
  - `load_deck_settings() -> DeckSettings`
  - `save_deck_settings(&DeckSettings) -> Result<DeckSettings>`
  - `validate_settings(&DeckSettings) -> Result<()>`
  - `map_button(button: gilrs::Button, map: &ControllerMap) -> Option<&'static str>`
  - `GamepadMessage::Button { button, physical }`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn defaults_round_trip_and_conflict_is_rejected() {
    // defaults válidos; save/load em tempdir; dois actions no mesmo físico => Err
}

#[test]
fn remap_south_to_confirm_and_east_to_confirm_conflicts() {
    // map_button(Button::South, default) == Some("confirm")
}

#[test]
fn settings_file_is_0600() {
    // save; metadata mode & 0o777 == 0o600
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib deck`
Expected: FAIL.

- [ ] **Step 3: Implement**

- `settings.json` em `dirs::config_dir()/lutris-deck/settings.json`; escrita
  JSON atômica (temp + rename) 0600; load com fallback para defaults.
- Físicos válidos: `south,east,north,west,start,select,lb,rb,lt,rt`; Guide
  fixo. `validate_settings` recusa ação desconhecida, físico inválido e
  duplicado.
- `GamepadState` ganha `mapping: Arc<RwLock<ControllerMap>>`; `start` carrega
  as settings; `save_deck_settings` atualiza o `RwLock`.
- `button_action` passa a receber o mapa; `GamepadMessage::Button` inclui
  `physical: Option<String>`. Emitir o físico em todos os botões mapeáveis.
- Comandos `get_deck_settings`/`save_deck_settings`; ao salvar, atualize o
  mapa compartilhado.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib deck`
Expected: PASS.

- [ ] **Step 5: Checkpoint**

Run: `cargo build --manifest-path src-tauri/Cargo.toml`
Expected: compila; app nativo abre e o controle continua funcionando.

---

### Task 9: Tipos, API e rascunho no frontend (+ Vitest)

**Files:**
- Modify: `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/demo.ts`
- Create: `src/lib/settings-draft.ts`
- Create: `src/lib/settings-draft.test.ts`
- Modify: `package.json`, `vite.config.ts` (Vitest)

**Interfaces:**
- Produces:
  - `ConfigScope`, `Origin`, `OptionDef`, `ConfigEntry`, `ConfigView`, `ConfigChange`, `JournalEntry`, `RawConfig`, `SchemaResponse`, `DeckSettings`
  - `api.configSchema(force?)`, `api.config(scope)`, `api.applyConfigChanges(scope, changes, hash)`, `api.rawConfig(scope)`, `api.saveRawConfig(scope, text, hash)`, `api.configHistory(scope)`, `api.undoConfig(scope)`, `api.deckSettings()`, `api.saveDeckSettings(settings)`
  - `draftKey(change)`, `setDraftChange(draft, change)`, `removeDraftChange(draft, key)`, `resolveValue(entry, draft)`, `buildDiff(view, draft)`

- [ ] **Step 1: Write the failing tests**

```ts
it("keeps env subkeys distinct and builds inherited diffs", () => {
  const key = draftKey({ section: "system", key: "env", subkey: "A", remove: false });
  expect(key).toBe("system:env:A");
  // entry effective Runner, local null, draft {A: "1"}
  // resolveValue => { value: "1", dirty: true, willInherit: false }
  // buildDiff => before "valor herdado", after "1"
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `pnpm test`
Expected: FAIL — script/arquivo não existe.

- [ ] **Step 3: Implement**

- Adicione `vitest` em `devDependencies` e `"test": "vitest run"`; em
  `vite.config.ts`, `test: { environment: "node" }`.
- `types.ts` espelha o core (camelCase).
- `api.ts` com guards `isDemo`; demo fixtures sintéticas (system + wine +
  game) e um store em memória para apply/undo.
- `settings-draft.ts`:
  - `Draft = Map<string, ConfigChange>`;
  - `resolveValue` devolve `draft` se houver, senão `local ?? effective`,
    marcando `dirty` e `willInherit`;
  - `buildDiff` compara o valor efetivo/local com o rascunho; `remove` mostra
    “volta a herdar”.
- Demo de `DeckSettings` em `localStorage`.

- [ ] **Step 4: Run tests and build**

Run: `pnpm test && pnpm build`
Expected: PASS + build.

- [ ] **Step 5: Checkpoint**

Run: `pnpm test`
Expected: PASS (mínimo 3 asserções).

---

### Task 10: Primitivas de UI (TextPrompt, ChoiceModal, OptionControl)

**Files:**
- Create: `src/components/settings/TextPrompt.tsx`
- Create: `src/components/settings/ChoiceModal.tsx`
- Create: `src/components/settings/OptionControl.tsx`
- Create: `src/components/settings/OriginBadge.tsx`
- Create: `src/components/settings/OptionRow.tsx`
- Modify: `src/styles/app.css`

**Interfaces:**
- Consumes: tipos da Task 9.
- Produces:
  - `<TextPrompt title value onApply onClose />`
  - `<ChoiceModal title choices value allowCustom onSelect onClose />`
  - `<OptionControl entry value onChange onRemove onOpenText />`
  - `<OptionRow entry draftValue ... />`

- [ ] **Step 1: Implement `OptionRow` + `OriginBadge`**

Props: `entry: ConfigEntry`, `value: Value | undefined`, `dirty`,
`willInherit`, `onChange(value)`, `onRemove()`, `onOpenText()`.
Mostre label, ajuda, selo `Jogo|Wine|Sistema|Padrão`, e um botão
“Remover override” quando `entry.overridden`. `data-focusable` em todos os
controles.

- [ ] **Step 2: Implement `TextPrompt`**

Overlay com display do valor, linha de acentos, teclado (linhas da busca),
linha de símbolos `= : / \ . _ - + ; , " '`, espaço/apagar/limpar,
Aplicar/Cancelar. Digitação física também funciona; Escape fecha.

- [ ] **Step 3: Implement `ChoiceModal`**

Lista focável de `choices`; `allowCustom` adiciona “Personalizado…” que abre
o `TextPrompt`; a seleção chama `onSelect(value)` e fecha.

- [ ] **Step 4: Implement `OptionControl`**

Switch por `kind`: bool (`role="switch"`), choice/choiceWithEntry, number
(`-`/`+` e edição exata), text/path/file/directory (abre `TextPrompt`; path
tem “Escolher” via `api.pickImage`/diálogo), mapping (renderiza sub-editor na
Task 11), list (TextPrompt com JSON).

- [ ] **Step 5: CSS + build**

Adicione `.settings-*` em `src/styles/app.css` seguindo os tokens atuais.
Run: `pnpm build`
Expected: PASS.

- [ ] **Step 6: Checkpoint**

Run: `pnpm dev` e abra os componentes em uma página demo (ou use o harness de
preview). Verifique foco por teclado/D-pad, contraste e 390 px.
Expected: sem overflow; foco visível.

---

### Task 11: Diff, SaveBar, RawEditor, HistoryPanel, MappingEditor

**Files:**
- Create: `src/components/settings/DiffModal.tsx`
- Create: `src/components/settings/SaveBar.tsx`
- Create: `src/components/settings/RawEditor.tsx`
- Create: `src/components/settings/HistoryPanel.tsx`
- Create: `src/components/settings/MappingEditor.tsx`
- Modify: `src/styles/app.css`

**Interfaces:**
- Consumes: `buildDiff`, `ConfigChange`, `api.rawConfig/saveRawConfig/configHistory/undoConfig`.
- Produces:
  - `<DiffModal changes onApply onClose />`
  - `<SaveBar count onDiscard onReview />`
  - `<RawEditor scope onClose onSaved />`
  - `<HistoryPanel scope onClose onUndo />`
  - `<MappingEditor entry localValue onChange onChangeMap onRemove />`

- [ ] **Step 1: Implement `DiffModal` + `SaveBar`**

Diff lista `label: antes → depois`; `remove` mostra o herdado. SaveBar
mostra “N alterações” + Descartar + Revisar e salvar; `data-focusable`.

- [ ] **Step 2: Implement `MappingEditor`**

- `env`: linhas do mapa efetivo; cada linha mostra valor + origem; editar
  chama `onChange(subkey, value)`; remover chama `onChange(subkey, undefined)`.
  “Adicionar” usa dois inputs (chave/valor) com teclado físico.
- `overrides`: edita o **mapa inteiro**. Se herdado, “Criar override” copia o
  mapa efetivo e chama `onChangeMap(copy)`; editar/remover chaves atualiza o
  mapa local inteiro.

- [ ] **Step 3: Implement `RawEditor`**

Ao montar: `api.rawConfig(scope)`; mostra path, aviso, textarea mono, hash.
Salvar: `api.saveRawConfig(scope, text, hash)`; em `configStale`, oferece
recarregar. Diff de linhas antes de salvar. `onSaved` atualiza a view.
Se houver rascunho de formulário sujo no mesmo arquivo, mostre “salve ou
descarte antes” e não permita editar.

- [ ] **Step 4: Implement `HistoryPanel`**

Drawer com `api.configHistory(scope)`; entradas com data, tipo e diffs;
“Desfazer” só na última não desfeita; erro `config_stale` mostra a mensagem.

- [ ] **Step 5: Build**

Run: `pnpm build`
Expected: PASS.

- [ ] **Step 6: Checkpoint**

Run: `pnpm dev`; abra o preview de settings e verifique os overlays com
teclado e D-pad. Expected: foco preso no overlay (`inert` no fundo).

---

### Task 12: Shell global de Ajustes (rota, navegação, estados)

**Files:**
- Create: `src/screens/Settings.tsx`
- Modify: `src/App.tsx`, `src/components/TopBar.tsx`, `src/components/HintBar.tsx`, `src/lib/types.ts` (`Route`)
- Modify: `src/styles/app.css`

**Interfaces:**
- Consumes: `api.configSchema`, `api.config`, `SettingsTabs`.
- Produces: `<Settings game={Game|null} onBack onOpenPath />` e rota
  `settings`.

- [ ] **Step 1: Add the route and topbar tab**

`Route` ganha `"settings"`; `routeOrder` = `["home","library","settings","system"]`.
TopBar: 4ª aba “Ajustes” com `SlidersHorizontal`; `Sistema` passa a `Info`.
Aba ativa: `settings` com jogo → `library`; sem jogo → `settings`.

- [ ] **Step 2: Add focus/back behavior**

`App` guarda `settingsGame: Game | null`. `handleConfigure` seta o jogo e vai
para `settings` (sem toast). `B`/Escape volta para a página do jogo quando
`settingsGame`, senão para a rota anterior. Foco inicial na primeira aba;
ao voltar do jogo, foca `.game-page__configure` (dê esse data-attr ao botão).

- [ ] **Step 3: Build the shell**

`Settings` mostra header, `SettingsTabs` (`Sistema | Runners | Deck` ou
`Jogo | <Runner> | Sistema`), e o conteúdo. Estados: carregando (skeleton),
erro (retry), Lutris aberto (banner + salvar desabilitado), degraded (aviso),
arquivo inexistente (aviso “será criado”). Busque schema e view com
`Promise.all`; `Recarregar` refaz.

- [ ] **Step 4: Tab switching**

No global, trocar de arquivo (`Sistema` ↔ `Runners`) com rascunho sujo abre
confirmação “Salvar / Descartar / Cancelar”. As abas do jogo compartilham o
mesmo arquivo e preservam o rascunho. `Deck` não tem rascunho.

- [ ] **Step 5: HintBar**

Adicione a variante `settings`: A Editar, B Voltar, X Remover, Y Histórico,
LB/RB Seções. Ajuste o texto do rodapé para “Marco 3”.

- [ ] **Step 6: Checkpoint**

Run: `pnpm build`
Expected: PASS. No navegador (demo), a aba Ajustes abre e alterna estados.

---

### Task 13: Painel de configuração (Sistema e Runners)

**Files:**
- Create: `src/components/settings/ConfigPane.tsx`
- Modify: `src/screens/Settings.tsx`
- Modify: `src/styles/app.css`

**Interfaces:**
- Consumes: `ConfigView`, `OptionRow`, `Draft`, `DiffModal`, `SaveBar`.
- Produces: `<ConfigPane view onChange onSave onUndo />` com grupos e opções.

- [ ] **Step 1: Render groups and options**

`ConfigPane` agrupa por `view.groups`; cada `ConfigGroup` vira uma seção com
título e `OptionRow`s. Opções `advanced` ficam atrás de um toggle “Avançado”.
Ordem preservada.

- [ ] **Step 2: Draft state**

Use `useState<Draft>` local ao pane. Editar chama `setDraftChange`; remover
usa `remove`; o `SaveBar` aparece quando `draft.size > 0`. `Descartar` limpa.

- [ ] **Step 3: Save flow**

“Revisar e salvar” abre `DiffModal`; aplicar chama
`api.applyConfigChanges(scope, changes, view.hash)`. Sucesso: toast “Ajuste
salvo” com ação “Desfazer”, atualiza a view, limpa o rascunho. `config_stale`:
modal “o arquivo mudou; recarregue” com ação `Recarregar`.

- [ ] **Step 4: Undo flow**

Ação “Desfazer” do toast chama `api.undoConfig(scope)`; recarrega a view;
toast “Alteração desfeita” ou erro. `HistoryPanel` usa o mesmo comando.

- [ ] **Step 5: Runners tab**

Mostre uma trilha de chips com os runners do schema (Wine, Linux, PCSX2…).
Selecionar troca o escopo `Runner { runner }`; cada runner tem view/hash
próprios. Runner com `error`: aviso + botão YAML bruto.

- [ ] **Step 6: Checkpoint**

Run: `pnpm build`
Expected: PASS. No demo, editar um toggle, ver o diff, salvar e desfazer.

---

### Task 14: Aba Deck + tela de configuração do jogo

**Files:**
- Create: `src/components/settings/DeckPane.tsx`
- Create: `src/screens/GameSettings.tsx` (ou `Settings` com `game`)
- Modify: `src/App.tsx`, `src/screens/Settings.tsx`, `src/styles/app.css`
- Modify: `src/components/GamePage.tsx` (data-attr no Configurar)

**Interfaces:**
- Consumes: `api.deckSettings`, `api.saveDeckSettings`, `ConfigPane`.
- Produces: Deck tab funcional e tela de jogo com 3 abas.

- [ ] **Step 1: DeckPane**

Grupos “Controle” (linhas `confirm/back/context/secondary/menu/view/lb/rb/lt/rt`
com glifo e botão “Pressione um botão”) e “Comportamento”
(`confirmDestructive`, `reduceMotion`). Captura: escuta
`gamepad://event` com `physical`; o próximo press define; conflito mostra
erro e não salva. Também permite escolher na lista (teclado). Cada mudança
salva na hora; toast e rollback em erro.

- [ ] **Step 2: Game route**

`Settings` com `game` monta as abas `Jogo | <Runner> | Sistema` e uma única
view `Game { id }`. As três abas filtram grupos/seções do mesmo arquivo;
o rascunho é único. O runner do jogo define o rótulo da aba (Wine/Linux/…).

- [ ] **Step 3: Back and focus**

Voltar retorna à página do jogo; o foco cai no botão **Configurar**. O estado
do rascunho é descartado com confirmação se sujo.

- [ ] **Step 4: YAML bruto no cabeçalho**

Botão “YAML bruto” em `Settings` (global e jogo) abre `RawEditor` com o
escopo atual. No jogo, o arquivo é o do jogo. Com rascunho sujo, pede
salvar/descartar primeiro.

- [ ] **Step 5: Checkpoint**

Run: `pnpm build`
Expected: PASS. No demo: abrir Configurar, alternar abas, editar e voltar.

---

### Task 15: Estabilização visual, demo e acessibilidade

**Files:**
- Modify: `src/styles/app.css`, `src/lib/demo.ts`, `src/components/settings/*`
- (Opcional) `shots/*`

**Interfaces:** nenhuma nova.

- [ ] **Step 1: Responsivo**

Verifique 1440, 1024 e 390: trilha de abas, SaveBar acima do hintbar,
overlays sem overflow, alvos de toque >= 44 px. Corrija com tokens.

- [ ] **Step 2: Foco e teclado**

Ordem lógica; `aria-label` nos controles; `role="switch"`; foco visível em
todas as opções; Escape/B fecha overlays; fundo `inert`.

- [ ] **Step 3: Demo**

Atualize `demo.ts` para cobrir: sistema, runner Wine/Linux, jogo, raw,
histórico e Deck. O selo “Demonstração” continua; nada de dados reais.

- [ ] **Step 4: Verificação visual**

Use o preview Vite + Chrome headless (`--screenshot`) nas três larguras;
compare com `docs/DESIGN.md` (sala de projeção, sem glass/roxo).
Expected: sem overflow, contraste >= 4.5:1 no texto.

- [ ] **Step 5: Checkpoint**

Run: `pnpm build`
Expected: PASS.

---

### Task 16: Documentação, build final e smoke real

**Files:**
- Modify: `docs/PLAN.md`, `README.md`, `docs/DESIGN.md`
- Maybe: `docs/superpowers/specs/2026-12-03-marco-3-configuracoes-design.md`
  (notas de implementação)

- [ ] **Step 1: Update PLAN.md**

Marque os itens do Marco 3; registre o que ficou no Marco 5 (tema/i18n/sons) e
que playtime continua no journal. Nada de marcar o que não foi testado.

- [ ] **Step 2: Update README**

“O que ainda não existe” deixa de listar configurações; explica camadas,
backup/undo, bloqueio do Lutris e YAML bruto. Atualize a contagem de testes.

- [ ] **Step 3: Update DESIGN.md**

Adicione a tela de Ajustes (abas, rascunho, diff, histórico, teclado virtual)
e o mapeamento de controle. Mantenha a direção “sala de projeção”.

- [ ] **Step 4: Full verification**

Run:
```bash
cargo test --manifest-path crates/lutris-core/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml --lib
pnpm test
pnpm build
cargo build --manifest-path src-tauri/Cargo.toml
```
Expected: tudo PASS; nenhum teste ignorado além dos smokes reais.

- [ ] **Step 5: Native smoke (manual)**

Com o Lutris fechado:
1. Abra Ajustes → Sistema; altere `gamemode`; veja o diff; salve; confira
   `system.yml`; desfaça; confira o arquivo e o journal.
2. Abra Configurar em God of War; altere `args`; salve; confira que
   `system.yml` e o runner não mudaram; desfaça.
3. Abra o YAML bruto de um runner e salve uma chave desconhecida; desfaça.
4. Abra o Lutris; tente salvar; confirme o bloqueio sem escrita.
5. Remapeie um botão; confirme que A/B mudam sem reiniciar.
6. Confirme que `pga.db` não foi modificado (`stat`/backup).

- [ ] **Step 6: Final checkpoint**

Reporte: testes, arquivos alterados, o que ficou fora (tema/i18n/sons) e o
resultado do smoke. Não feche o marco se o caminho completo não rodou na
janela nativa.
