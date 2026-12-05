# Marco 3 — Configurações completas + ajustes do Deck: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Editar `system.yml`, `runners/<runner>.yml` e `games/<config>.yml` pelo Deck com valor efetivo/origem, diff, backup, journal, undo, YAML bruto e bloqueio do Lutris, mais mapeamento de controle e comportamento do Deck.

**Architecture:** O core Rust resolve o alvo, lê as camadas, calcula proveniência e aplica mudanças em um único arquivo com escrita atômica e journal. O catálogo de opções é extraído do Python do Lutris instalado e cacheado. A UI React é um formulário controlado por rascunho por arquivo, com overlays de teclado/escolha/diff/histórico.

**Tech Stack:** Rust 2024, Tauri 2, serde_yaml, serde_json, sha2, Python 3 + módulos do Lutris, React 19, TypeScript, Vite, Lucide. **Sem Vitest neste marco.**

**Spec:** `docs/superpowers/specs/2026-12-03-marco-3-configuracoes-design.md`

## Decisões que divergem da spec (e por quê)

- **`schema.py` fica em `crates/lutris-core/src/schema.py`, não em `src-tauri`.** `extract_schema` pertence ao core; o `src-tauri` só expõe IPC. Isso evita duplicar a invocação Python e mantém o extrator testável no crate certo. A spec lista `src-tauri/src/schema.py`; esta é a única mudança de localização.
- **Não adicionar Vitest.** O projeto não tem runner de teste frontend e a spec §10 define `pnpm build`, verificação visual e teste manual. Cada tarefa de UI tem um gate explícito de build + preview; não invente um runner neste marco.
- **O projeto não é um repositório git.** A Task 0 inicializa um repositório local para os commits do plano serem reais. Se você preferir não versionar, pule a Task 0 e trate cada “Commit” como “Checkpoint” (rode os mesmos testes/build).
- **`sha2` e `wait-timeout` vão para `crates/lutris-core/Cargo.toml`**, porque a escrita e a extração vivem no core. O `src-tauri` não ganha dependências de runtime novas; `tempfile` entra apenas como dev-dependency para os testes de `deck_settings`.

## Global Constraints

- **Nunca** abrir `pga.db` em modo escrita. `Library` continua `SQLITE_OPEN_READ_ONLY` + `query_only`. Playtime continua no journal do Deck.
- **Uma gravação = um arquivo.** Sem transação multi-arquivo. As três abas do jogo compartilham um rascunho, um hash, um backup e uma entrada de journal.
- Toda gravação segue a ordem: resolver alvo pelo escopo → recusar symlink → recusar caminho fora de `config_root` → `lutris_running()` → `flock` → comparar `expected_hash` → parsear YAML → aplicar em memória → serializar → backup → temporário no mesmo diretório → `fsync` → `rename` → `fsync` do diretório → journal.
- Preservar o modo do arquivo original; arquivo novo e backups/journal/settings do Deck são `0600`.
- `env` mescla por chave; `overrides` substitui o mapa inteiro. Defaults de sistema são por runner (`with_runner_overrides`).
- YAML bruto existe nos escopos sistema, runner e jogo. Sem catálogo estático de fallback: se o Python falhar, o modo degradado é o YAML bruto.
- Nunca apagar `script:`, `name:`, `slug:`, `version:`, `year:` nem outras chaves que o Deck não alterou.
- Logs citam caminho e chave, **nunca** valores de `env`.
- UI em pt-BR, tema escuro, controller-first. Guide é fixo (não remapeável). Tema claro, i18n e sons ficam no Marco 5.
- Não assumir `~/.config/lutris`: neste sistema `~/.config/lutris` não existe e o Lutris usa `~/.local/share/lutris`. O código usa `LutrisPaths::discover()`.
- Gate de frontend: `pnpm build` (tsc + vite) e o preview/manual nomeado em cada tarefa. **Não** adicionar Vitest.
- Rust 2024. Dependências novas permitidas: `sha2 = "0.10"` e `wait-timeout = "0.2"` no core; `tempfile = "3"` como dev-dependency do `src-tauri`.

## Review Focus

Estes são os cinco modos de falha que a spec implica mas nenhum teste de tarefa exercita por padrão. Cada linha tem um teste na tarefa dona do código.

1. **`configpath` de jogo fora de `config_root`** (`../../etc/passwd`, caminho absoluto externo): `resolve_target` deve recusar antes de qualquer leitura/gravação. Teste na Task 7.
2. **Arquivo de configuração vazio ou só com comentários:** aplicar uma mudança deve criar a seção, preservar o resto e não falhar. Teste na Task 4.
3. **Arquivo existente sem permissão de escrita:** a gravação deve falhar com os bytes originais intactos e sem entrada de journal. Teste na Task 3/4.
4. **Cache de schema corrompido ou de versão antiga:** deve ser ignorado e re-extraído, sem derrubar a UI. Teste na Task 6.
5. **Undo depois de o arquivo ser apagado/substituído externamente:** deve recusar com `config_stale` e não recriar o arquivo. Teste na Task 5.

## File Structure

**Core (`crates/lutris-core`)**
- `src/settings.rs` (novo): escopos, alvos, tipos, proveniência, leitura de camadas, apply/raw/journal/undo/lock.
- `src/schema.rs` (novo): candidatos, parse do JSON, cache, extração Python.
- `src/schema.py` (novo): script embutido via `include_str!`.
- `src/paths.rs`: `config_root`, `system_yml_target`, `runner_config_target`, `is_valid_runner_slug`.
- `src/config.rs`: escrita atômica com modo/fsync; remoção com backup.
- `src/error.rs`: códigos novos.
- `src/lib.rs`: exporta `settings` e `schema`.
- `tests/settings.rs` (novo): integração de todas as tarefas do core.

**Tauri (`src-tauri`)**
- `src/deck_settings.rs` (novo): `settings.json`, validação, mapa de controle.
- `src/gamepad.rs`: `physical`, mapa compartilhado.
- `src/lib.rs`: comandos de configuração, schema e Deck; `AppState.schema`.

**Frontend (`src`)**
- `lib/types.ts`, `lib/api.ts`, `lib/demo.ts`, `lib/settings-draft.ts` (novo), `lib/controller.ts` (novo).
- `components/settings/*` (novo): `OriginBadge`, `OptionRow`, `OptionControl`, `TextPrompt`, `ChoiceModal`, `DiffModal`, `SaveBar`, `RawEditor`, `HistoryPanel`, `MappingEditor`, `ConfigPane`, `DeckPane`, `SettingsTabs`, `SettingsHeader`.
- `screens/Settings.tsx` (novo).
- `components/TopBar.tsx`, `HintBar.tsx`, `Glyph.tsx`, `Home.tsx`, `GamePage.tsx`, `SearchOverlay.tsx`, `App.tsx`.
- `styles/app.css`.

**Docs**
- `docs/PLAN.md`, `README.md`, `docs/DESIGN.md`.

---

## Task 0: Baseline de versionamento (recomendado)

**Files:**
- Create: `.gitignore`
- Create: `.git/` (via `git init`)

**Interfaces:**
- Produces: um repositório local com o estado atual commitado, para que cada tarefa termine em um commit real e reversível.

- [ ] **Step 1: Criar `.gitignore`**

```gitignore
node_modules/
dist/
target/
shots/
*.log
.DS_Store
```

- [ ] **Step 2: Inicializar e commitar o baseline**

```bash
git init
git add -A
git commit -m "chore: baseline antes do Marco 3"
```

Expected: `git status` limpo (exceto arquivos ignorados).

- [ ] **Step 3: Checkpoint**

Run: `git log --oneline -1`
Expected: um commit com a mensagem acima.

> Se o usuário optar por não versionar, pule esta tarefa. Nesse caso, cada “Commit” adiante significa “Checkpoint”: rode os testes/build indicados e siga.

---

## Task 1: Alvos de configuração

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

> **Arquivo cumulativo:** as Tasks 1–5 acrescentam testes ao mesmo `crates/lutris-core/tests/settings.rs`. Ao colar cada bloco, **mescle os `use` no topo** em vez de duplicar imports (ex.: `Path`, `PermissionsExt`, `LutrisError`); só os testes/helpers novos entram. Imports duplicados quebram com `E0252`.

```rust
use std::path::{Path, PathBuf};

use lutris_core::paths::{is_valid_runner_slug, LutrisPaths};

fn paths_at(root: &Path) -> LutrisPaths {
    LutrisPaths {
        data_dir: root.to_path_buf(),
        config_dir: None,
        db_path: root.join("pga.db"),
        games_dir: Some(root.join("games")),
        runners_dir: Some(root.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: None,
        flatpak: false,
    }
}

#[test]
fn config_root_prefers_config_dir_and_falls_back_to_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let mut paths = paths_at(dir.path());
    assert_eq!(paths.config_root(), dir.path());

    paths.config_dir = Some(dir.path().join("config"));
    assert_eq!(paths.config_root(), dir.path().join("config"));
}

#[test]
fn runner_target_resolves_even_when_file_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    assert_eq!(
        paths.runner_config_target("wine"),
        Some(dir.path().join("runners/wine.yml"))
    );
}

#[test]
fn system_target_falls_back_to_config_root() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    assert_eq!(paths.system_yml_target(), dir.path().join("system.yml"));
}

#[test]
fn rejects_invalid_runner_slugs() {
    assert!(is_valid_runner_slug("wine"));
    assert!(is_valid_runner_slug("pcsx2"));
    for bad in ["", "../wine", "Wine", "a/b", "wine yml", "wine.yml"] {
        assert!(!is_valid_runner_slug(bad), "{bad} should be invalid");
    }
    assert!(is_valid_runner_slug("dosbox-staging"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: FAIL — métodos/função não existem.

- [ ] **Step 3: Implement**

- `config_root()` devolve `config_dir.clone().unwrap_or_else(|| data_dir.clone())`.
- `system_yml_target()` devolve `system_yml.clone().unwrap_or_else(|| config_root().join("system.yml"))`.
- `runner_config_target(runner)` valida o slug e devolve `Some(config_root().join("runners").join(format!("{runner}.yml")))` **sem** exigir que o arquivo exista; `None` para slug inválido.
- `is_valid_runner_slug` aceita `^[a-z0-9_-]+$` (hífen é seguro e alguns runners usam, ex.: `dosbox-staging`) e rejeita vazio.
- Mantenha `runner_config_path` (leitura, só se existir) como está.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (4 testes).

- [ ] **Step 5: Commit**

```bash
git add crates/lutris-core/src/paths.rs crates/lutris-core/tests/settings.rs
git commit -m "feat(core): add configuration write targets"
```

---

## Task 2: Tipos, proveniência e `ConfigView`

**Files:**
- Create: `crates/lutris-core/src/settings.rs`
- Modify: `crates/lutris-core/src/lib.rs` (exportar `settings`)
- Modify: `crates/lutris-core/Cargo.toml` (`sha2 = "0.10"`)
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Produces:
  - `ConfigScope`, `ConfigLevel`, `ConfigTarget`, `ConfigLayers`
  - `Origin`, `Choice`, `OptionDef`, `ConfigEntry`, `ConfigGroup`, `ConfigView`
  - `ConfigChange`, `JournalChange`, `JournalEntry`, `RawConfig`, `ConfigApplyResult`
  - `sha256_hex(bytes: &[u8]) -> String`
  - `build_view(target: &ConfigTarget, defs: &[OptionDef], defaults: &BTreeMap<String, Value>, layers: &ConfigLayers) -> Result<ConfigView>`
- Consumes: nada de tarefas anteriores.

- [ ] **Step 1: Write the failing tests**

```rust
use std::collections::BTreeMap;

use lutris_core::settings::{
    build_view, ConfigEntry, ConfigLayers, ConfigLevel, ConfigScope, ConfigTarget, OptionDef, Origin,
};
use serde_json::{json, Value};
use serde_yaml::Mapping;

fn target(level: ConfigLevel, sections: &[&str]) -> ConfigTarget {
    ConfigTarget {
        scope: ConfigScope::System,
        path: std::path::PathBuf::from("/tmp/game.yml"),
        level,
        runner: Some("wine".into()),
        runner_path: Some(std::path::PathBuf::from("/tmp/wine.yml")),
        system_path: std::path::PathBuf::from("/tmp/system.yml"),
        sections: sections.iter().map(|s| s.to_string()).collect(),
    }
}

fn layers(system: &str, runner: &str, local: &str) -> ConfigLayers {
    let parse = |text: &str| -> Mapping {
        if text.trim().is_empty() {
            Mapping::new()
        } else {
            serde_yaml::from_str(text).unwrap()
        }
    };
    ConfigLayers {
        system: parse(system),
        runner: parse(runner),
        local: parse(local),
        exists: !local.trim().is_empty(),
        hash: "hash".into(),
    }
}

fn def(section: &str, option: &str, default: Option<Value>) -> OptionDef {
    OptionDef {
        section: section.into(),
        option: option.into(),
        kind: "bool".into(),
        label: option.into(),
        help: String::new(),
        group: "Geral".into(),
        default,
        choices: None,
        advanced: false,
        dynamic_default: false,
        dynamic_choices: false,
    }
}

fn find<'a>(view: &'a lutris_core::settings::ConfigView, option: &str) -> &'a ConfigEntry {
    view.groups
        .iter()
        .flat_map(|group| &group.entries)
        .find(|entry| entry.option == option)
        .unwrap()
}

#[test]
fn view_uses_game_over_runner_over_system() {
    let defs = vec![def("system", "gamemode", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers(
            "system:\n  gamemode: true\n",
            "system:\n  gamemode: false\n",
            "system:\n  gamemode: true\n",
        ),
    )
    .unwrap();
    let entry = find(&view, "gamemode");
    assert_eq!(entry.effective, Some(json!(true)));
    assert_eq!(entry.origin, Origin::Game);
    assert_eq!(entry.local, Some(json!(true)));
    assert!(entry.overridden);
}

#[test]
fn env_merges_per_key_and_tracks_origin() {
    let defs = vec![def("system", "env", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers(
            "system:\n  env:\n    A: '1'\n    B: '2'\n",
            "system:\n  env:\n    B: '3'\n",
            "system:\n  env:\n    C: '4'\n",
        ),
    )
    .unwrap();
    let entry = find(&view, "env");
    assert_eq!(entry.effective, Some(json!({"A": "1", "B": "3", "C": "4"})));
    let origins = entry.effective_origins.as_ref().unwrap();
    assert_eq!(origins["A"], Origin::System);
    assert_eq!(origins["B"], Origin::Runner);
    assert_eq!(origins["C"], Origin::Game);
    assert_eq!(entry.origin, Origin::Game);
}

#[test]
fn overrides_is_replaced_whole() {
    let defs = vec![def("wine", "overrides", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers(
            "",
            "wine:\n  overrides:\n    x: '1'\n    y: '2'\n",
            "wine:\n  overrides:\n    z: '3'\n",
        ),
    )
    .unwrap();
    let entry = find(&view, "overrides");
    assert_eq!(entry.effective, Some(json!({"z": "3"})));
    assert_eq!(entry.origin, Origin::Game);
    assert!(entry.effective_origins.is_none());
}

#[test]
fn default_and_unset_origins() {
    let defs = vec![
        def("system", "gamemode", Some(json!(true))),
        def("system", "mangohud", None),
    ];
    let view = build_view(
        &target(ConfigLevel::System, &["system"]),
        &defs,
        &BTreeMap::new(),
        &layers("", "", ""),
    )
    .unwrap();
    assert_eq!(find(&view, "gamemode").origin, Origin::Default);
    assert_eq!(find(&view, "gamemode").effective, Some(json!(true)));
    assert_eq!(find(&view, "mangohud").origin, Origin::Unset);
    assert_eq!(find(&view, "mangohud").effective, None);
}

#[test]
fn local_override_flag_only_reflects_current_file() {
    let defs = vec![def("system", "gamemode", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers("", "system:\n  gamemode: false\n", ""),
    )
    .unwrap();
    let entry = find(&view, "gamemode");
    assert_eq!(entry.effective, Some(json!(false)));
    assert_eq!(entry.origin, Origin::Runner);
    assert_eq!(entry.local, None);
    assert!(!entry.overridden);
}

#[test]
fn groups_follow_schema_order() {
    let defs = vec![
        OptionDef { group: "Gráficos".into(), ..def("system", "dxvk", None) },
        OptionDef { group: "Geral".into(), ..def("system", "args", None) },
        OptionDef { group: "Gráficos".into(), ..def("system", "esync", None) },
    ];
    let view = build_view(
        &target(ConfigLevel::System, &["system"]),
        &defs,
        &BTreeMap::new(),
        &layers("", "", ""),
    )
    .unwrap();
    assert_eq!(view.groups.len(), 2);
    assert_eq!(view.groups[0].name, "Gráficos");
    assert_eq!(view.groups[0].entries.len(), 2);
    assert_eq!(view.groups[1].name, "Geral");
}

#[test]
fn runner_system_default_overrides_base() {
    let defs = vec![def("system", "gamemode", Some(json!(true)))];
    let defaults = BTreeMap::from([("gamemode".to_string(), json!(false))]);
    let view = build_view(
        &target(ConfigLevel::Runner, &["wine", "system"]),
        &defs,
        &defaults,
        &layers("", "", ""),
    )
    .unwrap();
    let entry = find(&view, "gamemode");
    assert_eq!(entry.effective, Some(json!(false)));
    assert_eq!(entry.origin, Origin::Default);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: FAIL — módulo/tipos não existem.

- [ ] **Step 3: Implement**

Defina os tipos exatamente como a spec §6.1, com `serde(rename_all = "camelCase")`:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ConfigScope {
    System,
    Runner { runner: String },
    Game { game_id: i64 },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ConfigLevel { System, Runner, Game }

#[derive(Debug, Clone)]
pub struct ConfigTarget {
    pub scope: ConfigScope,
    pub path: PathBuf,
    pub level: ConfigLevel,
    pub runner: Option<String>,
    pub runner_path: Option<PathBuf>,
    pub system_path: PathBuf,
    pub sections: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ConfigLayers {
    pub system: Mapping,
    pub runner: Mapping,
    pub local: Mapping,
    pub exists: bool,
    pub hash: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Origin { Game, Runner, System, Default, Unset }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Choice { pub value: Value, pub label: String }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OptionDef {
    pub section: String,
    pub option: String,
    pub kind: String,
    pub label: String,
    pub help: String,
    pub group: String,
    pub default: Option<Value>,
    pub choices: Option<Vec<Choice>>,
    pub advanced: bool,
    pub dynamic_default: bool,
    pub dynamic_choices: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigEntry {
    pub section: String,
    pub option: String,
    pub kind: String,
    pub label: String,
    pub help: String,
    pub group: String,
    pub advanced: bool,
    pub effective: Option<Value>,
    pub origin: Origin,
    pub local: Option<Value>,
    pub overridden: bool,
    pub effective_origins: Option<BTreeMap<String, Origin>>,
    pub choices: Option<Vec<Choice>>,
    pub dynamic_default: bool,
    pub dynamic_choices: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigGroup { pub name: String, pub entries: Vec<ConfigEntry> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    pub scope: ConfigScope,
    pub target_path: String,
    pub runner: Option<String>,
    pub exists: bool,
    pub hash: String,
    pub degraded: bool,
    pub note: Option<String>,
    pub groups: Vec<ConfigGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigChange {
    pub section: String,
    pub key: String,
    pub subkey: Option<String>,
    pub value: Option<Value>,
    #[serde(default)]
    pub remove: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JournalChange {
    pub section: String,
    pub key: String,
    pub subkey: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub remove: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntry {
    pub id: String,
    pub at: i64,
    pub scope: String,
    pub target_path: String,
    pub kind: String,
    pub changes: Vec<JournalChange>,
    pub backup: Option<String>,
    pub created: bool,
    pub result_hash: String,
    pub undoes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RawConfig {
    pub path: String,
    pub exists: bool,
    pub hash: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigApplyResult {
    pub entry: JournalEntry,
    pub view: ConfigView,
}
```

`build_view`:
1. Para cada def, escolha a camada mais alta que define `section.option`:
   - `game` só olha `layers.local["game"]`;
   - seção `system` olha `layers.local["system"]` → `layers.runner["system"]` → `layers.system["system"]`;
   - qualquer outra seção (`<runner>`) olha `layers.local[section]` → `layers.runner[section]`.
2. `local`/`overridden` olham **somente** `layers.local` na seção/opção da def.
3. `env` (seção `system`, opção `env`): mescle os mapas de baixo para cima (`system` → `runner.system` → `local.system`), guarde `effective_origins` por chave e use o mapa local para `local`. `origin` é a camada mais alta que define qualquer chave de `env`.
4. `overrides` (opção `overrides`): escolha o mapa inteiro da camada mais alta; **não** mescle. `effective_origins` fica `None`.
5. Sem valor em camada alguma: use `defaults.get(&def.option).or(def.default.as_ref())`; origem `Default` se houver, senão `Unset`.
6. Agrupe por `def.group` preservando a ordem de primeira aparição.
7. `sha256_hex` usa `sha2::Sha256` e formata cada byte com `format!("{byte:02x}")`.

`ConfigView.degraded` começa `false` e `note` `None`; a camada IPC os preenche quando o schema estiver degradado. `target_path` é `target.path.to_string_lossy().into_owned()`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (11 testes: 4 da Task 1 + 7 novos).

- [ ] **Step 5: Commit**

```bash
git add crates/lutris-core/src/settings.rs crates/lutris-core/src/lib.rs crates/lutris-core/Cargo.toml crates/lutris-core/tests/settings.rs
git commit -m "feat(core): add config scopes, provenance and ConfigView"
```
---

## Task 3: Escrita atômica com modo, backup e `fsync` de diretório

**Files:**
- Modify: `crates/lutris-core/src/config.rs`
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Consumes: `atomic_write_with_backup(target, content, backup_dir)`.
- Produces:
  - mesma assinatura, agora preservando modo, backup `0600` e sincronizando o diretório;
  - `remove_with_backup(target: &Path, backup_dir: &Path) -> Result<Option<PathBuf>>`.

- [ ] **Step 1: Write the failing tests**

```rust
use std::os::unix::fs::PermissionsExt;

#[test]
fn write_preserves_existing_mode_and_creates_0600_backup() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system:\n  gamemode: true\n").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
    let backups = dir.path().join("backups");

    let backup = lutris_core::config::atomic_write_with_backup(
        &target,
        b"system:\n  gamemode: false\n",
        &backups,
    )
    .unwrap()
    .unwrap();

    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert_eq!(
        std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::read_to_string(&backup).unwrap(),
        "system:\n  gamemode: true\n"
    );
}

#[test]
fn new_file_is_created_0600() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    let backups = dir.path().join("backups");

    let backup = lutris_core::config::atomic_write_with_backup(
        &target,
        b"system:\n  gamemode: true\n",
        &backups,
    )
    .unwrap();

    assert!(backup.is_none());
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn write_to_readonly_directory_fails_and_preserves_original() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system:\n  gamemode: true\n").unwrap();
    let backups = dir.path().join("backups");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).unwrap();

    let result = lutris_core::config::atomic_write_with_backup(
        &target,
        b"system:\n  gamemode: false\n",
        &backups,
    );

    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "system:\n  gamemode: true\n"
    );
}

#[test]
fn remove_with_backup_copies_0600_then_removes() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system: {}\n").unwrap();
    let backups = dir.path().join("backups");

    let backup = lutris_core::config::remove_with_backup(&target, &backups)
        .unwrap()
        .unwrap();

    assert!(!target.exists());
    assert_eq!(
        std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "system: {}\n");
    assert!(lutris_core::config::remove_with_backup(&target, &backups)
        .unwrap()
        .is_none());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings write_ remove_`
Expected: FAIL — `remove_with_backup` não existe; modo/backup ainda não são `0600`.

- [ ] **Step 3: Implement**

Em `atomic_write_with_backup`:
- leia `target.metadata().permissions().mode() & 0o777` antes; use `0o600` se o arquivo não existir;
- crie o backup com `std::fs::copy` e depois `set_permissions(0o600)`;
- crie o temporário com `OpenOptions::new().write(true).create_new(true).mode(mode)`, escreva, `sync_all`, aplique `set_permissions(mode)` (o umask pode reduzir o modo) e renomeie;
- depois do `rename`, abra o diretório pai com `std::fs::File::open` e `sync_all()`.

Adicione `remove_with_backup` com a mesma lógica de nome/timestamp do backup (`<file>.<stamp>.bak`), `0600`, `remove_file` e `fsync` do diretório pai. Se o alvo não existir, devolva `Ok(None)`.

Mantenha `restore_backup` como está (coberto pelos testes atuais); o undo usará `atomic_write_with_backup`/`remove_with_backup`, não `restore_backup`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (todos os testes de view + 4 novos).

- [ ] **Step 5: Commit**

```bash
git add crates/lutris-core/src/config.rs crates/lutris-core/tests/settings.rs
git commit -m "feat(core): preserve mode and fsync config writes"
```

---

## Task 4: Aplicar mudanças + journal

**Files:**
- Modify: `crates/lutris-core/src/settings.rs`
- Modify: `crates/lutris-core/src/error.rs`
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Consumes: `build_view`, `atomic_write_with_backup`, `sha256_hex`.
- Produces:
  - `apply_changes(target: &ConfigTarget, changes: &[ConfigChange], expected_hash: &str, journal_path: &Path, backup_dir: &Path, guard: impl FnOnce() -> Result<()>) -> Result<JournalEntry>`
  - `append_journal(path: &Path, entry: &JournalEntry) -> Result<()>`
  - `scope_key(scope: &ConfigScope) -> String`
- Erros novos: `ConfigStale`, `ConfigSymlink`, `ConfigLocked`, `ConfigNotFound`, `SchemaUnavailable`, `LutrisRunningConfig` (com códigos estáveis `config_stale`, `config_symlink`, `config_locked`, `config_not_found`, `schema_unavailable`, `lutris_running_config`).

- [ ] **Step 1: Write the failing tests**

```rust
use lutris_core::error::LutrisError;
use lutris_core::settings::{apply_changes, ConfigChange};

fn game_target(root: &std::path::Path) -> lutris_core::settings::ConfigTarget {
    lutris_core::settings::ConfigTarget {
        scope: lutris_core::settings::ConfigScope::Game { game_id: 1 },
        path: root.join("games/alpha.yml"),
        level: lutris_core::settings::ConfigLevel::Game,
        runner: Some("wine".into()),
        runner_path: Some(root.join("runners/wine.yml")),
        system_path: root.join("system.yml"),
        sections: vec!["game".into(), "wine".into(), "system".into()],
    }
}

fn change(section: &str, key: &str, value: serde_json::Value) -> ConfigChange {
    ConfigChange {
        section: section.into(),
        key: key.into(),
        subkey: None,
        value: Some(value),
        remove: false,
    }
}

fn hash_of(path: &std::path::Path) -> String {
    lutris_core::settings::sha256_hex(&std::fs::read(path).unwrap_or_default())
}

#[test]
fn game_change_only_touches_game_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system:\n  gamemode: true\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine:\n  dxvk: true\n").unwrap();
    std::fs::write(
        root.join("games/alpha.yml"),
        "game:\n  exe: alpha.exe\nwine:\n  version: GE\n",
    )
    .unwrap();

    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");
    let before_system = std::fs::read(root.join("system.yml")).unwrap();
    let before_runner = std::fs::read(root.join("runners/wine.yml")).unwrap();

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--fullscreen"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();

    assert_eq!(std::fs::read(root.join("system.yml")).unwrap(), before_system);
    assert_eq!(
        std::fs::read(root.join("runners/wine.yml")).unwrap(),
        before_runner
    );
    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert_eq!(game["game"]["args"], "--fullscreen");
}

#[test]
fn apply_preserves_installer_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(
        root.join("games/alpha.yml"),
        "script:\n  installer: x\nname: Alpha\nslug: alpha\nversion: 1\nyear: 2020\ngame:\n  exe: alpha.exe\n",
    )
    .unwrap();

    let target = game_target(root);
    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert_eq!(game["script"]["installer"], "x");
    assert_eq!(game["name"], "Alpha");
    assert_eq!(game["slug"], "alpha");
    assert_eq!(game["version"], 1);
    assert_eq!(game["year"], 2020);
    assert_eq!(game["game"]["args"], "--x");
}

#[test]
fn env_subkey_and_overrides_map_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);

    apply_changes(
        &target,
        &[
            ConfigChange {
                section: "system".into(),
                key: "env".into(),
                subkey: Some("A".into()),
                value: Some(serde_json::json!("1")),
                remove: false,
            },
            ConfigChange {
                section: "wine".into(),
                key: "overrides".into(),
                subkey: None,
                value: Some(serde_json::json!({"x": "1"})),
                remove: false,
            },
        ],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert_eq!(game["system"]["env"]["A"], "1");
    assert_eq!(game["wine"]["overrides"]["x"], "1");
}

#[test]
fn remove_key_cleans_empty_section() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(
        root.join("games/alpha.yml"),
        "script: {installer: x}\ngame:\n  args: --x\n",
    )
    .unwrap();
    let target = game_target(root);

    apply_changes(
        &target,
        &[ConfigChange {
            section: "game".into(),
            key: "args".into(),
            subkey: None,
            value: None,
            remove: true,
        }],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert!(game["game"].is_null());
    assert_eq!(game["script"]["installer"], "x");
}

#[test]
fn stale_hash_aborts_without_write_or_backup() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    let backups = root.join("backups");
    let journal = root.join("journal.jsonl");

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        "hash-errado",
        &journal,
        &backups,
        || Ok(()),
    );

    assert!(matches!(result, Err(LutrisError::ConfigStale)));
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
    assert!(!journal.exists());
    assert!(!backups.exists() || std::fs::read_dir(&backups).unwrap().next().is_none());
}

#[test]
fn guard_error_aborts_without_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Err(LutrisError::LutrisRunningConfig),
    );

    assert!(matches!(result, Err(LutrisError::LutrisRunningConfig)));
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
}

#[test]
fn symlink_target_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    let real = root.join("real.yml");
    std::fs::write(&real, "game: {}\n").unwrap();
    std::os::unix::fs::symlink(&real, root.join("games/alpha.yml")).unwrap();
    let target = game_target(root);

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    );

    assert!(matches!(result, Err(LutrisError::ConfigSymlink)));
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "game: {}\n");
}

#[test]
fn journal_entry_has_backup_result_hash_and_diff() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);

    let entry = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    assert!(entry.backup.is_some());
    assert!(!entry.created);
    assert_eq!(entry.result_hash, hash_of(&target.path));
    assert_eq!(entry.changes.len(), 1);
    assert_eq!(entry.changes[0].before, Some(serde_json::json!("--old")));
    assert_eq!(entry.changes[0].after, Some(serde_json::json!("--new")));
}

#[test]
fn empty_or_comment_only_file_is_created() {
    for content in ["", "# apenas um comentário\n"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("games")).unwrap();
        std::fs::create_dir_all(root.join("runners")).unwrap();
        std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
        std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
        std::fs::write(root.join("games/alpha.yml"), content).unwrap();
        let target = game_target(root);

        apply_changes(
            &target,
            &[change("game", "args", serde_json::json!("--x"))],
            &hash_of(&target.path),
            &root.join("journal.jsonl"),
            &root.join("backups"),
            || Ok(()),
        )
        .unwrap();

        let game: serde_yaml::Value =
            serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
        assert_eq!(game["game"]["args"], "--x");
    }
}

#[test]
fn readonly_directory_aborts_without_journal_and_preserves_original() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    let journal = root.join("journal.jsonl");

    std::fs::set_permissions(&root.join("games"), std::fs::Permissions::from_mode(0o500)).unwrap();
    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );
    std::fs::set_permissions(&root.join("games"), std::fs::Permissions::from_mode(0o700)).unwrap();

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
    assert!(!journal.exists());
}

#[test]
fn journal_failure_rolls_back_applied_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    // Um diretório no lugar do arquivo de journal faz o append falhar depois do write.
    let journal = root.join("journal-is-a-directory");
    std::fs::create_dir_all(&journal).unwrap();

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings apply_ game_change_`
Expected: FAIL — `apply_changes` e os erros novos não existem.

- [ ] **Step 3: Implement**

**Erros** em `error.rs` (com `code()` correspondente):
- `ConfigStale` — “O arquivo de configuração mudou fora do Deck. Recarregue antes de salvar.”
- `ConfigSymlink` — “O alvo da configuração é um link simbólico; o Deck não substitui o link.”
- `ConfigLocked` — “Outra instância do Deck está gravando configuração. Tente de novo.”
- `ConfigNotFound(String)` — “Configuração não encontrada: {0}”
- `SchemaUnavailable(String)` — “Catálogo de opções indisponível: {0}. Use o YAML bruto.”
- `LutrisRunningConfig` — “O Lutris está aberto. Feche-o para editar a configuração.”

`apply_changes`:
1. `guard()?`.
2. Se `target.path` existir, `symlink_metadata(...).file_type().is_symlink()` → `ConfigSymlink`.
3. Leia os bytes (vazio se ausente); compare `sha256_hex` com `expected_hash` (arquivo ausente = hash de `b""`); diferente → `ConfigStale`.
4. Parseie YAML; raiz `Null`/vazia vira `Mapping::new()`; qualquer outra coisa que não seja mapping → `LutrisError::Config`.
5. Para cada change: `target.sections` precisa conter `change.section`; crie/obtenha o mapping; se `subkey`, o valor da chave precisa ser mapping (ou ausente) e set/remove a subchave; senão set/remove a chave. Registre `before`/`after` em `JournalChange`.
6. Remova mapas vazios das seções tocadas; não toque em outras seções.
7. Serialize com `serde_yaml::to_string` e garanta newline final.
8. `atomic_write_with_backup(&target.path, bytes, backup_dir)`. Guarde `before_bytes` (lidos no passo 3) e `created` (se o arquivo existia).
9. Monte `JournalEntry` (`id` = nanos + contador atômico; `at` = `Utc::now().timestamp()`; `scope` = `scope_key`; `target_path`; `kind: "apply"`; `changes`; `backup`; `created: !existed`; `result_hash` = hash dos bytes escritos; `undoes: None`).
10. `append_journal` (create/append, `0600`, `sync_all` + fsync do diretório pai depois de criar). **Se o journal falhar, reverta o alvo** antes de devolver erro: se `created`, `remove_with_backup(&target.path, backup_dir)`; senão `atomic_write_with_backup(&target.path, &before_bytes, backup_dir)`. Se o rollback também falhar, devolva `LutrisError::Config(format!("journal falhou: {journal_error}; rollback falhou: {rollback_error}"))`. Só devolva `Ok` depois de anexar a entrada; assim `Err` continua significando “nada mudou”.
11. Devolva a entry.

`append_journal` cria o diretório pai, abre com `OpenOptions::new().create(true).append(true).mode(0o600)`, serializa uma linha JSON + `\n`, escreve e `sync_all`. Depois do open, `set_permissions(0o600)` best-effort para arquivos já existentes. Se o arquivo foi criado agora, faça `File::open(parent)?.sync_all()` para tornar durável a entrada de diretório.

`scope_key`: `system`, `runner:<slug>`, `game:<id>`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (todos os testes de view/escrita + 11 novos).

- [ ] **Step 5: Commit**

```bash
git add crates/lutris-core/src/settings.rs crates/lutris-core/src/error.rs crates/lutris-core/tests/settings.rs
git commit -m "feat(core): apply config changes with journal and guards"
```

---

## Task 5: Undo, histórico e YAML bruto

**Files:**
- Modify: `crates/lutris-core/src/settings.rs`
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Consumes: `apply_changes`, `append_journal`, `atomic_write_with_backup`, `remove_with_backup`, `sha256_hex`.
- Produces:
  - `read_journal(path: &Path, target_path: &str) -> Result<Vec<JournalEntry>>`
  - `undo_last(target: &ConfigTarget, journal_path: &Path, backup_dir: &Path, guard: impl FnOnce() -> Result<()>) -> Result<JournalEntry>`
  - `read_raw(target: &ConfigTarget) -> Result<RawConfig>`
  - `save_raw(target: &ConfigTarget, text: &str, expected_hash: &str, journal_path: &Path, backup_dir: &Path, guard: impl FnOnce() -> Result<()>) -> Result<JournalEntry>`

- [ ] **Step 1: Write the failing tests**

```rust
use lutris_core::settings::{read_journal, read_raw, save_raw, undo_last};

#[test]
fn undo_restores_previous_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");
    let before = std::fs::read(&target.path).unwrap();

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();

    assert_eq!(std::fs::read(&target.path).unwrap(), before);
    let entries = read_journal(&journal, &target.path.to_string_lossy()).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].kind, "apply");
    assert_eq!(entries[1].kind, "undo");
    assert_eq!(entries[1].undoes.as_deref(), Some(entries[0].id.as_str()));
}

#[test]
fn undo_of_created_file_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    assert!(target.path.exists());
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();
    assert!(!target.path.exists());
    assert!(std::fs::read_dir(&backups).unwrap().next().is_some());
}

#[test]
fn undo_refuses_after_external_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    std::fs::write(&target.path, "game:\n  args: externo\n").unwrap();

    let result = undo_last(&target, &journal, &backups, || Ok(()));
    assert!(matches!(result, Err(LutrisError::ConfigStale)));
    assert_eq!(
        std::fs::read_to_string(&target.path).unwrap(),
        "game:\n  args: externo\n"
    );
}

#[test]
fn undo_skips_already_undone_entries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(&target, &[change("game", "a", serde_json::json!(1))], &hash_of(&target.path), &journal, &backups, || Ok(())).unwrap();
    apply_changes(&target, &[change("game", "b", serde_json::json!(2))], &hash_of(&target.path), &journal, &backups, || Ok(())).unwrap();
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert!(game["game"]["a"].is_null());
    assert!(game["game"]["b"].is_null());
    let entries = read_journal(&journal, &target.path.to_string_lossy()).unwrap();
    assert_eq!(entries.iter().filter(|e| e.kind == "undo").count(), 2);
}

#[test]
fn read_journal_skips_malformed_lines() {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal.jsonl");
    let valid = r#"{"id":"1","at":1,"scope":"system","targetPath":"/x","kind":"apply","changes":[],"backup":null,"created":false,"resultHash":"h","undoes":null}"#;
    std::fs::write(
        &journal,
        format!("{valid}\nnao-e-json\n{valid}\n"),
    )
    .unwrap();

    let entries = read_journal(&journal, "/x").unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(read_journal(&journal, "/outro").unwrap().len(), 0);
}

#[test]
fn undo_refuses_when_file_was_deleted_externally() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    std::fs::remove_file(&target.path).unwrap();

    let result = undo_last(&target, &journal, &backups, || Ok(()));
    assert!(matches!(result, Err(LutrisError::ConfigStale)));
    assert!(!target.path.exists());
}

#[test]
fn raw_round_trip_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    let raw = read_raw(&target).unwrap();
    assert!(raw.exists);
    assert_eq!(raw.text, "game:\n  args: --old\n");

    save_raw(
        &target,
        "game:\n  args: --raw\n",
        &raw.hash,
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    assert_eq!(read_raw(&target).unwrap().text, "game:\n  args: --raw\n");

    undo_last(&target, &journal, &backups, || Ok(())).unwrap();
    assert_eq!(read_raw(&target).unwrap().text, "game:\n  args: --old\n");
}

#[test]
fn raw_invalid_yaml_is_rejected_without_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let raw = read_raw(&target).unwrap();
    let journal = root.join("journal.jsonl");

    let result = save_raw(&target, "game: [", &raw.hash, &journal, &root.join("backups"), || Ok(()));
    assert!(result.is_err());
    assert_eq!(read_raw(&target).unwrap().text, "game: {}\n");
    assert!(!journal.exists());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings undo_ raw_ read_journal_`
Expected: FAIL — funções não existem.

- [ ] **Step 3: Implement**

`read_journal`: lê linha a linha, ignora vazias/JSON inválido, desserializa `JournalEntry`, filtra `target_path`.

`read_raw`: lê o texto (vazio se ausente), `exists`, `hash` (hash de `b""` se ausente), `path`.

`save_raw`:
1. `guard()?`; symlink → `ConfigSymlink`; hash atual ≠ `expected_hash` → `ConfigStale`. Guarde `before_bytes` e `created`.
2. Se o texto não estiver vazio, parseie; raiz precisa ser mapping → senão `LutrisError::Config`.
3. `atomic_write_with_backup`; `JournalEntry` com `kind: "raw"`, `changes: []`, `backup`, `created`, `result_hash`; `append_journal`. Se o journal falhar, reverta como em `apply_changes` (remove se `created`, senão `restore_bytes_atomic` com `before_bytes`, nunca o writer validante) e devolva o erro; `Err` significa “nada mudou”.

`undo_last`:
1. `guard()?`; se `target.path` existir e `symlink_metadata(...).file_type().is_symlink()` → `ConfigSymlink`; `read_journal`; ache a última entry com `kind != "undo"` cujo `id` não aparece em nenhum `undoes`. Se não houver, `LutrisError::Config("não há alteração para desfazer")`. Guarde os bytes/`exists` atuais para rollback.
2. Leia os bytes atuais; se `entry.created` e o arquivo não existir, ou hash atual ≠ `entry.result_hash`, → `ConfigStale`.
3. Se `entry.created`: `remove_with_backup`; `result_hash` = hash de `b""`; `backup` = backup da remoção; `created = true`.
4. Senão: exija `entry.backup`; `backup_current(&target.path, backup_dir)?` (backup de segurança do estado atual, `0600`+fsync); `restore_backup(&entry.backup, &target.path)?` (bytes exatos, sem validação YAML); `result_hash` = hash dos bytes restaurados; `backup` = safety; `created = false`.
5. Anexe entry `kind: "undo"`, `changes: []`, `undoes: Some(entry.id)`, `result_hash`, `backup`. Se o journal falhar, restaure o estado pré-undo (se existia, reescreva os bytes guardados; senão remova) e devolva o erro; devolva a entry só depois do journal.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: PASS (todos os testes anteriores + 8 novos).

- [ ] **Step 5: Commit**

```bash
git add crates/lutris-core/src/settings.rs crates/lutris-core/tests/settings.rs
git commit -m "feat(core): add undo, history and raw YAML"
```
---

## Task 6: Catálogo dinâmico do Lutris + cache

**Files:**
- Create: `crates/lutris-core/src/schema.py`
- Create: `crates/lutris-core/src/schema.rs`
- Modify: `crates/lutris-core/src/lib.rs` (exportar `schema`)
- Modify: `crates/lutris-core/src/env.rs` (allowlist `LD_LIBRARY_PATH`, `GI_TYPELIB_PATH`)
- Modify: `crates/lutris-core/Cargo.toml` (`wait-timeout = "0.2"`)
- Test: `crates/lutris-core/tests/schema.rs` (novo)

**Interfaces:**
- Produces:
  - `SchemaResponse { schema_version, lutris_version, generated_at, degraded, reason, system, system_defaults, system_defaults_by_runner, runners }`
  - `RunnerSchema { slug, label, game, runner, error }`
  - `schema_candidates(paths: &LutrisPaths, db_runners: &[String]) -> Vec<String>`
  - `parse_schema_json(json: &str) -> Result<SchemaResponse>`
  - `extract_schema(paths: &LutrisPaths, runners: &[String]) -> Result<SchemaResponse>`
  - `load_or_extract(paths: &LutrisPaths, db_runners: &[String], force: bool, cache_path: &Path) -> SchemaResponse`
  - `load_with_extractor(paths: &LutrisPaths, db_runners: &[String], force: bool, cache_path: &Path, extractor: impl FnOnce(&[String]) -> Result<SchemaResponse>) -> SchemaResponse`
  - `degraded_schema(runners: &[String], reason: &str) -> SchemaResponse`
- Consumes: `LutrisPaths`, `LutrisCli`, `env::apply`, `sha256_hex` (não obrigatório aqui).

- [ ] **Step 1: Write the failing tests**

```rust
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use lutris_core::paths::LutrisPaths;
use lutris_core::schema::{
    load_with_extractor, parse_schema_json, schema_candidates, SchemaResponse,
};

const FIXTURE: &str = r#"{
  "ok": true,
  "lutrisVersion": "0.5.22",
  "system": [
    {
      "section": "system",
      "option": "gamemode",
      "kind": "bool",
      "label": "Habilitar o Feral GameMode",
      "help": "",
      "group": "Sistema",
      "default": true,
      "choices": null,
      "advanced": false,
      "dynamicDefault": false,
      "dynamicChoices": false
    }
  ],
  "systemDefaults": {"gamemode": true},
  "systemDefaultsByRunner": {"wine": {"gamemode": false}},
  "runners": [
    {
      "slug": "wine",
      "label": "Wine",
      "game": [],
      "runner": [
        {
          "section": "wine",
          "option": "dxvk",
          "kind": "bool",
          "label": "Habilitar DXVK",
          "help": "",
          "group": "Gráficos",
          "default": true,
          "choices": null,
          "advanced": false,
          "dynamicDefault": false,
          "dynamicChoices": false
        }
      ],
      "error": null
    },
    {
      "slug": "linux",
      "label": "Linux",
      "game": [],
      "runner": [],
      "error": null
    }
  ]
}"#;

fn paths_at(root: &std::path::Path) -> LutrisPaths {
    LutrisPaths {
        data_dir: root.to_path_buf(),
        config_dir: Some(root.join("config")),
        db_path: root.join("pga.db"),
        games_dir: Some(root.join("games")),
        runners_dir: Some(root.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: Some(root.join("config/system.yml")),
        flatpak: false,
    }
}

fn fixture_response() -> SchemaResponse {
    parse_schema_json(FIXTURE).unwrap()
}

#[test]
fn parses_translated_schema_and_defaults_by_runner() {
    let parsed = fixture_response();
    assert_eq!(parsed.system[0].label, "Habilitar o Feral GameMode");
    assert_eq!(parsed.system[0].section, "system");
    assert_eq!(parsed.system[0].group, "Sistema");
    assert_eq!(parsed.system_defaults["gamemode"], serde_json::json!(true));
    assert_eq!(
        parsed.system_defaults_by_runner["wine"]["gamemode"],
        serde_json::json!(false)
    );
    assert_eq!(parsed.runners[0].runner[0].section, "wine");
    assert_eq!(parsed.runners[0].runner[0].label, "Habilitar DXVK");
    assert!(!parsed.degraded);
}

#[test]
fn candidates_are_union_sorted_and_always_include_wine_and_linux() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    std::fs::create_dir_all(root.join("runners/pcsx2")).unwrap();
    std::fs::create_dir_all(root.join("config/runners")).unwrap();
    std::fs::write(root.join("config/runners/rpcs3.yml"), "rpcs3: {}\n").unwrap();
    let paths = paths_at(root);

    let candidates = schema_candidates(&paths, &["wine".into(), "linux".into()]);
    assert_eq!(candidates, vec!["linux", "pcsx2", "rpcs3", "wine"]);
}

#[test]
fn cache_round_trips_and_extractor_failure_is_degraded() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    let paths = paths_at(root);
    let cache = root.join("cache/schema.json");
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));

    let first = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(!first.degraded);
    assert!(cache.exists());
    assert_eq!(
        std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let second = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(!second.degraded);

    let failed = load_with_extractor(&paths, &["wine".into()], true, &cache, |_| {
        Err(lutris_core::LutrisError::Config("python falhou".into()))
    });
    assert!(failed.degraded);
    assert!(failed
        .runners
        .iter()
        .any(|runner| runner.slug == "wine" && runner.error.is_some()));
}

#[test]
fn corrupt_cache_is_ignored_and_reextracted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let paths = paths_at(root);
    let cache = root.join("cache/schema.json");
    std::fs::write(&cache, "isto não é JSON").unwrap();

    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let response = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };

    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(!response.degraded);
}

#[test]
fn stale_schema_version_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let paths = paths_at(root);
    let cache = root.join("cache/schema.json");
    let mut stale = fixture_response();
    stale.schema_version = 0;
    std::fs::write(&cache, serde_json::to_string(&stale).unwrap()).unwrap();

    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let response = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };

    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(response.schema_version, lutris_core::schema::SCHEMA_VERSION);
}

#[test]
fn runner_error_does_not_drop_other_runners() {
    let json = FIXTURE.replace(
        r#""runners": ["#,
        r#""runners": [{"slug":"broken","label":"Broken","game":[],"runner":[],"error":"falhou"},"#,
    );
    let parsed = parse_schema_json(&json).unwrap();
    assert_eq!(parsed.runners.len(), 3);
    assert_eq!(parsed.runners[0].error.as_deref(), Some("falhou"));
    assert_eq!(parsed.runners[1].slug, "wine");
    assert_eq!(parsed.runners[2].slug, "linux");
}

#[test]
#[ignore = "smoke real: exige Lutris instalado"]
fn real_schema_has_system_and_wine_options() {
    let paths = LutrisPaths::discover();
    let response = lutris_core::schema::extract_schema(&paths, &["wine".into(), "linux".into()])
        .expect("extração real");
    assert!(response.system.len() >= 30, "sistema: {}", response.system.len());
    let wine = response.runners.iter().find(|r| r.slug == "wine").unwrap();
    assert!(wine.runner.len() >= 20, "wine: {}", wine.runner.len());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test schema`
Expected: FAIL — módulo não existe.

- [ ] **Step 3: Implement `schema.rs`**

Tipos:

```rust
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SchemaResponse {
    pub schema_version: u32,
    pub lutris_version: Option<String>,
    pub generated_at: i64,
    pub degraded: bool,
    pub reason: Option<String>,
    pub system: Vec<OptionDef>,
    pub system_defaults: BTreeMap<String, Value>,
    pub system_defaults_by_runner: BTreeMap<String, BTreeMap<String, Value>>,
    pub runners: Vec<RunnerSchema>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunnerSchema {
    pub slug: String,
    pub label: String,
    pub game: Vec<OptionDef>,
    pub runner: Vec<OptionDef>,
    pub error: Option<String>,
}
```

`parse_schema_json` desserializa um `SchemaPayload` interno (`ok`, `lutris_version`, `system`, `system_defaults`, `system_defaults_by_runner`, `runners`) com `serde(rename_all = "camelCase")`; se `ok == false`, devolve `LutrisError::SchemaUnavailable` com o erro. Preenche `schema_version = SCHEMA_VERSION`, `generated_at = Utc::now().timestamp()`, `degraded = false`, `reason = None`.

`schema_candidates`:
- união de `db_runners`, nomes de subpastas de `paths.runners_dir`, stems de `config_root/runners/*.yml`, mais `wine` e `linux`;
- filtra `is_valid_runner_slug`; ordena e deduplica.

`load_with_extractor`:
1. `candidates = schema_candidates(paths, db_runners)`.
2. `lutris_version = LutrisCli::detect(paths).ok().and_then(|cli| cli.version())`.
3. Se `!force`, leia o cache; se `serde_json::from_str::<SchemaResponse>` funcionar e `cache_is_valid(&cached, lutris_version.as_deref(), &candidates)`, devolva.
4. Chame `extractor(&candidates)`; em `Ok(mut response)`, preencha `schema_version`, `generated_at`, `degraded=false`, `reason=None` e sempre prefira a versão detectada pelo CLI: `response.lutris_version = lutris_version.clone().or(response.lutris_version)`. Assim o cache não invalida à toa quando o JSON do Python traz outra versão. Grave o cache com um helper local `write_cache(path, bytes)` (temp + rename + 0600 + fsync), não com `atomic_write_with_backup` — o cache não é config do Lutris. Se a gravação do cache falhar, ignore e devolva a response.
5. Em `Err(error)`, devolva `SchemaResponse` degradada: `system: vec![]`, defaults vazios, `runners` = candidatos com `label = slug`, `game/runner` vazios, `error = Some(error.to_string())`, `degraded: true`, `reason: Some(...)`, `generated_at`, `schema_version`.

`cache_is_valid`: `schema_version == SCHEMA_VERSION`; se a versão atual do Lutris for conhecida (`Some`), ela precisa ser igual à do cache (se o cache tiver `None`, invalide); se a versão atual for `None`, não invalide só por isso; e os slugs dos runners (ordenados) precisam ser iguais a `candidates` (já ordenados). Compare conjuntos ordenados, não a ordem do JSON.

`extract_schema`:
- `let cli = LutrisCli::detect(paths)?;`
- Monte o comando:
  - `LutrisCli::Native(_)`: `Command::new("python3")`.
  - `LutrisCli::Flatpak`: `Command::new("flatpak")` com `["run", "--command=python3", "net.lutris.Lutris"]`.
- Args: `-I`, `-c`, `SCHEMA_PY`, `--`, cada runner.
- `env::apply(&mut command)`; `stdin(Stdio::null())`, `stdout(Stdio::piped())`, `stderr(Stdio::null())`.
- `spawn`; **leia o stdout em uma thread** antes de esperar (o JSON do catálogo pode passar do buffer do pipe e travar o filho se ninguém ler): `let mut stdout = child.stdout.take().unwrap(); let reader = std::thread::spawn(move || { let mut buf = String::new(); stdout.read_to_string(&mut buf).map(|_| buf) });`. Então `wait_timeout(Duration::from_secs(20))`; se `None`, `kill`, `wait`, `Err(Config("extração do catálogo excedeu 20 s"))`. O import do Lutris pode demorar; 20 s é o teto, não a expectativa.
- Depois do wait, `reader.join()` e propague erro de leitura; se `!status.success()`, `Err(Config(...))`.
- `parse_schema_json(&stdout)`; preencha `lutris_version` com o CLI se o JSON vier sem.

`SCHEMA_PY` = `include_str!("schema.py")`.

Em `crates/lutris-core/src/env.rs`, acrescente `LD_LIBRARY_PATH` e `GI_TYPELIB_PATH` à `ALLOWED_ENV`. O `python3` que importa o Lutris/Gtk precisa deles quando o Lutris foi iniciado por um wrapper ou Flatpak; o script só lê o catálogo e não inicia jogos.

- [ ] **Step 4: Implement `schema.py`**

Regras exatas:
1. `gettext.bindtextdomain("lutris", "/usr/share/locale"); gettext.textdomain("lutris")` **antes** de importar `lutris` (o Lutris usa `from gettext import gettext as _`; `translation().install()` não traduz esses labels).
2. `gi.require_version("Gtk", "3.0")` antes de importar runners.
3. `from lutris import sysoptions`; `from lutris.runners import import_runner`.
4. Normalize `type`: `choice_with_entry` → `choiceWithEntry`, `choice_with_search` → `choiceWithSearch`, `command_line` → `commandLine`, `multiple_file` → `multipleFile`; os demais ficam como estão.
5. Para cada opção, emita `section` = `"system"` para `sysoptions.system_options`, `"game"` para `game_options`, `<slug>` para `runner_options`. `group` = `raw.get("section")` traduzido, com fallback `"Sistema"`/`"Jogo"`/`"Geral"`.
6. `label` = `raw.get("label") or raw["option"]`; `help` = `raw.get("help") or ""`; `advanced` = `bool(raw.get("advanced", False))`.
7. `default`: se for callable, chame em try/except; se falhar, `null` + `dynamicDefault: true`. `choices`: idem; se falhar, `null` + `dynamicChoices: true`. Normalize choices de `[(label, value), ...]` para `[{"label": str(label), "value": value}, ...]`; valores não-JSON viram `str`.
8. `system_defaults` = `{option: default}` para defaults não nulos; `system_defaults_by_runner[slug]` = defaults de `sysoptions.with_runner_overrides(slug)` (inclui `system_options_override`, ex.: PCSX2 desliga `disable_runtime`). Envolva cada runner em try/except: se `with_runner_overrides` falhar (slug antigo/desconhecido), use uma cópia de `system_defaults` e siga; um runner problemático não pode derrubar o catálogo todo.
9. Para cada runner: `import_runner(slug)`; `game_options`/`runner_options`; `label = getattr(cls, "name", slug)`; em exceção, `{"slug": slug, "label": slug, "game": [], "runner": [], "error": str(e)}` sem derrubar os demais.
10. Os slugs vêm de `sys.argv[1:]`, ignorando o literal `--` que separa a linha de comando (`slugs = [a for a in sys.argv[1:] if a != "--"]`).
11. Monte `payload = {"ok": True, "lutrisVersion": version, "system": [...], "systemDefaults": {...}, "systemDefaultsByRunner": {...}, "runners": [...]}`. Cada opção usa exatamente as chaves `section, option, kind, label, help, group, default, choices, advanced, dynamicDefault, dynamicChoices`; `option` é sempre string. O parser Rust espera esses nomes (camelCase no topo e nas flags) — não misture snake_case.
12. Imprima **somente** o JSON no stdout (`json.dump(payload, sys.stdout, ensure_ascii=False, default=str)`); qualquer log/warning vai para stderr. Se o script falhar antes do JSON, o Rust trata stdout vazio como erro.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test schema`
Expected: PASS (6 testes; o `#[ignore]` não roda).

- [ ] **Step 6: Smoke real (manual, fora do CI)**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test schema real_schema -- --ignored --nocapture`
Expected: PASS com `system >= 30` e `wine >= 20`. Se falhar, rode o script Python manualmente e confira se o stdout tem só JSON.

- [ ] **Step 7: Commit**

```bash
git add crates/lutris-core/src/schema.rs crates/lutris-core/src/schema.py crates/lutris-core/src/lib.rs crates/lutris-core/src/env.rs crates/lutris-core/Cargo.toml crates/lutris-core/tests/schema.rs
git commit -m "feat(core): extract Lutris option schema with cache"
```
---

## Task 7: Resolução de alvo, IPC e lock

**Files:**
- Modify: `crates/lutris-core/src/settings.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `crates/lutris-core/tests/settings.rs`

**Interfaces:**
- Produces (core):
  - `resolve_target(paths: &LutrisPaths, scope: &ConfigScope) -> Result<ConfigTarget>`
  - `read_layers(target: &ConfigTarget) -> Result<ConfigLayers>`
  - `pick_defs(schema: &SchemaResponse, level: ConfigLevel, runner: Option<&str>) -> Vec<OptionDef>`
  - `defaults_for(schema: &SchemaResponse, runner: Option<&str>) -> BTreeMap<String, Value>`
  - `with_config_lock<T>(lock_path: &Path, f: impl FnOnce() -> Result<T>) -> Result<T>`
- Produces (Tauri):
  - `get_config_schema(force?: boolean) -> SchemaResponse`
  - `get_config(scope: ConfigScope) -> ConfigView`
  - `apply_config_changes(scope, changes, expectedHash) -> ConfigApplyResult`
  - `get_raw_config(scope) -> RawConfig`
  - `save_raw_config(scope, text, expectedHash) -> ConfigApplyResult`
  - `get_config_history(scope) -> JournalEntry[]`
  - `undo_last_config(scope) -> ConfigApplyResult`
- Consumes: `Library`, `build_view`, `apply_changes`, `save_raw`, `undo_last`, `read_journal`, `schema::load_or_extract`.

- [ ] **Step 1: Write the failing tests**

```rust
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use lutris_core::paths::LutrisPaths;
use lutris_core::schema::{RunnerSchema, SchemaResponse};
use lutris_core::LutrisError;
use lutris_core::settings::{
    defaults_for, pick_defs, read_layers, resolve_target, with_config_lock, ConfigLevel,
    ConfigScope, OptionDef,
};

fn paths_with_config(root: &Path) -> LutrisPaths {
    let data = root.join("lutris");
    std::fs::create_dir_all(data.join("config/runners")).unwrap();
    std::fs::create_dir_all(data.join("config/games")).unwrap();
    std::fs::create_dir_all(data.join("runners")).unwrap();
    std::fs::write(data.join("config/system.yml"), "system: {}\n").unwrap();
    LutrisPaths {
        data_dir: data.clone(),
        config_dir: Some(data.join("config")),
        db_path: data.join("pga.db"),
        games_dir: Some(data.join("config/games")),
        runners_dir: Some(data.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: Some(data.join("config/system.yml")),
        flatpak: false,
    }
}

fn write_game_db(root: &Path, configpath: Option<&str>) {
    let db = rusqlite::Connection::open(root.join("lutris/pga.db")).unwrap();
    db.execute_batch(
        r#"
        CREATE TABLE games (
            id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT,
            installer_slug TEXT, parent_slug TEXT, platform TEXT, runner TEXT,
            executable TEXT, directory TEXT, updated DATETIME, lastplayed INTEGER,
            installed INTEGER, installed_at INTEGER, year INTEGER, configpath TEXT,
            has_custom_banner INTEGER, has_custom_icon INTEGER,
            has_custom_coverart_big INTEGER, playtime REAL, service TEXT,
            service_id TEXT, discord_id TEXT
        );
        "#,
    )
    .unwrap();
    db.execute(
        "INSERT INTO games (id, name, slug, runner, installed, configpath) VALUES (1, 'Alpha', 'alpha', 'wine', 1, ?1)",
        [configpath],
    )
    .unwrap();
}

fn opt(section: &str, option: &str) -> OptionDef {
    OptionDef {
        section: section.into(),
        option: option.into(),
        kind: "bool".into(),
        label: option.into(),
        help: String::new(),
        group: "Geral".into(),
        default: None,
        choices: None,
        advanced: false,
        dynamic_default: false,
        dynamic_choices: false,
    }
}

fn schema_fixture() -> SchemaResponse {
    SchemaResponse {
        schema_version: 1,
        lutris_version: Some("0.5.22".into()),
        generated_at: 0,
        degraded: false,
        reason: None,
        system: vec![opt("system", "gamemode")],
        system_defaults: [("gamemode".into(), serde_json::json!(true))].into(),
        system_defaults_by_runner: [(
            "wine".into(),
            [("gamemode".into(), serde_json::json!(false))].into(),
        )]
        .into(),
        runners: vec![RunnerSchema {
            slug: "wine".into(),
            label: "Wine".into(),
            game: vec![opt("game", "exe")],
            runner: vec![opt("wine", "dxvk")],
            error: None,
        }],
    }
}

#[test]
fn defaults_for_uses_runner_override() {
    let schema = schema_fixture();
    assert_eq!(
        defaults_for(&schema, Some("wine"))["gamemode"],
        serde_json::json!(false)
    );
    assert_eq!(
        defaults_for(&schema, None)["gamemode"],
        serde_json::json!(true)
    );
}

#[test]
fn pick_defs_for_game_includes_game_runner_and_system() {
    let schema = schema_fixture();
    let defs = pick_defs(&schema, ConfigLevel::Game, Some("wine"));
    let names: Vec<&str> = defs.iter().map(|d| d.option.as_str()).collect();
    assert_eq!(names, vec!["exe", "dxvk", "gamemode"]);
}

#[test]
fn target_for_game_requires_config_path() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    write_game_db(dir.path(), None);

    let result = resolve_target(&paths, &ConfigScope::Game { game_id: 1 });
    assert!(matches!(result, Err(LutrisError::ConfigNotFound(_))));
}

#[test]
fn target_for_game_rejects_path_outside_config_root() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let outside = dir.path().join("outside.yml");
    std::fs::write(&outside, "game: {}\n").unwrap();
    write_game_db(dir.path(), Some(outside.to_str().unwrap()));

    let result = resolve_target(&paths, &ConfigScope::Game { game_id: 1 });
    assert!(matches!(result, Err(LutrisError::InvalidPath(_))));
}

#[test]
fn target_for_game_rejects_database_file_even_inside_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let db = dir.path().join("lutris/pga.db");
    write_game_db(dir.path(), Some(db.to_str().unwrap()));

    let result = resolve_target(&paths, &ConfigScope::Game { game_id: 1 });
    assert!(matches!(result, Err(LutrisError::InvalidPath(_))));
}

#[test]
fn system_target_accepts_discovered_data_dir_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut paths = paths_with_config(dir.path());
    let data_system = dir.path().join("lutris/system.yml");
    std::fs::write(&data_system, "system: {}\n").unwrap();
    paths.system_yml = Some(data_system.clone());

    let target = resolve_target(&paths, &ConfigScope::System).unwrap();
    assert_eq!(target.path, std::fs::canonicalize(&data_system).unwrap());
}

#[test]
fn target_for_game_uses_only_game_file_and_runner_sections() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let game = dir.path().join("lutris/config/games/alpha.yml");
    std::fs::write(&game, "game: {}\n").unwrap();
    write_game_db(dir.path(), Some(game.to_str().unwrap()));

    let target = resolve_target(&paths, &ConfigScope::Game { game_id: 1 }).unwrap();
    assert_eq!(target.level, ConfigLevel::Game);
    assert_eq!(target.path, std::fs::canonicalize(&game).unwrap());
    assert_eq!(target.runner.as_deref(), Some("wine"));
    assert_eq!(target.sections, vec!["game", "wine", "system"]);
    assert!(target.system_path.ends_with("config/system.yml"));
}

#[test]
fn read_layers_hashes_missing_file_as_empty() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let target = resolve_target(&paths, &ConfigScope::Runner { runner: "wine".into() }).unwrap();
    let layers = read_layers(&target).unwrap();
    assert!(!layers.exists);
    assert_eq!(layers.hash, lutris_core::settings::sha256_hex(b""));
}

#[test]
fn with_config_lock_rejects_second_writer() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("config.lock");
    let result = with_config_lock(&lock, || with_config_lock(&lock, || Ok(())));
    assert!(matches!(result, Err(LutrisError::ConfigLocked)));
}

#[test]
fn lock_file_is_0600() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("config.lock");
    with_config_lock(&lock, || Ok(())).unwrap();
    assert_eq!(
        std::fs::metadata(&lock).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings`
Expected: FAIL — funções não existem.

- [ ] **Step 3: Implement the core functions**

`resolve_target`:
- `System`: `path = system_yml_target()`; exija `path.file_name() == Some("system.yml")` e `ensure_inside_any(&config_roots(paths), &path)`; `level = System`; `runner = None`; `runner_path = None`; `system_path = path.clone()`; `sections = ["system"]`.
- `Runner`: valide o slug; `path = runner_config_target(runner)`; exija que o pai termine em `runners` e `ensure_inside(paths.config_root(), &path)`; `system_path = system_yml_target()` com a mesma validação do escopo System; `runner_path = Some(path.clone())`; `sections = [runner, "system"]`.
- `Game`: `Library::open(paths.clone())?.game(id)?`; `config_path` obrigatório → `ConfigNotFound`; `path = ensure_inside_any(&game_roots(paths), Path::new(config_path))`; `runner = game.runner`; `runner_path = runner.and_then(|r| paths.runner_config_target(r)).and_then(|p| ensure_inside(paths.config_root(), &p).ok())`; `system_path` validado como no escopo System; `sections = ["game", runner?, "system"]`.
- `config_roots(paths)` = `[paths.config_root(), paths.data_dir.clone()]`; usado só para `system.yml` (o arquivo pode legitimamente morar no data dir quando `config_dir` existe).
- `game_roots(paths)` = `[paths.games_dir, Some(config_root/games), Some(data_dir/games)]` deduplicado e existente/possível; `ensure_inside_any` exige que o `config_path` esteja sob uma pasta `games/`, não apenas sob `config_root` — assim um `configpath` malicioso apontando para `pga.db` é recusado.
- `ensure_inside_any(roots: &[PathBuf], path: &Path)`:
  - se `path` existe, primeiro `symlink_metadata(path)`; se `file_type().is_symlink()` → `LutrisError::ConfigSymlink` (não resolva o link);
  - então `canonicalize(path)` e `canonicalize` de cada root; exija `starts_with` de pelo menos um; devolva o canônico;
  - se não existe, rejeite `Component::ParentDir` e exija `path.starts_with(root)` de pelo menos um; devolva o path.
  - qualquer outra falha → `LutrisError::InvalidPath`.
- `ensure_inside(root, path)` = açúcar para `ensure_inside_any(std::slice::from_ref(root), path)`.

`read_layers`: use um helper `load_mapping(path)` que devolve `Mapping::new()` para arquivo ausente/vazio/`Null` e erro se a raiz não for mapa. Preencha `local`, `runner` (se `runner_path` existir), `system`; `exists`/`hash` do arquivo local.

`pick_defs`:
- `System` → `schema.system`.
- `Runner` → runner do schema (`runner.runner`) + `schema.system`.
- `Game` → runner do schema (`runner.game` + `runner.runner`) + `schema.system`; runner desconhecido → só `schema.system`.

`defaults_for`: clone `schema.system_defaults`; se `runner` existir em `system_defaults_by_runner`, faça `extend` (o default do runner vence).

`with_config_lock`: crie o diretório pai (`create_dir_all`), abra `OpenOptions::new().create(true).read(true).write(true).mode(0o600)`, aplique `set_permissions(0o600)` best-effort, `libc::flock(fd, LOCK_EX | LOCK_NB)`; `EWOULDBLOCK` → `ConfigLocked`; rode `f`. O drop do arquivo libera o lock.

- [ ] **Step 4: Implement the Tauri commands**

Em `AppState`, adicione `schema: Mutex<Option<SchemaResponse>>` e inicialize com `Mutex::new(None)` no `setup`.

Helpers em `src-tauri/src/lib.rs`:
- `fn db_runners(paths: &LutrisPaths) -> Vec<String>`: `Library::open(paths.clone()).and_then(|lib| lib.games()).map(|games| games.into_iter().filter_map(|g| g.runner).collect()).unwrap_or_default()`.
- `fn schema_cache_path() -> PathBuf` = `LutrisPaths::deck_cache_dir().join("lutris-schema.json")`.
- `fn journal_path() -> PathBuf` = `LutrisPaths::deck_data_dir().join("config-journal.jsonl")`.
- `fn config_backup_dir() -> PathBuf` = `LutrisPaths::deck_data_dir().join("backups/config")`.
- `fn config_lock_path() -> PathBuf` = `LutrisPaths::deck_cache_dir().join("config.lock")`.
- `fn ensure_schema(app: &AppHandle, paths: &LutrisPaths, force: bool) -> SchemaResponse`: lock `state.schema`; se `!force` e houver cache em memória, clone; senão `schema::load_or_extract(paths, &db_runners(paths), force, &schema_cache_path())`, guarde e devolva. Segurar o mutex durante a extração serializa chamadas concorrentes.
- `fn build_config_view(app: &AppHandle, paths: &LutrisPaths, scope: &ConfigScope) -> Result<ConfigView>`: `ensure_schema(app, paths, false)`; `resolve_target`; `read_layers`; `pick_defs`; `defaults_for`; `build_view`; `view.degraded = schema.degraded; view.note = schema.reason.clone()`.
- `fn write_guard(paths: &LutrisPaths) -> Result<()>`: `if paths.lutris_running() { Err(LutrisError::LutrisRunningConfig) } else { Ok(()) }`.

Comandos:
- `get_config_schema(app, force: Option<bool>)`: clone paths; `spawn_blocking(move || ensure_schema(&app, &paths, force.unwrap_or(false)))`; em `JoinError`, devolva `schema::degraded_schema(&[], "tarefa do schema falhou")`.
- `get_config(app, scope)`: clone paths; `spawn_blocking(move || build_config_view(&app, &paths, &scope))`; propague o `Result`.
- `apply_config_changes(app, scope, changes, expected_hash)`: resolva o target; `with_config_lock(&config_lock_path(), || apply_changes(..., || write_guard(&paths)))`; reconstrua a view; devolva `ConfigApplyResult { entry, view }`.
- `get_raw_config(app, scope)`: `read_raw(&resolve_target(...)?)`.
- `save_raw_config(app, scope, text, expected_hash)`: lock + guard + `save_raw` + view.
- `get_config_history(app, scope)`: `read_journal(&journal_path(), &target.path.to_string_lossy())`.
- `undo_last_config(app, scope)`: lock + guard + `undo_last` + view.
- Adicione todos ao `invoke_handler`.

`get_config_schema`/`get_config` são `async`; os comandos de escrita são síncronos (a escrita é rápida). O `spawn_blocking` não pode capturar `State<'_>`; capture `AppHandle` e `LutrisPaths` clonados.

- [ ] **Step 5: Run tests and build**

Run:
```bash
cargo test --manifest-path crates/lutris-core/Cargo.toml --test settings
cargo test --manifest-path crates/lutris-core/Cargo.toml
cargo build --manifest-path src-tauri/Cargo.toml
```
Expected: PASS e build sem warnings novos.

- [ ] **Step 6: Commit**

```bash
git add crates/lutris-core/src/settings.rs crates/lutris-core/tests/settings.rs src-tauri/src/lib.rs
git commit -m "feat: resolve config targets and expose config IPC"
```
---

## Task 8: Ajustes do Deck + mapeamento de controle

**Files:**
- Create: `src-tauri/src/deck_settings.rs`
- Modify: `src-tauri/src/gamepad.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml` (dev-dependency `tempfile = "3"` para os testes de `deck_settings`)
- Test: `src-tauri/src/deck_settings.rs` (`#[cfg(test)]`)

**Interfaces:**
- Produces:
  - `DeckSettings { version, controller, behavior }`
  - `ControllerMap { confirm, back, context, secondary, menu, view, lb, rb, lt, rt }`
  - `BehaviorSettings { confirmDestructive, reduceMotion }`
  - `PhysicalButton` (`South`, `East`, `North`, `West`, `Start`, `Select`, `Lb`, `Rb`, `Lt`, `Rt`)
  - `default_settings() -> DeckSettings`
  - `load_from(path: &Path) -> DeckSettings`
  - `save_to(path: &Path, settings: &DeckSettings) -> Result<DeckSettings>`
  - `settings_path() -> PathBuf`
  - `validate_settings(&DeckSettings) -> Result<()>`
  - `physical_of(button: gilrs::Button) -> Option<PhysicalButton>`
  - `map_button(button: gilrs::Button, map: &ControllerMap) -> Option<(&'static str, PhysicalButton)>`
  - `GamepadMessage::Button { button: String, physical: PhysicalButton }`

- [ ] **Step 1: Write the failing tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use gilrs::Button;

    #[test]
    fn defaults_round_trip_and_conflict_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = default_settings();
        save_to(&path, &settings).unwrap();
        assert_eq!(load_from(&path), settings);

        let mut conflict = settings.clone();
        conflict.controller.back = conflict.controller.confirm;
        assert!(validate_settings(&conflict).is_err());
    }

    #[test]
    fn remap_swaps_actions() {
        let mut map = default_settings().controller;
        map.confirm = PhysicalButton::East;
        map.back = PhysicalButton::South;
        assert_eq!(
            map_button(Button::South, &map),
            Some(("back", PhysicalButton::South))
        );
        assert_eq!(
            map_button(Button::East, &map),
            Some(("confirm", PhysicalButton::East))
        );
    }

    #[test]
    fn guide_is_not_remappable() {
        let map = default_settings().controller;
        assert_eq!(physical_of(Button::Mode), None);
        assert_eq!(map_button(Button::Mode, &map), None);
    }

    #[test]
    fn settings_file_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_to(&path, &default_settings()).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib deck`
Expected: FAIL — módulo não existe.

- [ ] **Step 3: Implement `deck_settings.rs`**

- Em `src-tauri/Cargo.toml`, adicione `[dev-dependencies] tempfile = "3"` (os testes de `deck_settings` usam `tempdir`). Não é dependência de runtime.
- `settings_path()` = `dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("lutris-deck/settings.json")`.
- `load_deck_settings()` = `load_from(&settings_path())`.
- `save_deck_settings(settings)` = `save_to(&settings_path(), settings)`.
- `load_from`: leia o arquivo; se não existir, JSON inválido ou `validate_settings` falhar, devolva `default_settings()` (não sobrescreva o arquivo). O primeiro `save_to` faz backup do arquivo existente em `settings.json.bak` `0600`.
- `save_to`: `validate_settings`; crie o diretório pai; se o arquivo existir, copie para `.bak` e `set_permissions(0o600)`; escreva um temporário no mesmo diretório com `OpenOptions::new().write(true).create_new(true).mode(0o600)`, `serde_json::to_vec_pretty`, `sync_all`, `set_permissions(0o600)`, `rename`, `fsync` do diretório; devolva `settings.clone()`.
- `validate_settings`: `version == 1`; colete os 10 físicos em um `HashSet`; duplicado → `LutrisError::Config(format!("o botão {} já está mapeado para {}", physical.label(), ...))`. `Guide` não existe no mapa.
- Implemente `PhysicalButton::label(&self) -> &'static str` (Sul, Leste, Norte, Oeste, Start, Select, LB, RB, LT, RT) para a mensagem de conflito; não dependa de `Debug`.
- `default_settings` usa os valores do JSON da spec §8 (`south`, `east`, `north`, `west`, `start`, `select`, `lb`, `rb`, `lt`, `rt`; `confirmDestructive: true`, `reduceMotion: false`).
- `PhysicalButton` deriva `Serialize, Deserialize, PartialEq, Eq, Hash, Clone, Copy, Debug` e `#[serde(rename_all = "camelCase")]`.
- `physical_of`: `South/East/North/West/Start/Select/LeftTrigger2→Lb/RightTrigger2→Rb/LeftTrigger→Lt/RightTrigger→Rt`; `Mode` e desconhecidos → `None`.
- `map_button`: `physical_of(button)?`; procure o campo do `ControllerMap` igual ao físico e devolva `(action, physical)`; se nenhum, `None`.

- [ ] **Step 4: Wire `gamepad.rs` and `lib.rs`**

- `GamepadState` ganha `mapping: Arc<RwLock<ControllerMap>>`; `new()` carrega `deck_settings::load_deck_settings().controller`.
- No loop de botões: `if let Some((action, physical)) = map_button(button, &state.mapping.read().unwrap()) { emit GamepadMessage::Button { button: action.into(), physical } } else if let Some(direction) = dpad_press(button) { ... }`.
- `GamepadMessage::Button` passa a ter `physical: PhysicalButton`.
- Remova `button_action` (substituída por `map_button`) para não deixar código morto/warning novo.
- `mod deck_settings;` em `lib.rs`.
- Comandos:
  ```rust
  #[tauri::command]
  fn get_deck_settings() -> deck_settings::DeckSettings {
      deck_settings::load_deck_settings()
  }

  #[tauri::command]
  fn save_deck_settings(
      state: State<'_, AppState>,
      settings: deck_settings::DeckSettings,
  ) -> Result<deck_settings::DeckSettings> {
      let saved = deck_settings::save_deck_settings(&settings)?;
      *state.gamepad.mapping.write().unwrap() = saved.controller.clone();
      Ok(saved)
  }
  ```
- Adicione ambos ao `invoke_handler`.

- [ ] **Step 5: Run tests and build**

Run:
```bash
cargo test --manifest-path src-tauri/Cargo.toml --lib deck
cargo build --manifest-path src-tauri/Cargo.toml
```
Expected: PASS; o app nativo continua abrindo e o controle funciona.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/deck_settings.rs src-tauri/src/gamepad.rs src-tauri/src/lib.rs src-tauri/Cargo.toml
git commit -m "feat: add deck settings and controller remapping"
```

---

## Task 9: Tipos, API, demo e rascunho no frontend

**Files:**
- Modify: `src/lib/types.ts`
- Modify: `src/lib/api.ts`
- Modify: `src/lib/demo.ts`
- Create: `src/lib/settings-draft.ts`
- Test: `pnpm build` + cenário manual no preview (não há runner de teste frontend neste projeto)

**Interfaces:**
- Produces (TS):
  - `PhysicalButton`, `ControllerMap`, `BehaviorSettings`, `DeckSettings`
  - `ConfigScope`, `Origin`, `Choice`, `OptionDef`, `ConfigEntry`, `ConfigGroup`, `ConfigView`, `ConfigChange`, `JournalChange`, `JournalEntry`, `RawConfig`, `SchemaResponse`, `RunnerSchema`, `ConfigApplyResult`
  - `api.configSchema(force?)`, `api.config(scope)`, `api.applyConfigChanges(scope, changes, hash)`, `api.rawConfig(scope)`, `api.saveRawConfig(scope, text, hash)`, `api.configHistory(scope)`, `api.undoConfig(scope)`, `api.deckSettings()`, `api.saveDeckSettings(settings)`, `api.pickPath(directory)`
  - `Draft`, `draftKey`, `setDraftChange`, `removeDraftChange`, `resolveValue`, `buildDiff`
- Consumes: os tipos Rust da Task 2/6 e os comandos da Task 7/8.

- [ ] **Step 1: Add the TypeScript types**

Em `src/lib/types.ts`:
- `Route` ganha `"settings"`.
- `PhysicalButton` = união dos 10 físicos.
- `ControllerMap` espelha o Rust; `BehaviorSettings`; `DeckSettings`.
- `ConfigScope` é união discriminada por `kind`:
  ```ts
  export type ConfigScope =
    | { kind: "system" }
    | { kind: "runner"; runner: string }
    | { kind: "game"; gameId: number };
  ```
- `Origin` = `"game" | "runner" | "system" | "default" | "unset"`.
- `Choice`, `OptionDef`, `ConfigEntry`, `ConfigGroup`, `ConfigView`, `ConfigChange`, `JournalChange`, `JournalEntry`, `RawConfig`, `RunnerSchema`, `SchemaResponse`, `ConfigApplyResult` espelham os `serde(rename_all = "camelCase")` do Rust.
- `GamepadMessage` ganha `physical?: PhysicalButton`; `button` continua a ação normalizada.
- `DiffRow` pode ficar em `settings-draft.ts`.

- [ ] **Step 2: Add the API methods and demo store**

Em `src/lib/api.ts`, adicione os métodos com o padrão `isDemo`:
- `configSchema(force = false)`: demo devolve `demoSchema`; nativo `invoke("get_config_schema", { force })`.
- `config(scope)`: demo devolve uma cópia do store; nativo `invoke("get_config", { scope })`.
- `applyConfigChanges(scope, changes, expectedHash)`: demo aplica no store em memória e devolve `{ entry, view }`; nativo `invoke("apply_config_changes", { scope, changes, expectedHash })`.
- `rawConfig(scope)`: demo devolve `demoRaw`; nativo `invoke("get_raw_config", { scope })`.
- `saveRawConfig(scope, text, expectedHash)`: demo grava no store; nativo `invoke("save_raw_config", { scope, text, expectedHash })`.
- `configHistory(scope)`: demo devolve `demoJournal`; nativo `invoke("get_config_history", { scope })`.
- `undoConfig(scope)`: demo reverte no store; nativo `invoke("undo_last_config", { scope })`.
- `deckSettings()`: demo usa `localStorage` (`lutris-deck-demo-settings`) ou objeto em memória; nativo `invoke("get_deck_settings")`.
- `saveDeckSettings(settings)`: demo grava no mesmo store; nativo `invoke("save_deck_settings", { settings })`.
- `pickPath(directory: boolean)`: `open({ multiple: false, directory })`; devolve `string | null`; no demo devolve `null`.

Em `src/lib/demo.ts`:
- `demoSchema`: `SchemaResponse` com `system` (gamemode, mangohud, env, overrides? `overrides` é de runner), `runners` `wine` (dxvk, version, overrides, env) e `linux` (poucas opções).
- `demoConfigs`: um `ConfigView` para `system`, um para `runner:wine` e um para `game:1`; cada um com grupos/entradas reais o suficiente para a UI (bool, choice, text, mapping).
- `demoRaw`: mapa por chave de escopo com `RawConfig`.
- `demoJournal`: mapa por chave com `JournalEntry[]`.
- `demoDeckSettings`: defaults iguais aos do Rust.
- O store de demo deve:
  - aplicar `ConfigChange` na entrada correspondente: `local`, `effective`, `origin` (`"game"`/`"runner"`/`"system"` conforme a seção), `overridden`, `effectiveOrigins` para `env`;
  - atualizar `view.hash` com um contador simples;
  - empilhar uma `JournalEntry` com `kind: "apply"` e `changes`;
  - `undoConfig` reverte a última entry e empilha `kind: "undo"`.
- Nada de dados reais; o selo “Demonstração” continua.

- [ ] **Step 3: Implement `settings-draft.ts`**

```ts
export type Draft = Map<string, ConfigChange>;

export interface DiffRow {
  key: string;
  label: string;
  before: string;
  after: string;
  remove: boolean;
}

export function draftKey(
  change: Pick<ConfigChange, "section" | "key" | "subkey">,
): string {
  return `${change.section}:${change.key}${change.subkey ? `:${change.subkey}` : ""}`;
}

export function setDraftChange(draft: Draft, change: ConfigChange): Draft;
export function removeDraftChange(draft: Draft, key: string): Draft;
export function resolveValue(
  entry: ConfigEntry,
  draft: Draft,
): { value: unknown; dirty: boolean; willInherit: boolean };
export function buildDiff(view: ConfigView, draft: Draft): DiffRow[];
export function formatValue(value: unknown): string;
```

Regras:
- `setDraftChange`/`removeDraftChange` devolvem um **novo** `Map` (não mutam o estado React).
- `resolveValue`: se houver draft para `draftKey(entry)`, `remove` → `{ value: undefined, dirty: true, willInherit: true }`; senão `{ value: change.value, dirty: true, willInherit: false }`. Sem draft → `{ value: entry.local ?? entry.effective, dirty: false, willInherit: false }`. Para `env` (seção `system`, opção `env`), parta de uma cópia de `entry.effective` (o mapa já mesclado, não só o local) e aplique os drafts de subchave (`system:env:<chave>`): `remove` apaga a chave, senão define o valor; `dirty` é `true` se qualquer subchave estiver no draft. Sem drafts, devolva `entry.effective ?? {}`.
- `buildDiff`: para cada change, ache a entry por `section`+`option`; `label` = `entry.label` (+ ` · subkey` quando houver); `before` = valor local (ou efetivo) formatado; `after` = `"herdado"` quando `remove`, senão valor formatado; `remove` booleano.
- `formatValue`: `null/undefined` → `"—"`; booleano → `"Ligado"`/`"Desligado"`; objeto/array → `JSON.stringify`; escalar → `String`.
- Para `env`, `before` usa `entry.local?.[subkey] ?? entry.effective?.[subkey]`; `after` é o valor da subchave.
- Para `overrides`, o change carrega o mapa inteiro em `value`; `before` é `entry.local ?? entry.effective`.

- [ ] **Step 4: Build**

Run: `pnpm build`
Expected: PASS (tsc + vite). Corrija qualquer tipo que não espelhe o Rust.

- [ ] **Step 5: Manual preview contract**

Run: `pnpm dev` e abra `http://127.0.0.1:1420/`.
Expected: o app continua funcionando; `api.config({kind:"system"})` no console do navegador devolve uma `ConfigView` de demonstração com `groups.length > 0`; `api.deckSettings()` devolve os defaults. (A tela de Ajustes chega nas Tasks 10–12; aqui o contrato é o tipo e o store.)

- [ ] **Step 6: Commit**

```bash
git add src/lib/types.ts src/lib/api.ts src/lib/demo.ts src/lib/settings-draft.ts
git commit -m "feat(ui): add config types, demo store and draft model"
```
---

## Task 10: Rota Ajustes, shell e glifos físicos

**Files:**
- Create: `src/screens/Settings.tsx`
- Create: `src/components/settings/SettingsTabs.tsx`
- Create: `src/components/settings/SettingsHeader.tsx`
- Modify: `src/components/TopBar.tsx`
- Modify: `src/components/Glyph.tsx`
- Modify: `src/components/HintBar.tsx`
- Modify: `src/App.tsx`
- Modify: `src/styles/app.css`

**Interfaces:**
- Produces:
  - `SettingsScreen` (`forwardRef<SettingsHandle>`) com props `{ game: Game | null; onBack: () => void; onOpenLutris: () => void; onToast: (toast: Omit<ToastMessage, "id">) => void; onDeckSettingsChange: (settings: DeckSettings) => void; physicalPress: PhysicalPress | null; lutrisRunning: boolean }`
  - `SettingsHandle { requestClose(): void; switchTab(delta: number): void; isDirty(): boolean }`
  - `SettingsTab = "system" | "runner" | "deck" | "game"`
  - `SettingsTabs` com trilha segmentada e `onChange`
  - `SettingsHeader` com título, subtítulo, caminho e ações
  - `Glyph` aceita `physical?: PhysicalButton`; `HintBar` aceita `controller?: ControllerMap | null`
- Consumes: `Route` com `"settings"` e `api.deckSettings()` da Task 9.

- [ ] **Step 1: Criar o shell de Ajustes**

`src/screens/Settings.tsx`:

```tsx
import { forwardRef, useCallback, useImperativeHandle, useRef, useState } from "react";
import { SlidersHorizontal } from "lucide-react";
import { SettingsHeader } from "../components/settings/SettingsHeader";
import { SettingsTabs } from "../components/settings/SettingsTabs";
import type { DeckSettings, Game, PhysicalButton, ToastMessage } from "../lib/types";

export type SettingsTab = "system" | "runner" | "deck" | "game";

export interface SettingsHandle {
  requestClose: () => void;
  switchTab: (delta: number) => void;
  isDirty: () => boolean;
}

export interface PhysicalPress {
  button: PhysicalButton;
  seq: number;
}

export const SettingsScreen = forwardRef<
  SettingsHandle,
  {
    game: Game | null;
    onBack: () => void;
    onOpenLutris: () => void;
    onToast: (toast: Omit<ToastMessage, "id">) => void;
    onDeckSettingsChange: (settings: DeckSettings) => void;
    physicalPress: PhysicalPress | null;
    lutrisRunning: boolean;
  }
>(function SettingsScreen({ game, onBack, onOpenLutris }, ref) {
  const [tab, setTab] = useState<SettingsTab>("system");
  const tabs: Array<{ id: SettingsTab; label: string }> = game
    ? [
        { id: "game", label: "Jogo" },
        { id: "runner", label: game.runner ?? "Runner" },
        { id: "system", label: "Sistema" },
      ]
    : [
        { id: "system", label: "Sistema" },
        { id: "runner", label: "Runners" },
        { id: "deck", label: "Deck" },
      ];

  const switchTab = useCallback(
    (delta: number) => {
      setTab((current) => {
        const index = tabs.findIndex((item) => item.id === current);
        return tabs[(index + delta + tabs.length) % tabs.length].id;
      });
      window.setTimeout(() => {
        document
          .querySelector<HTMLElement>(".settings-tab[aria-selected='true']")
          ?.focus();
      }, 0);
    },
    [tabs],
  );

  useImperativeHandle(
    ref,
    () => ({
      requestClose: onBack,
      switchTab,
      isDirty: () => false,
    }),
    [onBack, switchTab],
  );

  return (
    <section className="settings" aria-label="Ajustes">
      <SettingsHeader
        title={game ? `${game.name} · Configuração` : "Ajustes"}
        subtitle={
          game
            ? "As mudanças vão apenas para o arquivo deste jogo."
            : "Sistema, runners e comportamento do Deck."
        }
        onBack={onBack}
        onOpenLutris={onOpenLutris}
      />
      <SettingsTabs tabs={tabs} active={tab} onChange={setTab} />
      <div className="settings__body">
        <p className="settings__placeholder">
          <SlidersHorizontal size={18} aria-hidden="true" />
          As opções deste arquivo aparecem aqui.
        </p>
      </div>
    </section>
  );
});
```

`SettingsTabs.tsx`:

```tsx
import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";

export function SettingsTabs<T extends string>({
  tabs,
  active,
  onChange,
  trail,
}: {
  tabs: Array<{ id: T; label: string; icon?: LucideIcon }>;
  active: T;
  onChange: (id: T) => void;
  trail?: ReactNode;
}) {
  return (
    <div className="settings-tabs-wrap">
      <div className="settings-tabs" role="tablist" aria-label="Seções da configuração">
        {tabs.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={active === id}
            className="settings-tab"
            data-focusable
            onClick={() => onChange(id)}
          >
            {Icon && <Icon size={15} aria-hidden="true" />}
            {label}
          </button>
        ))}
      </div>
      {trail}
    </div>
  );
}
```

`SettingsHeader.tsx`:

```tsx
import type { ReactNode } from "react";
import { ArrowLeft, ExternalLink, RotateCw } from "lucide-react";

export function SettingsHeader({
  title,
  subtitle,
  path,
  actions,
  onBack,
  onOpenLutris,
  onReload,
}: {
  title: string;
  subtitle: string;
  path?: string;
  actions?: ReactNode;
  onBack: () => void;
  onOpenLutris: () => void;
  onReload?: () => void;
}) {
  return (
    <header className="settings__head">
      <button type="button" className="btn btn--ghost settings__back" data-focusable onClick={onBack}>
        <ArrowLeft size={17} aria-hidden="true" /> Voltar
      </button>
      <div className="settings__titles">
        <h1>{title}</h1>
        <p>{subtitle}</p>
        {path && <code className="settings__path">{path}</code>}
      </div>
      <div className="settings__actions">
        {actions}
        {onReload && (
          <button type="button" className="btn btn--ghost" data-focusable onClick={onReload}>
            <RotateCw size={16} aria-hidden="true" /> Recarregar
          </button>
        )}
        <button type="button" className="btn btn--ghost" data-focusable onClick={onOpenLutris}>
          <ExternalLink size={16} aria-hidden="true" /> Abrir Lutris
        </button>
      </div>
    </header>
  );
}
```

- [ ] **Step 2: TopBar com Ajustes e ícone Info**

Em `TopBar.tsx`, importe `Info` e `SlidersHorizontal`; a lista fica:

```tsx
const tabs = [
  { route: "home", label: "Início", icon: House },
  { route: "library", label: "Biblioteca", icon: LayoutGrid },
  { route: "settings", label: "Ajustes", icon: SlidersHorizontal },
  { route: "system", label: "Sistema", icon: Info },
] satisfies Array<{ route: Route; label: string; icon: typeof House }>;
```

- [ ] **Step 3: Glyph reflete o botão físico**

Em `Glyph.tsx`, adicione `physical?: PhysicalButton` e resolva o glifo pelo físico antes da ação:

```tsx
const physicalAction: Record<PhysicalButton, GlyphButton> = {
  south: "confirm",
  east: "back",
  north: "context",
  west: "secondary",
  start: "menu",
  select: "view",
  lb: "lb",
  rb: "rb",
  lt: "lt",
  rt: "rt",
};

const effective =
  family === "keyboard" ? button : physical ? physicalAction[physical] : button;
```

Use `effective` em todo o resto da função (letras, `shoulders`, `PlayStationShape`, tom e teclado). Assim, se o usuário trocar A↔B, o hint mostra o botão físico correto. `physical` não muda o texto do teclado.

- [ ] **Step 4: HintBar com variante de Ajustes**

Em `HintBar.tsx`:

```tsx
import type { ControllerMap, GlyphButton, GlyphFamily, PhysicalButton, Route } from "../lib/types";

const physicalFor = (
  controller: ControllerMap | null | undefined,
  action: GlyphButton,
): PhysicalButton | undefined => controller?.[action];
```

Adicione `controller?: ControllerMap | null` às props. Em cada `<Glyph button={button} family={family} size="sm" />`, passe `physical={physicalFor(controller, button)}`.

Adicione o ramo antes de `route === "system"`:

```tsx
} else if (route === "settings") {
  hints = [
    ["confirm", "Editar"],
    ["back", "Voltar"],
    ["context", "Remover"],
    ["secondary", "Histórico"],
    ["lb", "Seção"],
    ["rb", "Seção"],
  ];
}
```

Troque a versão para `Lutris Deck · Marco 3`.

- [ ] **Step 5: Integrar a rota no App**

Em `App.tsx`:
- importe `SettingsScreen` e os tipos `SettingsHandle`, `PhysicalPress`.
- adicione `settingsRef = useRef<SettingsHandle | null>(null)`, `settingsGame`, `physicalPress` e `deckSettings`:

```tsx
const settingsRef = useRef<SettingsHandle | null>(null);
const [settingsGame, setSettingsGame] = useState<Game | null>(null);
const [deckSettings, setDeckSettings] = useState<DeckSettings | null>(null);
const [physicalPress, setPhysicalPress] = useState<PhysicalPress | null>(null);
const physicalSeq = useRef(0);
```

- no `load`, depois dos três `Promise.all`, busque em paralelo e sem bloquear:

```tsx
void api.deckSettings().then(setDeckSettings).catch(() => setDeckSettings(null));
```

- `routeOrder = ["home", "library", "settings", "system"]`.
- crie:

```tsx
const openSettings = useCallback(() => {
  setSettingsGame(null);
  setPanelGame(null);
  setSearchOpen(false);
  setZone("nav");
  setRoute("settings");
  void api.environment().then(setEnvironment).catch(() => {});
}, []);

const handleBackFromSettings = useCallback(() => {
  if (stateRef.current.settingsGame) {
    setRoute("game");
    window.setTimeout(() => {
      focusFirst(".game-page [data-game-configure]") || focusFirst(".game-page [data-focusable]");
    }, 90);
    return;
  }
  setRoute("home");
}, []);
```

Inclua `settingsGame` no `stateRef` (tipo e atribuição). No `go`, limpe `settingsGame` quando `next !== "settings"`.

- no `handleGamepad`, registre o físico antes do switch:

```tsx
if (message.kind === "button" && message.physical) {
  setPhysicalPress({ button: message.physical, seq: ++physicalSeq.current });
}
```

- ramo de Ajustes, antes do tratamento genérico de `nav`:

```tsx
if (current.route === "settings") {
  if (message.kind === "nav" && message.direction) {
    moveFocus(message.direction);
    return;
  }
  if (message.kind !== "button") return;
  switch (message.button) {
    case "confirm":
      activateActive();
      return;
    case "back":
      settingsRef.current?.requestClose();
      return;
    case "lb":
      settingsRef.current?.switchTab(-1);
      return;
    case "rb":
      settingsRef.current?.switchTab(1);
      return;
    case "lt":
      scrollPage("up");
      return;
    case "rt":
      scrollPage("down");
      return;
    default:
      return;
  }
}
```

- no retorno do `TopBar`, use:

```tsx
onRoute={(next) => {
  if (next === "settings") {
    if (stateRef.current.route === "settings") return;
    openSettings();
    return;
  }
  go(next);
}}
```

- no efeito de foco por rota do `App.tsx`, adicione o ramo de Ajustes **antes** do fallback genérico:

```tsx
} else if (route === "settings") {
  focusFirst(".settings-tab[aria-selected='true']") ||
    focusFirst(".settings [data-focusable]");
}
```

Assim o foco inicial é a aba ativa (em modo jogo, **Jogo**), não o botão “Voltar” do cabeçalho.

- renderize a rota:

```tsx
{route === "settings" && (
  <SettingsScreen
    ref={settingsRef}
    game={settingsGame}
    onBack={handleBackFromSettings}
    onOpenLutris={handleOpenLutris}
    onToast={pushToast}
    onDeckSettingsChange={setDeckSettings}
    physicalPress={physicalPress}
    lutrisRunning={environment?.lutrisRunning ?? false}
  />
)}
```

- no `HintBar`, passe `controller={deckSettings?.controller ?? null}`.
- no efeito de foco por rota, adicione:

```tsx
} else if (route === "settings") {
  if (!focusFirst(".settings-tab[aria-selected='true']")) {
    focusFirst(".settings [data-focusable]") || focusFirst();
  }
}
```

- no `focusin`, inclua `.settings` na lista de seletores de navegação.

- [ ] **Step 6: CSS do shell**

Em `src/styles/app.css`, adicione blocos para `.settings`, `.settings__head`, `.settings__titles`, `.settings__path`, `.settings__actions`, `.settings__back`, `.settings__body`, `.settings__placeholder`, `.settings-tabs-wrap`, `.settings-tabs`, `.settings-tab[aria-selected="true"]`. Use os tokens existentes (`--surface`, `--line`, `--text`, `--muted`, `--accent`), `min-height: 0`, `overflow: auto` no body e alvos de pelo menos 44 px. Não invente cores novas.

- [ ] **Step 7: Build**

Run: `pnpm build`
Expected: PASS. Corrija imports não usados (`noUnusedLocals` se ativo) e o tipo de `tabs`.

- [ ] **Step 8: Verificação manual no preview**

Run: `pnpm dev` e abra `http://127.0.0.1:1420/`.
Expected:
1. A topbar mostra `Início · Biblioteca · Ajustes · Sistema`; `Sistema` usa ícone `Info`.
2. Clicar em **Ajustes** abre a tela; as abas aparecem; B/Voltar retorna ao Início.
3. LB/RB trocam a aba de topo; na tela de Ajustes, LB/RB trocam a aba interna.
4. O rodapé mostra `Lutris Deck · Marco 3` e os hints de Ajustes.
5. Nenhum erro no console.

- [ ] **Step 9: Commit**

```bash
git add src/screens/Settings.tsx src/components/settings src/components/TopBar.tsx src/components/Glyph.tsx src/components/HintBar.tsx src/App.tsx src/styles/app.css
git commit -m "feat(ui): add settings route and physical glyphs"
```

---

## Task 11: Pane de configuração com valor efetivo e origem

**Files:**
- Create: `src/components/settings/OriginBadge.tsx`
- Create: `src/components/settings/OptionRow.tsx`
- Create: `src/components/settings/OptionControl.tsx`
- Create: `src/components/settings/ConfigPane.tsx`
- Create: `src/lib/errors.ts` (extrair `errorText` de `App.tsx`)
- Modify: `src/screens/Settings.tsx`
- Modify: `src/App.tsx` (importar `errorText`)
- Modify: `src/styles/app.css`

**Interfaces:**
- Produces:
  - `OriginBadge({ origin, overridden }: { origin: Origin; overridden?: boolean })`
  - `OptionRow({ entry, value, dirty, onRemove, children })`
  - `OptionControl({ entry, value, ...handlers })`
  - `ConfigPane` (`forwardRef<ConfigPaneHandle>`) com props `{ scope: ConfigScope; sections: string[]; title: string; lutrisRunning: boolean; onToast; onDirtyChange?: (dirty: boolean) => void }`
  - `ConfigPaneHandle { reload(): void; isDirty(): boolean; discardDraft(): void }`
- Consumes: `api.config`, `ConfigView`, `formatValue`, `resolveValue`.

- [ ] **Step 1: OriginBadge**

```tsx
import type { Origin } from "../../lib/types";

const labels: Record<Origin, string> = {
  game: "Jogo",
  runner: "Runner",
  system: "Sistema",
  default: "Padrão",
  unset: "Não definido",
};

export function OriginBadge({ origin, overridden }: { origin: Origin; overridden?: boolean }) {
  return (
    <span className={`origin origin--${origin}`} title={overridden ? "Há um override neste arquivo" : undefined}>
      {labels[origin]}
      {overridden && <span className="origin__override">override</span>}
    </span>
  );
}
```

- [ ] **Step 2: OptionControl somente leitura (por enquanto)**

`OptionControl.tsx` recebe `entry: ConfigEntry`, `value: unknown` e formata:

```tsx
export function OptionControl({ entry, value }: { entry: ConfigEntry; value: unknown }) {
  if (entry.kind === "bool") {
    return (
      <span className={`option-toggle ${value ? "is-on" : ""}`} aria-hidden="true">
        {value ? "Ligado" : "Desligado"}
      </span>
    );
  }
  if (entry.kind === "choice" || entry.kind === "choiceWithEntry" || entry.kind === "choiceWithSearch") {
    const choice = entry.choices?.find((item) => JSON.stringify(item.value) === JSON.stringify(value));
    return <span className="option-value">{choice?.label ?? formatValue(value)}</span>;
  }
  if (entry.kind === "mapping") {
    const count = value && typeof value === "object" ? Object.keys(value).length : 0;
    return <span className="option-value">{count} {count === 1 ? "chave" : "chaves"}</span>;
  }
  return <span className="option-value option-value--mono">{formatValue(value)}</span>;
}
```

Importe `formatValue` de `../../lib/settings-draft`. Se `value` for `undefined`, mostre `—` e a classe `is-unset`.

- [ ] **Step 3: OptionRow**

```tsx
import type { ReactNode } from "react";

export function OptionRow({
  entry,
  dirty,
  onRemove,
  children,
}: {
  entry: ConfigEntry;
  dirty: boolean;
  onRemove?: () => void;
  children: ReactNode;
}) {
  return (
    <div className={`option-row ${dirty ? "is-dirty" : ""}`} data-option={entry.option}>
      <div className="option-row__text">
        <div className="option-row__title">
          <span>{entry.label}</span>
          <OriginBadge origin={entry.origin} overridden={entry.overridden} />
          {dirty && <span className="option-row__dirty">alterado</span>}
        </div>
        {entry.help && <p className="option-row__help">{entry.help}</p>}
        {entry.dynamicDefault && !entry.effective && (
          <p className="option-row__help">O padrão é dinâmico e não pôde ser resolvido; defina um valor.</p>
        )}
        {entry.dynamicChoices && !entry.choices?.length && (
          <p className="option-row__help">As escolhas são dinâmicas; use o campo de texto.</p>
        )}
        <code className="option-row__key">{entry.section}.{entry.option}</code>
      </div>
      <div className="option-row__control">{children}</div>
      {onRemove && (
        <button
          type="button"
          className="btn btn--icon option-row__remove"
          data-focusable
          data-settings-remove
          aria-label={`Remover override de ${entry.label}`}
          onClick={onRemove}
        >
          ×
        </button>
      )}
    </div>
  );
}
```

- [ ] **Step 4: ConfigPane**

```tsx
export interface ConfigPaneHandle {
  reload: () => void;
  isDirty: () => boolean;
  discardDraft: () => void;
}

export const ConfigPane = forwardRef<ConfigPaneHandle, {
  scope: ConfigScope;
  sections: string[];
  title: string;
  lutrisRunning: boolean;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onView?: (view: ConfigView) => void;
}>(function ConfigPane({ scope, sections, title, lutrisRunning, onView }, ref) {
  const [view, setView] = useState<ConfigView | null>(null);
  const [state, setState] = useState<"loading" | "ready" | "error">("loading");
  const [error, setError] = useState("");
  const [showAdvanced, setShowAdvanced] = useState(false);

  const scopeKey = JSON.stringify(scope);
  const load = useCallback(async () => {
    setState("loading");
    try {
      const next = await api.config(scope);
      setView(next);
      onView?.(next);
      setState("ready");
    } catch (cause) {
      setError(errorText(cause));
      setState("error");
    }
  }, [scopeKey]);

  useEffect(() => { void load(); }, [load]);

  useImperativeHandle(ref, () => ({
    reload: () => void load(),
    isDirty: () => false,
    discardDraft: () => {},
  }), [load]);

  const groups = (view?.groups ?? [])
    .map((group) => ({
      ...group,
      entries: group.entries.filter(
        (entry) => sections.includes(entry.section) && (showAdvanced || !entry.advanced),
      ),
    }))
    .filter((group) => group.entries.length > 0);

  return (
    <div className="config-pane" aria-busy={state === "loading"}>
      <h2 className="config-pane__title">{title}</h2>
      {lutrisRunning && (
        <div className="notice notice--warning" role="status">
          O Lutris está aberto. Feche-o para editar: o Deck não grava com o Lutris rodando.
        </div>
      )}
      {view?.degraded && (
        <div className="notice notice--warning" role="status">
          Catálogo indisponível; use o YAML bruto. {view.note}
        </div>
      )}
      {view && !view.exists && (
        <div className="notice" role="status">
          Este arquivo ainda não existe. Ele será criado ao salvar.
        </div>
      )}
      {view?.note && !view.degraded && <p className="config-pane__note">{view.note}</p>}

      {state === "loading" && <SkeletonRows />}
      {state === "error" && (
        <div className="state state--inline">
          <p>{error}</p>
          <button type="button" className="btn" data-focusable onClick={() => void load()}>
            Tentar de novo
          </button>
        </div>
      )}
      {state === "ready" && groups.length === 0 && !view?.degraded && (
        <p className="settings__placeholder">Nenhuma opção neste arquivo.</p>
      )}
      {state === "ready" && groups.map((group) => (
        <section className="option-group" key={group.name}>
          <h2>{group.name}</h2>
          {group.entries.map((entry) => (
            <OptionRow key={`${entry.section}.${entry.option}`} entry={entry} dirty={false}>
              <OptionControl entry={entry} value={entry.effective} />
            </OptionRow>
          ))}
        </section>
      ))}

      {state === "ready" && view && view.groups.some((group) =>
        group.entries.some((entry) => entry.advanced && sections.includes(entry.section)),
      ) && (
        <button type="button" className="btn btn--ghost config-pane__advanced" data-focusable onClick={() => setShowAdvanced((value) => !value)}>
          {showAdvanced ? "Ocultar avançadas" : "Mostrar avançadas"}
        </button>
      )}
    </div>
  );
});
```

`SkeletonRows` é um componente local com 6 linhas `div.skeleton`. **Extraia** `errorText` de `App.tsx` para `src/lib/errors.ts` (exporte a função exatamente como está) e importe em `App.tsx` e em `ConfigPane`/modais; não duplique.

- [ ] **Step 5: SettingsScreen usa o pane**

Em `Settings.tsx`:
- importe `ConfigPane`, `ConfigPaneHandle` de `../components/settings/ConfigPane` e os tipos `ConfigView`, `SchemaResponse` de `../lib/types`.
- carregue o schema uma vez:

```tsx
const [schema, setSchema] = useState<SchemaResponse | null>(null);
const [schemaError, setSchemaError] = useState(false);
useEffect(() => {
  setSchemaError(false);
  api.configSchema()
    .then(setSchema)
    .catch(() => { setSchema(null); setSchemaError(true); });
}, []);
```

- se `!schema && !schemaError`, mostre “Carregando catálogo…”. Se `schemaError`, mostre um aviso “Catálogo indisponível; use o YAML bruto” e **não** bloqueie a tela: o `ConfigPane` do sistema ainda carrega a view degradada e as ações de YAML bruto/histórico continuam. Na aba `runner`, sem schema, mostre “Runners indisponíveis; edite pelo YAML bruto” em vez de uma trilha vazia.

- em `SettingsScreen`, desestruture `lutrisRunning` e `onToast` (ambos já estão nas props desde a Task 10) e repasse ao `ConfigPane`. Sem isso o TypeScript acusa prop obrigatória ausente.
- no modo global, a aba `runner` mostra uma trilha de runners (chips com `data-focusable`, estado `selectedRunner` inicial `"wine"` ou o primeiro do schema) e o pane do runner selecionado com `sections={[selectedRunner, "system"]}` e `title={runnerLabel}`. Mantenha um pane por runner visitado; cada um fica `hidden` quando `tab !== "runner"` ou quando não é o `selectedRunner`. A aba `system` mostra `<ConfigPane scope={{ kind: "system" }} sections={["system"]} title="Sistema" lutrisRunning={lutrisRunning} onToast={onToast} ... />`; `deck` continua placeholder até a Task 15.
- mantenha panes visitados montados com `hidden={tab !== id}` para preservar rascunho (a Task 12 usa isso). Use `paneRefs = useRef(new Map<string, ConfigPaneHandle>())` e `ref={(handle) => { if (handle) paneRefs.current.set(key, handle); else paneRefs.current.delete(key); }}`.
- calcule a chave do pane ativo (`activeKey`): `system`, `runner:<slug>` ou `game:<id>`; `deck` não tem pane. Guarde `activeView` por chave em `viewsRef = useRef(new Map<string, ConfigView>())` e `onView={(view) => { viewsRef.current.set(key, view); if (key === activeKey) setActiveView(view); }}`. Ao trocar de aba, atualize `activeView` a partir do mapa (um pane oculto não pode sobrescrever o cabeçalho).
- o header usa `onReload={() => paneRefs.current.get(activeKey)?.reload()}` e mostra `activeView?.targetPath`. Para isso, `ConfigPane` recebe `onView?: (view: ConfigView) => void` e chama no load.
- em modo jogo (Task 14), a trilha é `Jogo | <runner> | Sistema`, mas o pane é o mesmo `{ kind: "game", gameId }`; apenas `sections` muda. Nesta tarefa, deixe o modo jogo renderizando o pane de jogo com `sections={["game"]}`.

- [ ] **Step 6: CSS do pane**

Adicione `.config-pane`, `.notice`, `.notice--warning`, `.option-group`, `.option-row`, `.option-row__title`, `.option-row__help`, `.option-row__key`, `.option-row__control`, `.option-value`, `.option-value--mono`, `.option-toggle`, `.origin`, `.origin--game`, `.origin--runner`, `.origin--system`, `.origin--default`, `.origin--unset`, `.skeleton`. Origem usa cores discretas (não arco-íris): jogo = accent, runner = azul, sistema = verde, padrão = cinza, não definido = tracejado. Alvos de 44 px; texto de ajuda com `max-width: 62ch`.

- [ ] **Step 7: Build e verificação**

Run: `pnpm build`
Expected: PASS.

Run: `pnpm dev`; abra Ajustes.
Expected: a aba Sistema mostra grupos reais do demo, cada linha com rótulo, valor efetivo, selo de origem e chave; o caminho do arquivo aparece no cabeçalho; `Mostrar avançadas` funciona; trocar para Runners lista `wine` e `linux` e abre o pane do runner.

- [ ] **Step 8: Commit**

```bash
git add src/components/settings src/screens/Settings.tsx src/lib/errors.ts src/App.tsx src/styles/app.css
git commit -m "feat(ui): render config groups with origin badges"
```
---

## Task 12: Edição com rascunho, controles, diff e gravação

**Files:**
- Modify: `src/lib/settings-draft.ts` (adicionar `changeFor`; `DiffRow` e `formatValue` já existem da Task 9)
- Create: `src/components/ConfirmModal.tsx`
- Create: `src/components/settings/TextPrompt.tsx`
- Create: `src/components/settings/ChoiceModal.tsx`
- Create: `src/components/settings/MappingEditor.tsx`
- Create: `src/components/settings/DiffModal.tsx`
- Create: `src/components/settings/SaveBar.tsx`
- Modify: `src/components/settings/OptionControl.tsx`
- Modify: `src/components/settings/OptionRow.tsx`
- Modify: `src/components/settings/ConfigPane.tsx`
- Modify: `src/screens/Settings.tsx`
- Modify: `src/App.tsx` (tratar modal aberto antes das rotas)
- Modify: `src/components/SearchOverlay.tsx` (exportar `ROWS` e `ACCENTS`)
- Modify: `src/styles/app.css`

**Interfaces:**
- Produces:
  - `TextPrompt({ title, description?, value, mode?, multiline?, onApply, onCancel })`
  - `ChoiceModal({ title, choices, current?, allowCustom?, onPick, onCustom?, onClose })`
  - `MappingEditor({ title, mode, section, option, value, origins?, canRemoveKey?, onApply, onClose })`
  - `DiffModal({ rows, saving, onConfirm, onClose })`
  - `SaveBar({ count, disabled, disabledReason?, onDiscard, onReview })`
  - `ConfirmModal({ title, message, confirmLabel, tone?, busy?, onConfirm, onCancel })`
  - `OptionControl` editável
  - `ConfigPaneHandle` ganha `discardDraft` funcional e `isDirty`
- Consumes: `Draft`, `draftKey`, `resolveValue`, `buildDiff`, `formatValue`, `changeFor`.

- [ ] **Step 1: Exportar o teclado da busca e completar `settings-draft.ts`**

Em `SearchOverlay.tsx`, troque `const ROWS` e `const ACCENTS` por `export const ROWS` e `export const ACCENTS`. Nada mais muda.

Em `settings-draft.ts`, adicione apenas `changeFor` (não recrie `DiffRow` nem `formatValue`, que já existem da Task 9):

```ts
export function changeFor(
  entry: ConfigEntry,
  value: unknown,
  remove = false,
): ConfigChange {
  return {
    section: entry.section,
    key: entry.option,
    subkey: null,
    value: remove ? null : value,
    remove,
  };
}
```

`buildDiff` usa `formatValue`; `before` para `env`/`overrides` segue a regra da Task 9.

- [ ] **Step 2: TextPrompt**

Reaproveite o layout de `SearchOverlay`: display com valor e caret, linha de símbolos (`= : / \\ . _ - + ; , " '`), `ACCENTS`, `ROWS`, botões Aplicar/Cancelar. Props:

```tsx
export function TextPrompt({
  title,
  description,
  value: initial,
  mode = "text",
  multiline = false,
  allowEmpty = false,
  onApply,
  onCancel,
}: {
  title: string;
  description?: string;
  value: string;
  mode?: "text" | "number" | "path";
  multiline?: boolean;
  allowEmpty?: boolean;
  onApply: (value: string) => void;
  onCancel: () => void;
}) {
```

Regras:
- estado local `value`; teclado físico capturado em `window.addEventListener("keydown", handler, true)` (ignora Ctrl/Meta/Alt).
- Enter aplica; Escape cancela; Backspace apaga; caractere imprimível insere.
- `mode === "number"` aceita apenas `0-9`, `-`, `.`, `,`; Aplicar valida `Number(value.replace(",", "."))` e não fecha se `NaN`.
- `mode === "path"` aceita `/`, `~`, `.`, `-`, `_`; não valida existência.
- foco inicial no primeiro `[data-text-first]` (tecla `q`).
- Aplicar vazio é permitido apenas se `allowEmpty`; adicione essa prop opcional. Para strings vazias legítimas, `allowEmpty`.
- `multiline` mostra o valor em `white-space: pre-wrap` e Enter insere newline; use `Ctrl+Enter` para aplicar. (Só o YAML bruto usa multiline; `TextPrompt` pode ficar simples e o `RawEditor` usa textarea.)

- [ ] **Step 3: ChoiceModal, MappingEditor, DiffModal, SaveBar, ConfirmModal**

`ChoiceModal`:
```tsx
export function ChoiceModal({
  title, choices, current, allowCustom, onPick, onCustom, onClose,
}: {
  title: string;
  choices: Choice[];
  current?: unknown;
  allowCustom?: boolean;
  onPick: (value: unknown) => void;
  onCustom?: () => void;
  onClose: () => void;
}) {
```
Lista com `data-focusable`; marca `aria-current` no valor atual; “Personalizado…” só com `allowCustom`; B/Esc fecha. Foco inicial na primeira escolha.

`MappingEditor`:
```tsx
export function MappingEditor({
  title,
  mode,
  section,
  option,
  value,
  origins,
  canRemoveKey,
  onApply,
  onClose,
}: {
  title: string;
  mode: "env" | "map";
  section: string;
  option: string;
  value: Record<string, unknown>;
  origins?: Record<string, Origin>;
  canRemoveKey?: (key: string) => boolean;
  onApply: (changes: ConfigChange[]) => void;
  onClose: () => void;
}) {
```
- No `mode === "env"`, cada linha mostra `OriginBadge` da subchave quando `origins?.[chave]` existir (o backend preenche `effectiveOrigins` só para `env`). Importe `OriginBadge` e o tipo `Origin`.
- Quando `canRemoveKey?.(chave) === false`, esconda o botão remover e mostre “herdado; só pode ser sobrescrito neste arquivo”. Remover uma chave herdada não a apaga da camada de baixo; a UI não deve fingir que apaga.
- linhas `chave → valor`, com botões editar e remover; “Adicionar”.
- `mode === "env"`: ao aplicar, emita `ConfigChange[]` com `section`, `key: option`, `subkey: <chave>`, `value: <string>`, `remove: true` para removidas. Só emita chaves alteradas.
- `mode === "map"`: ao aplicar, emita **uma** `ConfigChange` com `subkey: null` e o mapa inteiro em `value` (substituição total). Valores são strings; chaves vazias são recusadas.
- usa `TextPrompt` interno para editar chave/valor; não fecha o editor ao aplicar uma linha.

`DiffModal`:
```tsx
export function DiffModal({
  rows, saving, onConfirm, onClose,
}: {
  rows: DiffRow[];
  saving: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
```
Lista `label`, `before → after`; `remove` mostra `after = "herdado"`; rodapé Aplicar/Cancelar; `Aplicar` com `disabled={saving}`.

`SaveBar`:
```tsx
export function SaveBar({
  count, disabled, disabledReason, onDiscard, onReview,
}: {
  count: number;
  disabled?: boolean;
  disabledReason?: string;
  onDiscard: () => void;
  onReview: () => void;
}) {
```
Fixo ao fim do corpo de Ajustes (`position: sticky; bottom: 0`), acima da HintBar, com “N alterações”, Descartar e Revisar e salvar. `data-focus-scope="off"` não; os botões precisam ser focáveis.

`ConfirmModal` genérico em `src/components/ConfirmModal.tsx`:
```tsx
export function ConfirmModal({
  title, message, confirmLabel = "Confirmar", tone = "normal", busy, onConfirm, onCancel,
}: {
  title: string;
  message: string;
  confirmLabel?: string;
  tone?: "normal" | "danger";
  busy?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
```
Foco inicial em Cancelar (seguro); Esc/B cancela; A/Enter no botão focado confirma.

- [ ] **Step 4: OptionControl editável**

Assinatura:

```tsx
export function OptionControl({
  entry,
  value,
  dirty,
  onToggle,
  onRequestText,
  onRequestChoice,
  onRequestMapping,
  onPickPath,
}: {
  entry: ConfigEntry;
  value: unknown;
  dirty: boolean;
  onToggle: (next: boolean) => void;
  onRequestText: (mode: "text" | "number") => void;
  onRequestChoice: () => void;
  onRequestMapping: () => void;
  onPickPath: () => void;
}) {
```

Regras:
- `bool`: `<button role="switch" aria-checked={Boolean(value)} data-focusable className="option-toggle">`; clique alterna.
- `choice`, `choiceWithEntry`, `choiceWithSearch`: botão com label da escolha atual ou `formatValue`; abre `ChoiceModal`.
- `mapping`: botão “Editar mapa (N chaves)”.
- `file`, `directory`, `folder`: dois botões: “Escolher…” (nativo) e “Digitar” (`onRequestText("text")`).
- `range`: botão com valor; `onRequestText("number")`.
- demais (`string`, `commandLine`, `multipleFile`): botão com valor; `onRequestText("text")`.
- valor `undefined` mostra `Herdado` em itálico, mas o botão continua editável.
- `dirty` adiciona a classe `is-dirty`; não use `disabled` (o controle precisa ser focável).

- [ ] **Step 5: ConfigPane com rascunho e salvamento**

No `ConfigPane`, inclua `onToast` e `onDirtyChange` na desestruturação (ambos já existem nas props desde a Task 11; a Task 11 só usou `onView`) e adicione:

```tsx
const [draft, setDraft] = useState<Draft>(new Map());
const [diffOpen, setDiffOpen] = useState(false);
const [saving, setSaving] = useState(false);
const [stale, setStale] = useState(false);
const [textPrompt, setTextPrompt] = useState<{ entry: ConfigEntry; mode: "text" | "number"; value: string } | null>(null);
const [choiceEntry, setChoiceEntry] = useState<ConfigEntry | null>(null);
const [mappingEntry, setMappingEntry] = useState<ConfigEntry | null>(null);
const [blockedByLutris, setBlockedByLutris] = useState(lutrisRunning);
useEffect(() => { setBlockedByLutris(lutrisRunning); }, [lutrisRunning]);
```

- `setChange(change)`: `setDraft((current) => setDraftChange(current, change))`.
- `removeEntry(entry)`: se houver draft para `draftKey(entry)` e `entry.local` for `null`/`undefined`, apenas apague o draft (`removeDraftChange`); senão `setChange(changeFor(entry, null, true))`. Remover um valor herdado recém-editado não deve gravar um `remove` no arquivo.
- `discardDraft`: `setDraft(new Map())`; `onDirtyChange?.(false)`.
- `useEffect(() => onDirtyChange?.(draft.size > 0), [draft])` (o callback pode mudar de identidade a cada render; o efeito só precisa rodar quando o rascunho muda).
- `resolveValue(entry, draft)` alimenta `OptionRow` e `OptionControl`.
- `onToggle`: `setChange(changeFor(entry, next))`.
- `onRequestText`: abre `TextPrompt` com `String(resolve.value ?? "")`; no `onApply`, converta quando `mode === "number"` (`Number(value.replace(",", "."))`) antes de `changeFor`, senão o YAML grava string em opção `range`.
- `onRequestChoice`: abre `ChoiceModal`; `onPick` aplica `changeFor(entry, value)`; `onCustom` abre `TextPrompt`.
- `onRequestMapping`: abra `MappingEditor` com `mode = entry.section === "system" && entry.option === "env" ? "env" : "map"`, `section={entry.section}`, `option={entry.option}`, `value = resolve.value ?? {}`, `origins={entry.effectiveOrigins ?? undefined}` e `canRemoveKey={(key) => !entry.effectiveOrigins?.[key] || entry.effectiveOrigins[key] === localOrigin}`; `onApply` aplica todas as changes. `localOrigin` = `scope.kind === "system" ? "system" : scope.kind === "runner" ? "runner" : "game"`. **Não** use `entry.kind` para decidir: `env` é do tipo `mapping`, e o mesmo tipo também cobre `overrides` (que substitui o mapa inteiro).
- `onPickPath`: `const picked = await api.pickPath(entry.kind === "directory" || entry.kind === "folder"); if (picked) setChange(changeFor(entry, picked));`
- `remove` no `OptionRow` quando `dirty || (entry.local !== null && entry.local !== undefined)`; chama `removeEntry(entry)`.

Salvar:

```tsx
const save = async () => {
  if (!view) return;
  setSaving(true);
  try {
    const result = await api.applyConfigChanges(scope, [...draft.values()], view.hash);
    setView(result.view);
    onView?.(result.view);
    setDraft(new Map());
    setDiffOpen(false);
    setBlockedByLutris(false);
    onDirtyChange?.(false);
    onToast({
      tone: "success",
      title: "Configuração salva",
      detail: `${result.entry.changes.length} alteração(ões) · backup criado`,
      action: {
        label: "Desfazer",
        onClick: () => {
          void api.undoConfig(scope).then((undo) => {
            setView(undo.view);
            onView?.(undo.view);
            onToast({ tone: "info", title: "Alteração desfeita" });
          }).catch((cause) => onToast({ tone: "danger", title: "Não foi possível desfazer", detail: errorText(cause) }));
        },
      },
    });
  } catch (cause) {
    const code = (cause as { code?: string })?.code;
    if (code === "config_stale") setStale(true);
    else if (code === "lutris_running_config") {
      setBlockedByLutris(true);
      onToast({ tone: "info", title: "O Lutris está aberto", detail: "Feche o Lutris para salvar a configuração." });
    } else {
      onToast({ tone: "danger", title: "Não foi possível salvar", detail: errorText(cause) });
    }
  } finally {
    setSaving(false);
  }
};
```

- `blocked = lutrisRunning || blockedByLutris`; mostre o banner de bloqueio quando `blocked`, mesmo que a prop tenha ficado velha.
- `SaveBar` aparece quando `draft.size > 0`; `disabled={saving || blocked}`; `disabledReason` explica (“Feche o Lutris para salvar”).
- `onReview` abre `DiffModal` com `buildDiff(view, draft)`.
- `DiffModal` `onConfirm={save}`; `onClose` também deve limpar `pendingRaw` e fechar o gate (`setRawGate(false)`) — cancelar a revisão não deixa a pergunta “Salvar e abrir?” presa atrás.
- `stale` renderiza `ConfirmModal` com “O arquivo mudou fora do Deck. Recarregue antes de salvar.”, botão “Recarregar” que chama `discardDraft()`, `setStale(false)` e `load()`; `onCancel` faz `setStale(false)`.
- `ConfigPaneHandle.isDirty` devolve `draft.size > 0`; `discardDraft` limpa.
- `ConfigPaneHandle.reload` descarta o rascunho e relê o arquivo (`discardDraft(); void load()`). Recarregar é uma ação explícita de descarte; o cabeçalho deve deixar isso claro.

- [ ] **Step 6: SettingsScreen protege a saída**

- confirme que `onToast` e `lutrisRunning` já estão desestruturados em `SettingsScreen` (a Task 11 fez isso) e repasse ambos a cada `<ConfigPane>`.
- mantenha `dirtyScopes` em um `useRef(new Map<string, boolean>())` e um estado `dirtyCount` para renderizar.
- `onDirtyChange` de cada pane atualiza o mapa e o contador. Use um handler `useCallback` que só chama `setDirtyCount` quando o valor daquela chave realmente muda (`if (dirtyScopes.current.get(key) === dirty) return;`); sem essa guarda o efeito do pane pode re-renderizar em loop ao trocar de aba.
- `isDirty()` devolve `dirtyCount > 0` (não leia o mapa no render).
- `requestClose`:
  - se não há rascunho, chama `onBack`.
  - se há, abre `ConfirmModal` “Descartar alterações?” com “Descartar e sair” (chama `discardAll` e `onBack`) e “Continuar editando”.
- `discardAll` itera `paneRefs.current.values()` e chama `discardDraft`.
- O `SettingsHeader` recebe `onBack={requestClose}` (não `onBack` direto).
- `SettingsHandle` expõe `isDirty`, `requestClose` e `removeFocused`.
- `removeFocused`: pega `document.activeElement`, sobe até `.option-row` e clica no `[data-settings-remove]` daquela linha; se não houver, não faz nada.
- Em `App.tsx`, no `switch` do ramo `route === "settings"`, adicione:

```tsx
case "context":
  settingsRef.current?.removeFocused();
  return;
```

- Em `App.tsx`, antes do `switch` do ramo `route === "settings"`, trate o modal aberto:

```tsx
const dialogs = document.querySelectorAll<HTMLElement>('[role="dialog"]:not([hidden])');
const dialog = dialogs[dialogs.length - 1];
if (dialog) {
  if (message.kind === "nav" && message.direction) {
    moveFocus(message.direction, dialog);
    return;
  }
  if (message.kind === "button" && message.button === "back") {
    dialog.querySelector<HTMLElement>("[data-modal-close]")?.click();
    return;
  }
  if (message.kind === "button" && message.button === "confirm") {
    activateActive();
    return;
  }
  if (message.kind === "button") return;
}
```

O `return` final impede que LB/RB/X/Y ajam na tela por trás do modal. O `confirm` ativa o botão focado dentro do modal (o foco inicial é o Cancelar).

Todo modal criado nesta tarefa precisa de `role="dialog"`, `aria-modal="true"` e um botão de cancelar/fechar com `data-modal-close`. O foco inicial é o botão seguro (Cancelar), não o destrutivo.

- [ ] **Step 7: CSS dos controles e modais**

Adicione estilos para `.option-toggle` (pílula com estados on/off), `.option-value`, `.option-value--mono`, `.option-row__remove`, `.option-row.is-dirty`, `.savebar`, `.diff-modal`, `.diff-row`, `.diff-row__before`, `.diff-row__after`, `.mapping-editor`, `.mapping-row`, `.prompt-*` (reaproveite `.search-*` onde possível), `.confirm-modal`. O `SaveBar` fica `position: sticky; bottom: 0` dentro do `.settings__body` para não cobrir a HintBar; em telas pequenas, `bottom: 0` e padding extra no fim do body.

- [ ] **Step 8: Build**

Run: `pnpm build`
Expected: PASS. Corrija tipos de `Choice.value` (unknown) e o `Map` do rascunho.

- [ ] **Step 9: Verificação manual no preview**

Run: `pnpm dev`; em Ajustes → Sistema:
1. Alterar um toggle: a linha fica “alterado”, a SaveBar aparece com “1 alteração”.
2. Abrir uma opção de texto: o teclado virtual aparece; digitar e Aplicar atualiza o valor.
3. Abrir uma opção `choice`: escolher outro valor.
4. Revisar e salvar: o diff mostra antes/depois; Aplicar salva; a view recarrega e o rascunho zera.
5. Desfazer pelo toast restaura o valor anterior.
6. Alterar duas opções e pressionar B: aparece “Descartar alterações?”; cancelar mantém o rascunho.
7. `X` sobre uma linha alterada remove o override (no demo, volta ao valor efetivo anterior).

- [ ] **Step 10: Commit**

```bash
git add src/lib/settings-draft.ts src/components/ConfirmModal.tsx src/components/settings src/components/SearchOverlay.tsx src/screens/Settings.tsx src/App.tsx src/styles/app.css
git commit -m "feat(ui): edit config drafts with diff and save"
```
---

## Task 13: YAML bruto, histórico, undo e estados de conflito

**Files:**
- Create: `src/components/settings/RawEditor.tsx`
- Create: `src/components/settings/HistoryPanel.tsx`
- Modify: `src/components/settings/ConfigPane.tsx`
- Modify: `src/components/settings/SettingsHeader.tsx`
- Modify: `src/screens/Settings.tsx`
- Modify: `src/App.tsx` (fechar modal com B e navegar dentro do modal)
- Modify: `src/styles/app.css`

**Interfaces:**
- Produces:
  - `RawEditor({ scope, lutrisRunning, onSaved, onClose, onToast })`
  - `HistoryPanel({ scope, lutrisRunning, undoDisabledReason?, onRestored, onClose, onToast })`
  - `ConfigPaneHandle` ganha `openRaw(): void` e `openHistory(): void`
  - `SettingsHeader` aceita `actions?: React.ReactNode`
- Consumes: `api.rawConfig`, `api.saveRawConfig`, `api.configHistory`, `api.undoConfig`, `ConfigView`.

- [ ] **Step 1: Modais novos com o mesmo contrato**

Todo modal novo (`RawEditor`, `HistoryPanel`) deve ter `role="dialog"`, `aria-modal="true"` e um botão de fechar/cancelar com `data-modal-close`, como os modais da Task 12. O botão de cancelar é o primeiro foco; o App já fecha o modal com B e navega dentro dele. Confirme também que `TextPrompt`, `ChoiceModal`, `MappingEditor`, `DiffModal` e `ConfirmModal` têm esses atributos.

- [ ] **Step 2: RawEditor**

```tsx
export function RawEditor({
  scope, lutrisRunning, onSaved, onClose, onToast,
}: {
  scope: ConfigScope;
  lutrisRunning: boolean;
  onSaved: (view: ConfigView) => void;
  onClose: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
```

- ao montar, `api.rawConfig(scope)`; estados `loading`, `error`, `raw`, `text`, `saving`.
- cabeçalho: caminho, hash curto, aviso “O Lutris reescreve este arquivo; comentários não sobrevivem.”
- se `lutrisRunning`, mostre o banner de bloqueio e desabilite **Salvar**.
- `<textarea className="raw-editor__text" spellCheck={false} value={text} onChange={...} />`; monospace, `min-height: 50vh`.
- rodapé: contagem simples de linhas (`text.split("\n").length`), “N linhas”, e diff resumido: compare com `raw.text` e mostre `+X −Y` usando `countLineChanges(before, after)` (implemente com `split("\n")` e contagem de linhas iguais por índice; não precisa de LCS).
- Salvar:
  ```tsx
  const save = async () => {
    setSaving(true);
    try {
      const result = await api.saveRawConfig(scope, text, raw.hash);
      onSaved(result.view);
      onClose();
      onToast({
        tone: "success",
        title: "YAML bruto salvo",
        detail: "Backup e entrada no histórico criados.",
        action: {
          label: "Desfazer",
          onClick: () => {
            void api.undoConfig(scope).then((undo) => {
              onSaved(undo.view);
              onToast({ tone: "info", title: "YAML bruto restaurado" });
            }).catch((cause) => {
              onToast({ tone: "danger", title: "Não foi possível desfazer", detail: errorText(cause) });
            });
          },
        },
      });
    } catch (cause) {
      const code = (cause as { code?: string })?.code;
      if (code === "config_stale") setStale(true);
      else onToast({ tone: "danger", title: "Não foi possível salvar o YAML", detail: errorText(cause) });
    } finally {
      setSaving(false);
    }
  };
  ```
- erro `config_stale`: mostra bloco “o arquivo mudou; recarregue” com botão que refaz `api.rawConfig`; não sobrescreve.
- botão Cancelar com `data-modal-close`; B fecha pelo App.
- texto vazio é permitido (arquivo vazio), mas se não vazio o backend valida YAML.

- [ ] **Step 3: HistoryPanel**

```tsx
export function HistoryPanel({
  scope, lutrisRunning, undoDisabledReason, onRestored, onClose, onToast,
}: {
  scope: ConfigScope;
  lutrisRunning: boolean;
  undoDisabledReason?: string;
  onRestored: (view: ConfigView) => void;
  onClose: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
```

- carrega `api.configHistory(scope)`; lista em ordem reversa (mais recente primeiro).
- cada entrada mostra:
  - `kind`: `apply` → “Gravação”, `raw` → “YAML bruto”, `undo` → “Desfazer”;
  - data `new Date(at * 1000).toLocaleString("pt-BR")`;
  - resumo das mudanças: para `apply`, `section.key` ou `key.subkey`: `before → after`; para `raw` (ou qualquer entrada com `changes` vazio), “arquivo inteiro”; para `undo`, “desfaz a entrada <undoes>”. Nunca indexe `changes[0]` sem conferir o tamanho;
  - backup (`backup`) e `created` (“arquivo criado”).
- `canUndo`: existe uma entrada com `kind !== "undo"` cujo `id` não aparece em nenhum `undoes`; e é a mais recente nessa condição.
- botão “Desfazer última”:
  - desabilitado se `!canUndo`, `undoDisabledReason` ou `lutrisRunning`; mostre o motivo (“Feche o Lutris para desfazer”, “Descarte o rascunho antes de desfazer”).
  - confirma com `ConfirmModal` (“Desfazer a última gravação? O estado atual será salvo em backup.”).
  - chama `api.undoConfig(scope)`, `onRestored(result.view)`, recarrega o histórico e mostra toast.
  - erro `config_stale`: toast “o arquivo mudou depois; desfaça manualmente”. Erro `lutris_running_config`: toast “feche o Lutris”.
- painel lateral/drawer com scrim; `data-modal-close` no botão Fechar; B fecha.

- [ ] **Step 4: ConfigPane liga raw e histórico**

- `ConfigPaneHandle`:

```ts
export interface ConfigPaneHandle {
  reload: () => void;
  openRaw: () => void;
  openHistory: () => void;
  isDirty: () => boolean;
  discardDraft: () => void;
}
```

- estado `rawOpen`, `historyOpen`, `pendingRaw`, `rawGate`.
- `openRaw()`:
  - se `draft.size === 0`, `setRawOpen(true)`.
  - senão `setRawGate(true)`; o gate oferece “Salvar e abrir” (`setPendingRaw(true); setDiffOpen(true)`), “Descartar e abrir” (`discardDraft(); setRawOpen(true)`) e “Cancelar”.
- no `save()`, depois do sucesso: `if (pendingRaw) { setPendingRaw(false); setRawOpen(true); }`.
- `openHistory()`: `setHistoryOpen(true)` (não bloqueia por rascunho; o undo fica desabilitado enquanto houver rascunho).
- renderize `RawEditor` e `HistoryPanel` quando abertos, passando `lutrisRunning`, `onSaved={(next) => { setView(next); setDraft(new Map()); onDirtyChange?.(false); }}` e `onRestored` igual.
- `HistoryPanel undoDisabledReason={draft.size > 0 ? "Descarte o rascunho antes de desfazer." : undefined}`.

- [ ] **Step 5: Cabeçalho com ações de arquivo**

- `SettingsHandle` ganha `openHistory(): void`; a implementação chama `paneRefs.current.get(activeKey)?.openHistory()`.
- Em `App.tsx`, no ramo de `route === "settings"`, adicione:

```tsx
case "secondary":
  settingsRef.current?.openHistory();
  return;
```

- Em `SettingsScreen`, adicione ao `SettingsHeader`:

```tsx
actions={
  <>
    <button
      type="button"
      className="btn btn--ghost"
      data-focusable
      disabled={!activeView}
      onClick={() => activeView && void api.openPath(activeView.targetPath)}
    >
      <FolderOpen size={16} aria-hidden="true" /> Abrir arquivo
    </button>
    <button
      type="button"
      className="btn btn--ghost"
      data-focusable
      onClick={() => paneRefs.current.get(activeKey)?.openRaw()}
    >
      <FileCode2 size={16} aria-hidden="true" /> YAML bruto
    </button>
    <button
      type="button"
      className="btn btn--ghost"
      data-focusable
      onClick={() => paneRefs.current.get(activeKey)?.openHistory()}
    >
      <History size={16} aria-hidden="true" /> Histórico
    </button>
  </>
}
```

Importe `FileCode2`, `FolderOpen` e `History` de `lucide-react`. O `activeKey` é a chave do pane da aba atual (`system`, `runner:<slug>`, `game:<id>`).

- [ ] **Step 6: Estado degradado e arquivo ausente**

- se `view.degraded`, além do aviso já existente, o botão “YAML bruto” do cabeçalho fica em destaque (`btn--primary`) e o texto diz “catálogo indisponível; edite pelo YAML bruto”.
- se `!view.exists`, o cabeçalho mostra “arquivo será criado” e o YAML bruto abre vazio com `hash` de arquivo ausente.
- se `view.groups.length === 0` e não degradado, mantenha “Nenhuma opção neste arquivo” e as ações de YAML bruto/histórico disponíveis.

- [ ] **Step 7: Build e verificação manual**

Run: `pnpm build`
Expected: PASS.

Run: `pnpm dev`:
1. Abrir YAML bruto de Sistema; editar uma linha; salvar; a view recarrega; o toast oferece Desfazer.
2. Abrir Histórico; a entrada “YAML bruto” aparece com data e diff; Desfazer restaura o texto.
3. Com rascunho sujo, abrir YAML bruto: aparece o gate; “Descartar e abrir” funciona; “Salvar e abrir” salva e então abre o editor.
4. Com rascunho sujo, abrir Histórico: “Desfazer última” fica desabilitado com o motivo.
5. B fecha cada modal sem sair da tela.

- [ ] **Step 8: Commit**

```bash
git add src/components/settings/RawEditor.tsx src/components/settings/HistoryPanel.tsx src/components/settings/ConfigPane.tsx src/components/settings/SettingsHeader.tsx src/screens/Settings.tsx src/App.tsx src/styles/app.css
git commit -m "feat(ui): add raw YAML editor and config history"
```

---

## Task 14: Configuração por jogo na página do jogo

**Files:**
- Modify: `src/screens/Settings.tsx`
- Modify: `src/App.tsx`
- Modify: `src/components/GamePage.tsx`
- Modify: `src/lib/format.ts` (use `runnerName`; já exportado)
- Modify: `src/styles/app.css`

**Interfaces:**
- Consumes: `SettingsScreen.game`, `SettingsHandle`, `ConfigPane` com `scope: { kind: "game"; gameId }`.
- Produces: `handleConfigure` abre a rota `settings` com `settingsGame`; voltar retorna à página do jogo e foca **Configurar**.

- [ ] **Step 1: Tabs do modo jogo**

Em `SettingsScreen`, quando `game` não é nulo:
- tabs: `Jogo`, `runnerName(game.runner) ?? "Runner"`, `Sistema`; se `game.runner` for nulo, mostre só `Jogo` e `Sistema`.
- quando `game` muda (ou a tela monta com jogo), `useEffect` define `tab` inicial como `"game"`; sem jogo, `"system"`.
- a aba `Jogo` usa `sections={["game"]}`; a aba do runner usa `sections={[game.runner]}`; `Sistema` usa `sections={["system"]}`.
- **um único** `<ConfigPane>` é renderizado para `{ kind: "game", gameId: game.id }`; apenas a prop `sections` muda. Não use `key` que inclua as seções: o rascunho, o hash e a view são do arquivo inteiro.
- `activeKey = "game:<id>"`.
- o cabeçalho mostra `game.configPath` (ou “sem arquivo de configuração”) e o subtítulo “As mudanças vão apenas para o arquivo deste jogo.”
- se `game.configPath` for nulo, renderize um estado explicando que o Lutris não registrou um arquivo para este jogo e ofereça “Abrir Lutris”; não tente adivinhar um caminho.

- [ ] **Step 2: App abre e fecha a configuração do jogo**

Em `App.tsx`:

```tsx
const handleConfigure = useCallback(() => {
  const page = stateRef.current.gamePage;
  if (!page) return;
  setSettingsGame(page);
  setPanelGame(null);
  setSearchOpen(false);
  setZone("nav");
  setRoute("settings");
  void api.environment().then(setEnvironment).catch(() => {});
}, []);
```

- `handleBackFromSettings`:
  - se `settingsGame`, `setRoute("game")` e, após 90 ms, `focusFirst(".game-page [data-game-configure]")`;
  - senão `setRoute("home")`.
- não limpe `gamePage` ao entrar em Ajustes; a página do jogo precisa continuar montada para o retorno.
- no `go`, se a rota atual é `settings` e `settingsRef.current?.isDirty()`, bloqueie a navegação de topo:

```tsx
pushToast({
  tone: "info",
  title: "Salve ou descarte as alterações",
  detail: "Pressione B para sair e descartar o rascunho.",
});
return;
```

- LB/RB de topo passam pelo mesmo `go`, então também ficam bloqueados com rascunho sujo.
- `handleGamepad` no ramo de settings continua igual; o B chama `requestClose`, que abre o modal de descarte quando necessário.

- [ ] **Step 3: GamePage aponta para a nova tela**

Em `GamePage.tsx`:
- adicione `data-game-configure` ao botão **Configurar**:

```tsx
<button
  type="button"
  className="btn btn--ghost"
  data-focusable
  data-game-configure
  onClick={onConfigure}
>
  <Settings2 size={17} aria-hidden="true" /> Configurar
</button>
```

- troque a nota do rodapé para:

```tsx
<p className="game-page__note">
  “Configurar” edita apenas o arquivo deste jogo. As opções de runner e
  sistema mostradas ali também são gravadas neste arquivo, sem afetar os
  outros jogos. “Desinstalar” abre o Lutris para você decidir.
</p>
```

- [ ] **Step 4: Foco e HintBar**

- o efeito de foco da rota `settings` (Task 10) foca a aba ativa; em modo jogo, defina `tab = "game"` no efeito para o primeiro foco ser **Jogo**.
- a HintBar em `settings` já mostra A Editar, B Voltar, X Remover, Y Histórico, LB/RB Seção.
- ao voltar, o foco vai para **Configurar**, não para **Jogar**.

- [ ] **Step 5: Build**

Run: `pnpm build`
Expected: PASS.

- [ ] **Step 6: Teste manual do arquivo do jogo**

No app nativo (não no preview), com um jogo de teste:
1. Anote os hashes de `system.yml` e `runners/wine.yml`:

```bash
sha256sum ~/.local/share/lutris/system.yml ~/.local/share/lutris/runners/wine.yml
```

2. Abra o jogo → **Configurar**; edite uma opção na aba **Jogo**; salve.
3. Confira que os dois hashes acima **não mudaram** e que o arquivo `games/<config>.yml` do jogo mudou:

```bash
sha256sum ~/.local/share/lutris/system.yml ~/.local/share/lutris/runners/wine.yml
ls -l ~/.local/share/lutris/games/
```

4. Edite uma opção de runner na aba do runner e uma de sistema na aba Sistema; salve; confirme que **o mesmo arquivo do jogo** recebeu as seções `wine:` e `system:`.
5. Remova um override com X, salve e confirme que o valor efetivo herdado voltou.
6. Volte com B; a página do jogo abre com o foco em **Configurar**.

- [ ] **Step 7: Commit**

```bash
git add src/screens/Settings.tsx src/App.tsx src/components/GamePage.tsx src/lib/format.ts src/styles/app.css
git commit -m "feat(ui): configure a game from its own file"
```

---

## Task 15: Ajustes do Deck, remapeamento e comportamento

**Files:**
- Create: `src/components/settings/DeckPane.tsx`
- Create: `src/lib/controller.ts`
- Modify: `src/screens/Settings.tsx`
- Modify: `src/App.tsx`
- Modify: `src/styles/app.css`

**Interfaces:**
- Produces:
  - `PHYSICAL_LABELS: Record<PhysicalButton, string>`
  - `ACTION_LABELS: Record<keyof ControllerMap, string>`
  - `DeckPane({ physicalPress, onSaved, onToast })`
  - App: `pendingUninstall`, `confirmUninstall`, classe `app--reduce-motion`
- Consumes: `api.deckSettings`, `api.saveDeckSettings`, `GamepadMessage.physical`, `PhysicalPress`.

- [ ] **Step 1: Rótulos compartilhados**

`src/lib/controller.ts`:

```ts
import type { ControllerMap, PhysicalButton } from "./types";

export const PHYSICAL_LABELS: Record<PhysicalButton, string> = {
  south: "Sul (A/✕)",
  east: "Leste (B/○)",
  north: "Norte (X/△)",
  west: "Oeste (Y/□)",
  start: "Start",
  select: "Select/View",
  lb: "LB/L1",
  rb: "RB/R1",
  lt: "LT/L2",
  rt: "RT/R2",
};

export const ACTION_LABELS: Record<keyof ControllerMap, string> = {
  confirm: "Confirmar",
  back: "Voltar",
  context: "Contexto",
  secondary: "Secundário",
  menu: "Menu",
  view: "Visualizar",
  lb: "Seção anterior (LB)",
  rb: "Próxima seção (RB)",
  lt: "Página acima (LT)",
  rt: "Página abaixo (RT)",
};

export function physicalForAction(
  controller: ControllerMap | null | undefined,
  action: keyof ControllerMap,
): PhysicalButton | undefined {
  return controller?.[action];
}
```

- [ ] **Step 2: DeckPane**

```tsx
export function DeckPane({
  physicalPress,
  onSaved,
  onToast,
}: {
  physicalPress: PhysicalPress | null;
  onSaved: (settings: DeckSettings) => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
```

- carrega `api.deckSettings()`; estados `settings`, `loading`, `error`, `capturing: keyof ControllerMap | null`, `listAction: keyof ControllerMap | null`, `saving`.
- seções “Controle” e “Comportamento”.
- cada ação do mapa vira uma linha com `ACTION_LABELS`, o físico atual (`PHYSICAL_LABELS[settings.controller[action]]`), botão **Capturar** (`data-focusable`) e botão **Escolher na lista**.
- **Capturar**: guarde `captureBaseline = physicalPress?.seq ?? 0` em um `useRef` e faça `setCapturing(action)`; **não** use o `physicalPress` que abriu o overlay (ele pertence ao A que ativou o botão e seria capturado por engano). Mostre um overlay `data-capture-modal` com `role="dialog"`, `aria-modal="true"` e “Pressione qualquer botão do controle (A/B, LB/RB, Start…).” com Cancelar (`data-modal-close`). Um `useEffect` observa `physicalPress?.seq`; se `capturing` e `physicalPress.seq > captureBaseline.current`, chama `assign(action, physicalPress.button)` e fecha a captura. Todos os botões físicos são capturáveis, inclusive `back`; para cancelar sem mapear, use o botão Cancelar (teclado/mouse) ou Esc.
- Em `App.tsx`, **antes** do tratamento genérico de `[role="dialog"]` da Task 12, trate a captura: se `document.querySelector("[data-capture-modal]")` existir, deixe `nav` mover o foco e faça `return` para qualquer `message.kind === "button"`. O `physicalPress` já foi registrado no início de `handleGamepad`; sem esse `return`, o App clicaria no Cancelar focado e o botão pressionado nunca seria capturado.
- **Escolher na lista**: `ChoiceModal` com as 10 opções de `PHYSICAL_LABELS` (valor = físico); a atribuição é feita pelo `assign` com troca.
- `assign(action, physical)`:
  - se o físico já é o atual de `action`, não faça nada;
  - ache outra ação `owner` com o mesmo físico; se existir, **troque**: `next.controller[action] = physical` e `next.controller[owner] = settings.controller[action]`; toast de sucesso “Trocado com {ACTION_LABELS[owner]}”;
  - senão, apenas `next.controller[action] = physical`;
  - `save(next)`. A troca preserva a bijeção 10×10 e o `validate_settings` do backend nunca vê duplicata.
- `save(next)`:
  ```tsx
  const previous = settings;
  setSettings(next);           // otimista
  setSaving(true);
  try {
    const saved = await api.saveDeckSettings(next);
    setSettings(saved);
    onSaved(saved);
    onToast({ tone: "success", title: "Ajuste do Deck salvo" });
  } catch (cause) {
    setSettings(previous);     // rollback
    onToast({ tone: "danger", title: "Não foi possível salvar o ajuste", detail: errorText(cause) });
  } finally {
    setSaving(false);
    setCapturing(null);
    setListAction(null);
  }
  ```
- comportamento: dois toggles (`role="switch"`) que chamam `save` imediatamente:
  - “Confirmar antes de desinstalar” → `behavior.confirmDestructive`;
  - “Reduzir movimento” → `behavior.reduceMotion`.
- nota fixa: “Guide continua fixo: segure para voltar ao jogo. O mapeamento vale na hora, sem reiniciar. Tema claro, i18n e sons chegam no Marco 5.”
- loading skeleton e erro com “Tentar de novo”.

- [ ] **Step 3: SettingsScreen liga o Deck**

- na aba `deck` (modo global), renderize:

```tsx
<DeckPane
  physicalPress={physicalPress}
  onSaved={onDeckSettingsChange}
  onToast={onToast}
/>
```

- `SettingsScreen` já recebe `physicalPress` e `onDeckSettingsChange` desde a Task 10; **desestruture ambos** (só agora eles passam a ser usados, então a Task 10 não os desestruturou para não quebrar `noUnusedParameters`) e repasse. Do mesmo jeito, `lutrisRunning`/`onToast` já foram desestruturados na Task 11 e continuam disponíveis.
- na aba `deck`, esconda as ações de arquivo do cabeçalho (YAML bruto, Histórico, Abrir arquivo), porque não há arquivo do Lutris nesse escopo.
- não monte o `DeckPane` em modo jogo.

- [ ] **Step 4: App aplica comportamento e confirmação**

- classe do shell:

```tsx
<div className={`app ${deckSettings?.behavior.reduceMotion ? "app--reduce-motion" : ""}`} data-family={family}>
```

- adicione `const [pendingUninstall, setPendingUninstall] = useState(false);` junto aos demais estados do App.
- `handleUninstall` vira:

```tsx
const runUninstall = useCallback(() => {
  pushToast({
    tone: "info",
    title: "Desinstalação pelo Lutris",
    detail: "O Deck não apaga arquivos de jogo. Abra o Lutris para desinstalar.",
  });
  handleOpenLutris();
}, [handleOpenLutris, pushToast]);

const handleUninstall = useCallback(() => {
  if (deckSettings?.behavior.confirmDestructive === false) {
    runUninstall();
    return;
  }
  setPendingUninstall(true);
}, [deckSettings, runUninstall]);
```

- renderize o modal no fim do App:

```tsx
{pendingUninstall && (
  <ConfirmModal
    title="Desinstalar pelo Lutris?"
    message="O Deck não apaga arquivos. O Lutris será aberto para você decidir."
    confirmLabel="Abrir Lutris"
    tone="danger"
    onConfirm={() => { setPendingUninstall(false); runUninstall(); }}
    onCancel={() => setPendingUninstall(false)}
  />
)}
```

- o modal deve ficar fora do `<main inert>` e fechar com B/Esc via `data-modal-close`.
- adicione `pendingUninstall` ao `stateRef` e, no começo de `handleGamepad`, trate o modal antes das rotas:

```tsx
if (current.pendingUninstall) {
  if (message.kind === "nav" && message.direction) {
    moveFocus(message.direction);
    return;
  }
  if (message.kind === "button" && message.button === "back") {
    setPendingUninstall(false);
    return;
  }
  if (message.kind === "button" && message.button === "confirm") {
    activateActive();
    return;
  }
  return;
}
```

- `handleUninstall` continua sendo passado para `GamePage` sem mudança de assinatura.

- [ ] **Step 5: CSS**

- `.app--reduce-motion *`, `.app--reduce-motion *::before`, `.app--reduce-motion *::after`:

```css
animation-duration: 0.001ms !important;
animation-iteration-count: 1 !important;
transition-duration: 0.001ms !important;
scroll-behavior: auto !important;
```

- adicione também o equivalente dentro de `@media (prefers-reduced-motion: reduce)`.
- estilos de `.deck-pane`, `.deck-row`, `.deck-capture`, `.deck-note`; linhas com 44 px, botões alinhados, texto de ajuda curto.

- [ ] **Step 6: Build**

Run: `pnpm build`
Expected: PASS.

- [ ] **Step 7: Teste manual com controle**

No app nativo:
1. Ajustes → Deck; trocar **Confirmar** para Leste e **Voltar** para Sul; os hints da HintBar devem mudar na hora (A/B invertidos).
2. Sem reiniciar, pressionar o botão físico novo de confirmar: a ação executa; o antigo não executa mais.
3. Tentar atribuir a Confirmar o físico que já pertence a Voltar: os dois botões trocam de ação (Confirmar=Leste, Voltar=Sul), com toast “Trocado com Voltar”; a bijeção continua válida.
4. Ativar “Reduzir movimento”: as transições somem; desativar volta.
5. Com “Confirmar antes de desinstalar” ligado, **Desinstalar** abre o modal; cancelar não abre o Lutris. Desligar o toggle e repetir: abre direto.
6. Fechar e reabrir o app: o mapeamento e o comportamento persistem em `~/.config/lutris-deck/settings.json` (0600).

- [ ] **Step 8: Commit**

```bash
git add src/components/settings/DeckPane.tsx src/lib/controller.ts src/screens/Settings.tsx src/App.tsx src/styles/app.css
git commit -m "feat: add deck settings, remapping and behavior"
```

---

## Task 16: Polimento, documentação e smoke real

**Files:**
- Modify: `src/styles/app.css`
- Modify: `docs/PLAN.md`
- Modify: `README.md`
- Modify: `docs/DESIGN.md`
- Modify: `src/screens/Settings.tsx` (apenas ajustes de foco/responsivo, se necessário)

**Interfaces:**
- Consumes: tudo das tarefas anteriores.
- Produces: marco fechado com build, testes e smoke real documentados.

- [ ] **Step 1: Responsivo e acessibilidade**

Em `app.css`:
- `.settings__head` vira coluna em `max-width: 900px`; ações quebram em linha.
- `.settings-tabs` com `overflow-x: auto` e `scrollbar-width: none`; abas com `white-space: nowrap`.
- `.option-row` em `max-width: 760px` vira coluna: texto em cima, controle embaixo; o botão remover fica no canto.
- `@media (max-width: 480px)`: fonte de ajuda 0.82rem, `padding-inline: 16px`, `padding-bottom` extra no `.settings__body` para o SaveBar sticky não cobrir o último item, alvos de 48 px.
- `.settings__body` recebe `data-scroll-root` para LT/RT funcionarem.
- foco visível: `:focus-visible` com outline de 2 px no accent e offset 3 px; não remova o outline existente.
- garanta que `.settings` não crie scroll horizontal; `min-width: 0` nos filhos flex.

- [ ] **Step 2: Verificação visual**

Com `pnpm dev`, use o DevTools em 1440×900, 1024×768 e 390×844:
1. Nenhuma sobreposição entre SaveBar, HintBar e conteúdo.
2. Tabs continuam acessíveis por controle em 390 (scroll horizontal).
3. OptionRow não estoura; valores longos usam `overflow-wrap: anywhere`.
4. Modais cabem na tela e o textarea do YAML bruto rola.
5. Contraste dos selos de origem e do texto de ajuda está legível.

- [ ] **Step 3: Documentação**

`docs/PLAN.md`:
- marque o Marco 3 como concluído com a data;
- registre as decisões: schema dinâmico, um arquivo por gravação, journal/undo, sem Vitest, `schema.py` no core;
- liste os caminhos de backup/journal/settings.

`README.md`:
- seção “Configuração” com Ajustes (Sistema/Runners/Deck), Configurar no jogo, YAML bruto, diff, histórico/undo;
- aviso: o Lutris precisa estar fechado; comentários YAML não sobrevivem; `pga.db` nunca é escrito;
- caminhos: `~/.local/share/lutris-deck/config-journal.jsonl`, `~/.local/share/lutris-deck/backups/config/`, `~/.config/lutris-deck/settings.json`;
- controles: A confirmar, B voltar, X remover/contexto, Y secundário/histórico, LB/RB seções, Guide fixo.

`docs/DESIGN.md`:
- regra dos selos de origem (Jogo/Runner/Sistema/Padrão/Não definido) e do override;
- SaveBar por arquivo, diff e estados de bloqueio;
- nada de tema claro/i18n/sons neste marco (Marco 5).

- [ ] **Step 4: Suíte completa**

Run:
```bash
cargo test --manifest-path crates/lutris-core/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
cargo build --manifest-path src-tauri/Cargo.toml
pnpm build
```
Expected: todos PASS; nenhum warning novo.

- [ ] **Step 5: Smoke real (obrigatório para fechar o marco)**

Com o Lutris fechado e o app nativo aberto:
1. **Ajustes → Sistema**: conferir que as opções reais aparecem com rótulos em pt-BR, valor efetivo e origem; `system.yml` tem dezenas de opções.
2. **Ajustes → Runners → wine**: conferir opções de jogo/runner e o default por runner; abrir PCSX2 (se instalado) e conferir `disable_runtime` diferente do padrão base.
3. Editar um bool, revisar o diff, salvar; conferir backup novo em `~/.local/share/lutris-deck/backups/config/` e entrada em `config-journal.jsonl` (0600).
4. Desfazer pelo toast e conferir que o arquivo voltou ao conteúdo anterior.
5. **YAML bruto** em Sistema: adicionar uma chave fora do catálogo, salvar, reabrir e desfazer.
6. **Jogo → Configurar**: editar uma opção de jogo, uma de runner e uma de sistema; salvar; conferir por `sha256sum` que `system.yml` e `runners/<runner>.yml` não mudaram e que só `games/<config>.yml` mudou.
7. Remover um override com X; salvar; confirmar que o valor herdado voltou.
8. Abrir o Lutris e tentar salvar: banner de bloqueio, Salvar desabilitado e backend recusando com `lutris_running_config`.
9. Alterar o arquivo por fora e tentar salvar: modal de `config_stale`; recarregar e refazer.
10. **Deck**: remapear um botão, ver o hint mudar sem reiniciar, ativar reduzir movimento e confirmar a desinstalação.

Registre o resultado no `docs/PLAN.md` (data, versão do Lutris, o que passou e o que ficou como limite).

- [ ] **Step 6: Commit final**

```bash
git add src/styles/app.css src/screens/Settings.tsx docs/PLAN.md README.md docs/DESIGN.md
git commit -m "docs: finish milestone 3 and document config editing"
```

---

## Execution Handoff

**Plano completo e salvo em `docs/superpowers/plans/2026-12-04-marco-3-configuracoes.md`.**

Duas formas de executar:

1. **Subagent-Driven (recomendado)** — um subagente por tarefa, com revisão entre tarefas. Use `superpowers:subagent-driven-development`; cada tarefa tem arquivos, interfaces e testes próprios.
2. **Inline** — execute neste sessão com `superpowers:executing-plans`, em lotes de tarefas e checkpoints.

Antes de começar, decida a **Task 0** (repositório git). Se recusar, cada “Commit” vira um checkpoint de testes/build.
