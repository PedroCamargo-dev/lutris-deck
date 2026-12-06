# ROM Manual Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Permitir cadastrar ROMs sem hash reconhecido no Lutris, com sugestão de plataforma e um modo ROM/Emulador no “Adicionar local”.

**Architecture:** O core ganha um catálogo puro de plataformas e sugestão por extensão (`roms.rs`), mais um caminho de escrita `add_rom_game` que usa um helper Python embutido e o `DEFAULT_INSTALLERS` do Lutris. O Tauri expõe três comandos; o React reutiliza um formulário `RomManualForm` na importação (fallback) e no “Adicionar local” (modo ROM).

**Tech Stack:** Rust 2024, Lutris 0.5.22 Python modules, Tauri 2, React 19, TypeScript, Vite, pnpm.

**Spec:** `docs/superpowers/specs/2026-12-06-rom-manual-design.md`

## Global Constraints

- Escrita no `pga.db` só com Lutris fechado, backup `0600`, fsync e rollback; nunca mover/apagar a ROM.
- Plataformas: snapshot das 44 entradas de `DEFAULT_INSTALLERS` do Lutris 0.5.22; o helper Python é a autoridade final.
- Nenhuma dependência nova (Rust, Python ou npm).
- Textos de UI em pt-BR; controles com `data-focusable` e fluxo 10-foot.
- `RomManualInput` é `{file, name, platform}`; `platform_label` é derivado no Rust e enviado só ao helper.
- O importador por hash não muda de comportamento, exceto pelos campos de sugestão nos resultados com erro.
- Comandos de verificação: `cargo test --manifest-path crates/lutris-core/Cargo.toml`, `cargo test --manifest-path src-tauri/Cargo.toml`, `pnpm build`.

## Review Focus

- **Caminhos com espaços, acentos e Unicode:** o payload vai como JSON em `argv`, sem interpolação de shell; a sugestão não pode entrar em pânico.
- **Extensão em caixa alta ou arquivo sem extensão:** a sugestão é case-insensitive; sem extensão retorna `None`.
- **Colisão de slug:** o helper recusa nome já existente e o rollback deixa `pga.db` e `games/` intactos (smoke com XDG temporário na Task 2).
- **Lutris aberto, Python ausente ou ROM removida após a seleção:** erro claro, sem escrita parcial.
- **Lista longa de 44 plataformas no controle:** o `ChoiceModal` rola e mantém foco.
- **Arquivo não-ROM ou extensão ambígua (`.iso`, `.cue`, `.zip`):** não inventar plataforma; exigir escolha manual.

---

### Task 1: Catálogo de plataformas e sugestão por extensão

**Files:**
- Create: `crates/lutris-core/src/roms.rs`
- Modify: `crates/lutris-core/src/lib.rs`
- Test: `crates/lutris-core/src/roms.rs` (módulo `tests`)

**Interfaces:**
- Consumes: nada.
- Produces:
  - `pub struct RomPlatform { pub id: String, pub label: String, pub runner: String }`
  - `pub struct RomInspection { pub name: String, pub platform: Option<String> }`
  - `pub fn rom_platforms() -> &'static [RomPlatform]`
  - `pub fn find_rom_platform(id: &str) -> Option<&'static RomPlatform>`
  - `pub fn inspect_rom(path: &std::path::Path) -> RomInspection`

- [ ] **Step 1: Write the failing tests**

Add at the end of `roms.rs` (the file can contain only the `tests` module at first):

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::path::Path;

    #[test]
    fn catalog_has_44_unique_platforms() {
        let platforms = rom_platforms();
        assert_eq!(platforms.len(), 44);
        let unique: HashSet<&str> = platforms.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(unique.len(), platforms.len());
        let snes = find_rom_platform("snes").expect("snes no catálogo");
        assert_eq!(snes.runner, "libretro");
        assert_eq!(snes.label, "Super Nintendo (SNES)");
    }

    #[test]
    fn suggests_platform_from_unambiguous_extensions() {
        let cases = [
            ("/roms/Game (USA).sfc", Some("snes")),
            ("/roms/Game.NES", Some("nes")),
            ("/roms/Game.gba", Some("gba")),
            ("/roms/Game.n64", Some("n64")),
            ("/roms/Game.gb", Some("gb")),
            ("/roms/Game.nds", Some("ds")),
            ("/roms/Game.iso", None),
            ("/roms/Game.cue", None),
            ("/roms/Game.zip", None),
            ("/roms/Game", None),
        ];
        for (path, expected) in cases {
            assert_eq!(
                inspect_rom(Path::new(path)).platform.as_deref(),
                expected,
                "{path}"
            );
        }
    }

    #[test]
    fn suggests_name_from_rom_file() {
        assert_eq!(
            inspect_rom(Path::new("/roms/Super_Mario_World (USA).sfc")).name,
            "Super Mario World"
        );
        assert_eq!(
            inspect_rom(Path::new("/roms/Chrono.Trigger [!].sfc")).name,
            "Chrono Trigger"
        );
    }

    #[test]
    fn handles_spaces_accents_and_no_extension_without_panicking() {
        assert_eq!(
            inspect_rom(Path::new("/roms/Jogos/Ação e Aventura.sfc")).name,
            "Ação e Aventura"
        );
        assert_eq!(inspect_rom(Path::new("/roms/README")).platform, None);
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml roms`
Expected: FAIL porque `roms` e a API ainda não existem.

- [ ] **Step 3: Implement `roms.rs` and register the module**

Create `crates/lutris-core/src/roms.rs` with:

- `RomPlatform` e `RomInspection` com `#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]` e `#[serde(rename_all = "camelCase")]`.
- `static ROM_PLATFORMS: std::sync::LazyLock<Vec<RomPlatform>>` com as 44 entradas na ordem do design (Nintendo, Sony, Sega, Atari, Amiga, outros), usando exatamente os ids de `DEFAULT_INSTALLERS` e os rótulos do spec.
- `pub fn rom_platforms() -> &'static [RomPlatform]`.
- `pub fn find_rom_platform(id: &str) -> Option<&'static RomPlatform>`.
- `pub fn inspect_rom(path: &Path) -> RomInspection` chamando `suggest_platform` e `suggest_name`.
- `fn suggest_platform(path: &Path) -> Option<&'static str>`: pega a extensão em minúsculas e usa um `match` com os pares do spec (§6), retornando `None` para ambíguas/ausentes.
- `fn suggest_name(path: &Path) -> String`: `file_stem`, remove um sufixo entre ` (...)`/` [...]` no final, troca `_` e `.` por espaço, colapsa espaços e faz `trim`. Não panique em caminho sem nome.

Add `pub mod roms;` em `crates/lutris-core/src/lib.rs` (mantendo a ordem alfabética/estrutural existente o mais próximo possível).

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml roms`
Expected: PASS nos quatro testes.

- [ ] **Step 5: Commit**

```bash
git add crates/lutris-core/src/roms.rs crates/lutris-core/src/lib.rs
git commit -m "feat(core): add ROM platform catalog and suggestions"
```

---

### Task 2: Caminho de escrita de ROM manual

**Files:**
- Create: `crates/lutris-core/src/rom_add.py`
- Modify: `crates/lutris-core/src/acquisition.rs`
- Test: `crates/lutris-core/tests/acquisition.rs` and the `tests` module in `acquisition.rs`

**Interfaces:**
- Consumes: `roms::{find_rom_platform, inspect_rom}`, `snapshot_configs`, `cleanup_configs_after`, `with_pga_backup`, `slugify`.
- Produces:
  - `pub struct RomManualInput { pub file: String, pub name: String, pub platform: String }`
  - `pub fn add_rom_game(paths: &LutrisPaths, input: &RomManualInput) -> Result<Game>`
  - `pub fn add_rom_game_with<T>(paths: &LutrisPaths, input: &RomManualInput, backup_dir: &Path, helper: impl FnOnce(&RomManualInput) -> Result<T>) -> Result<T>`
  - `RomImportResult` ganha `pub suggested_name: Option<String>` e `pub suggested_platform: Option<String>` com `#[serde(default)]`.

- [ ] **Step 1: Write the failing integration tests**

Append to `crates/lutris-core/tests/acquisition.rs`:

```rust
use lutris_core::acquisition::{RomManualInput, add_rom_game_with};

fn rom_input(root: &Path) -> RomManualInput {
    let rom = root.join("Test Game (USA).sfc");
    std::fs::write(&rom, b"rom").unwrap();
    RomManualInput {
        file: rom.to_string_lossy().into_owned(),
        name: "Test Game".into(),
        platform: "snes".into(),
    }
}

#[test]
fn rom_game_backs_up_pga_before_helper() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let input = rom_input(dir.path());

    add_rom_game_with(&paths, &input, &backups, |_| Ok(())).unwrap();

    let files: Vec<PathBuf> = std::fs::read_dir(&backups)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    assert_eq!(files.len(), 1);
    assert_eq!(
        std::fs::metadata(&files[0])
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(std::fs::read(&paths.db_path).unwrap(), b"original-db");
}

#[test]
fn rom_game_restores_db_and_removes_config_on_helper_error() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let input = rom_input(dir.path());
    let config = paths
        .games_dir
        .as_ref()
        .unwrap()
        .join("test-game-123.yml");

    let result: Result<(), LutrisError> = add_rom_game_with(&paths, &input, &backups, |_| {
        std::fs::write(&paths.db_path, b"mutated-db").unwrap();
        std::fs::write(&config, "game: {}\n").unwrap();
        Err(LutrisError::Config("helper falhou".into()))
    });

    assert!(result.is_err());
    assert_eq!(std::fs::read(&paths.db_path).unwrap(), b"original-db");
    assert!(!config.exists());
}

#[test]
fn rom_game_rejects_invalid_platform_missing_file_and_empty_name() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let mut input = rom_input(dir.path());

    input.platform = "nao-existe".into();
    assert!(add_rom_game_with(&paths, &input, &backups, |_| Ok(())).is_err());

    let mut input = rom_input(dir.path());
    input.file = dir.path().join("missing.sfc").to_string_lossy().into_owned();
    assert!(add_rom_game_with(&paths, &input, &backups, |_| Ok(())).is_err());

    let mut input = rom_input(dir.path());
    input.name = "   ".into();
    assert!(add_rom_game_with(&paths, &input, &backups, |_| Ok(())).is_err());
}
```

Also add unit tests inside `acquisition.rs`’s `tests` module:

```rust
#[test]
fn annotates_failed_imports_with_suggestions() {
    let mut results = vec![
        RomImportResult {
            file: "/roms/Game (USA).sfc".into(),
            name: None,
            platform: None,
            id: None,
            error: Some("hash não reconhecido".into()),
            suggested_name: None,
            suggested_platform: None,
        },
        RomImportResult {
            file: "/roms/ok.bin".into(),
            name: Some("Ok".into()),
            platform: Some("Bin".into()),
            id: Some(1),
            error: None,
            suggested_name: None,
            suggested_platform: None,
        },
    ];

    annotate_rom_suggestions(&mut results);

    assert_eq!(results[0].suggested_name.as_deref(), Some("Game"));
    assert_eq!(results[0].suggested_platform.as_deref(), Some("snes"));
    assert_eq!(results[1].suggested_name, None);
    assert_eq!(results[1].suggested_platform, None);
}

#[test]
fn rom_add_payload_carries_platform_label() {
    let input = RomManualInput {
        file: "/roms/game.sfc".into(),
        name: "Game".into(),
        platform: "snes".into(),
    };
    let payload = build_rom_add_payload(&input).unwrap();
    assert_eq!(payload["platform"], "snes");
    assert_eq!(payload["platform_label"], "Super Nintendo (SNES)");
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml acquisition`
Expected: FAIL porque os tipos e funções ainda não existem.

- [ ] **Step 3: Implement the core write path**

In `crates/lutris-core/src/acquisition.rs`:

- Add `use crate::roms;` and `const ROM_ADD_PY: &str = include_str!("rom_add.py");`.
- Add `RomManualInput` (Serialize + Deserialize, `camelCase`).
- Add the two optional `#[serde(default)]` fields to `RomImportResult`.
- Add `add_rom_game` mirroring `add_local_game`: recusa Lutris aberto, usa `LutrisPaths::deck_data_dir().join("backups")`, e recarrega `Library::open(paths.clone())?.game(added.id)`.
- Add `add_rom_game_with` mirroring `add_local_game_with`: `validate_rom(input)?`, `snapshot_configs`, `with_pga_backup`, `cleanup_configs_after` no erro.
- Add `fn validate_rom(input: &RomManualInput) -> Result<()>`: arquivo `is_file`, nome não vazio e `slugify` não vazio, `roms::find_rom_platform(input.platform.trim()).is_some()`.
- Add `fn build_rom_add_payload(input: &RomManualInput) -> Result<serde_json::Value>`: `{file, name, platform, platform_label}`; usa `find_rom_platform` e erro `Config("plataforma sem instalador padrão: ...")` se não existir.
- Add `fn run_add_rom_helper(paths, input) -> Result<AddedRom>` seguindo `run_add_game_helper`: `python3 -I -c ROM_ADD_PY <payload>`, `env::apply`, XDG, stdout JSON, erro com a última linha do stderr.
- `AddedRom` deserializa `{id, slug, configpath}`; valide `slug`/`configpath` não vazios como no helper local.
- Add `fn annotate_rom_suggestions(results: &mut [RomImportResult])`: só para `error.is_some()`, preenche `suggested_name`/`suggested_platform` via `roms::inspect_rom(Path::new(&file))`.
- Em `import_roms`, depois do `with_pga_backup`, torne o resultado mutável, chame `annotate_rom_suggestions` e devolva.

- [ ] **Step 4: Create `rom_add.py`**

Implemente o script conforme o spec §2:

- ler `json.loads(sys.argv[1])` com `file`, `name`, `platform`, `platform_label`;
- validar `os.path.isfile`, nome/slug, `platform in DEFAULT_INSTALLERS`, slug único via `get_game_by_field`;
- `installer = deepcopy(DEFAULT_INSTALLERS[platform])`;
- substituir `value == "rom"` por `file` dentro de `installer["game"]`;
- `os.makedirs(settings.GAME_CONFIG_DIR, exist_ok=True)`, `write_game_config(slug, installer)`;
- `add_game(name=name, runner=installer["runner"], slug=slug, platform=platform_label, directory=os.path.dirname(file), installed=1, installer_slug="%s-%s" % (slug, installer["runner"]), configpath=configpath)`;
- imprimir `{"id": int(game_id), "slug": slug, "name": name, "platform": platform_label, "runner": installer["runner"], "configpath": configpath}`;
- exceções viram `{"error": str(error)}` + `sys.exit(1)`, igual aos helpers atuais.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: PASS em todos os testes do core, incluindo os novos.

- [ ] **Step 6: Sanity-check the Python helper**

Run: `python3 -m py_compile crates/lutris-core/src/rom_add.py`
Expected: sem saída e código 0.

- [ ] **Step 7: Smoke the helper twice against a temporary XDG**

Crie um `mktemp -d`, copie `~/.local/share/lutris/pga.db` para
`$TMP/lutris/pga.db`, crie uma ROM falsa e rode:

```bash
XDG_DATA_HOME="$TMP" XDG_CONFIG_HOME="$TMP" python3 -I crates/lutris-core/src/rom_add.py \
  '{"file":"'"$TMP"'/Test Game (USA).sfc","name":"Test Game","platform":"snes","platform_label":"Super Nintendo (SNES)"}'
```

Rode o mesmo comando uma segunda vez. Expected: a primeira imprime JSON com
`id`; a segunda imprime `{"error": "..."}` e sai com código 1, sem criar um
segundo registro. Apague o `$TMP` ao final.

- [ ] **Step 8: Commit**

```bash
git add crates/lutris-core/src/rom_add.py crates/lutris-core/src/acquisition.rs crates/lutris-core/tests/acquisition.rs
git commit -m "feat(core): add manual ROM creation through Lutris"
```

---

### Task 3: Expose the IPC commands

**Files:**
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `lutris_core::roms::{RomPlatform, RomInspection, inspect_rom, rom_platforms}`, `lutris_core::acquisition::{RomManualInput, add_rom_game}`.
- Produces: comandos Tauri `list_rom_platforms`, `inspect_rom`, `add_rom_game`.

- [ ] **Step 1: Add the commands next to the acquisition commands**

```rust
#[tauri::command]
fn list_rom_platforms() -> Vec<lutris_core::roms::RomPlatform> {
    lutris_core::roms::rom_platforms().to_vec()
}

#[tauri::command]
fn inspect_rom(path: String) -> lutris_core::roms::RomInspection {
    lutris_core::roms::inspect_rom(Path::new(&path))
}

#[tauri::command]
async fn add_rom_game(
    state: State<'_, AppState>,
    input: lutris_core::acquisition::RomManualInput,
) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        lutris_core::acquisition::add_rom_game(&paths, &input)
    })
    .await
    .map_err(|error| LutrisError::Config(format!("adição da ROM falhou: {error}")))?
}
```

Register all three in `tauri::generate_handler![...]` next to `add_local_game`/`import_roms`.

- [ ] **Step 2: Verify the shell compiles**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS (compilação e testes existentes).

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/lib.rs
git commit -m "feat(tauri): expose manual ROM commands"
```

---

### Task 4: Frontend contracts and demo API

**Files:**
- Modify: `src/lib/types.ts`
- Modify: `src/lib/api.ts`

**Interfaces:**
- Consumes: nomes dos comandos da Task 3.
- Produces:
  - `RomPlatform { id, label, runner }`
  - `RomInspection { name, platform }`
  - `RomManualInput { file, name, platform }`
  - `api.listRomPlatforms()`, `api.inspectRom(path)`, `api.addRomGame(input)`
  - `RomImportResult.suggestedName?` e `suggestedPlatform?`

- [ ] **Step 1: Add the types**

In `src/lib/types.ts`, near `RomImportResult`:

```ts
export interface RomPlatform {
  id: string;
  label: string;
  runner: string;
}

export interface RomInspection {
  name: string;
  platform: string | null;
}

export interface RomManualInput {
  file: string;
  name: string;
  platform: string;
}
```

Extend `RomImportResult`:

```ts
suggestedName?: string | null;
suggestedPlatform?: string | null;
```

- [ ] **Step 2: Add the API methods**

In `src/lib/api.ts`, import the new types and add methods after `importRoms`:

```ts
async listRomPlatforms(): Promise<RomPlatform[]> {
  if (isDemo) {
    await wait(40);
    return DEMO_ROM_PLATFORMS;
  }
  return invoke<RomPlatform[]>("list_rom_platforms");
}

async inspectRom(path: string): Promise<RomInspection> {
  if (isDemo) {
    await wait(40);
    return demoRomInspection(path);
  }
  return invoke<RomInspection>("inspect_rom", { path });
}

async addRomGame(input: RomManualInput): Promise<Game> {
  if (isDemo) {
    await wait(350);
    return demoAddRomGame(input);
  }
  return invoke<Game>("add_rom_game", { input });
}
```

Add module-level demo helpers in `api.ts`:

- `DEMO_ROM_PLATFORMS` com pelo menos `nes`, `snes`, `gba`, `n64`, `ps1`, `ps2` e rótulos/ runners coerentes.
- `demoRomInspection(path)`: extensão case-insensitive; mesma tabela de sugestão da Task 1 para os casos demo; nome pelo basename sem extensão e sem sufixo entre parênteses/colchetes.
- `demoAddRomGame(input)`: localiza a plataforma, cria um `Game` com `runner` da plataforma, `platform` = rótulo, `directory` = diretório do arquivo, `installed: true`, campos restantes como em `addLocalGame`; faz `demoGames.push` e retorna.

- [ ] **Step 3: Type-check the frontend**

Run: `pnpm exec tsc --noEmit`
Expected: PASS (sem erros de tipo).

- [ ] **Step 4: Commit**

```bash
git add src/lib/types.ts src/lib/api.ts
git commit -m "feat(ui): add manual ROM API contracts"
```

---

### Task 5: `RomManualForm` component

**Files:**
- Create: `src/components/addgames/RomManualForm.tsx`
- Modify: `src/styles/app.css` only if the modal/form needs layout fixes

**Interfaces:**
- Consumes: `api.listRomPlatforms`, `api.inspectRom`, `api.addRomGame`, `ChoiceModal`, `TextPrompt`, `Game`, `RomPlatform`, `ToastMessage`, `errorText`.
- Importa `type { ReactElement } from "react"` para o retorno.
- Produces:

```ts
export type RomManualSeed = {
  file: string;
  name: string;
  platform: string | null;
};

export function RomManualForm(props: {
  seed?: RomManualSeed | null;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onLog: (tone: "info" | "success" | "danger", title: string, detail?: string) => void;
  onCreated: (game: Game) => void;
  onCancel?: () => void;
}): ReactElement
```

- [ ] **Step 1: Implement the component**

Behavior:

- `useEffect` on mount: `api.listRomPlatforms()`; em erro, toast danger + log.
- `useEffect` on `seed`: preencher `file`, `name`, `platform`; se `seed.platform` for nulo, manter vazio.
- `pickFile`: `api.pickPath(false)`; se vazio, retorna. Chama `api.inspectRom(path)`; seta `file`; se o nome atual estiver vazio (ou veio do seed), seta o nome sugerido; se `platform` atual estiver vazio, seta a sugestão.
- `submit`: exige `file`, `name.trim()`, `platform`; chama `api.addRomGame({file, name, platform})`; em sucesso, `onLog("success", "ROM adicionada", ...)`, `onToast({tone:"success", title: `${game.name} adicionada`, detail: "A biblioteca foi atualizada."})`, `onCreated(game)`. Em erro, `onLog("danger", ...)` + toast com `errorText`.
- Enquanto `busy`, desabilita o botão e mostra “Adicionando…”.

Render, em um `.addgames__form`:

- hint: “Cadastre a ROM manualmente quando o hash não for reconhecido. O Lutris usa o instalador padrão da plataforma.”
- botão **Arquivo da ROM** (mostra o caminho ou “Selecionar arquivo”)
- botão **Nome** abrindo `TextPrompt` (title “Nome do jogo”, value atual)
- botão **Plataforma: <rótulo>** abrindo `ChoiceModal` com `choices = platforms.map(p => ({ value: p.id, label: `${p.label} · ${p.runner}` }))`, `current = platform`, `title = "Plataforma"`.
- botão primário **Adicionar à biblioteca**
- botão ghost **Cancelar** quando `onCancel` existir.

- [ ] **Step 2: Type-check**

Run: `pnpm exec tsc --noEmit`
Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git add src/components/addgames/RomManualForm.tsx src/styles/app.css
git commit -m "feat(ui): add manual ROM form"
```

---

### Task 6: Integrate with “Adicionar local” and ROM import

**Files:**
- Modify: `src/screens/AddGames.tsx`
- Modify: `src/styles/app.css` only if needed for the fallback modal

**Interfaces:**
- Consumes: `RomManualForm`, `RomManualSeed`, `RomImportResult.suggestedName/suggestedPlatform`.
- Produces: modo ROM no `LocalGameForm` e fallback modal no `RomImport`.

- [ ] **Step 1: Add the ROM mode to `LocalGameForm`**

- `LocalGameForm` ganha estado `const [mode, setMode] = useState<"game" | "rom">("game")`.
- No topo do formulário, renderize dois botões de modo com `data-focusable`: **Jogo instalado** e **ROM/Emulador**, marcando o ativo com `aria-current`.
- Se `mode === "rom"`, renderize `RomManualForm` com `onToast`, `onLog`, `onCreated={() => onLibraryChanged()}` e sem `onCancel` (o formulário já registra o sucesso no log e no toast).
- Mantenha o formulário atual intacto quando `mode === "game"`.
- Atualize a linha do hub “Adicionar jogo instalado localmente” para algo como “Adicionar jogo local ou ROM de emulador”, com subtítulo que mencione ROMs.

- [ ] **Step 2: Add the fallback to `RomImport`**

- Estado `const [fixing, setFixing] = useState<RomImportResult | null>(null)`.
- Cada item com `error` ganha um botão **Adicionar manualmente** (`className="btn btn--ghost btn--sm"`, `data-focusable`) que faz `setFixing(item)`.
- Quando `fixing` não for nulo, renderize um overlay usando `modal-overlay`/`modal-panel`, com título “Adicionar ROM manualmente” e `RomManualForm`:
  - `seed={{ file: fixing.file, name: fixing.suggestedName ?? fileStem(fixing.file), platform: fixing.suggestedPlatform ?? null }}`
  - `onCreated={(game) => { setResults(current => current.map(item => item.file === fixing.file ? { ...item, name: game.name, platform: game.platform, id: game.id, error: null } : item)); setFixing(null); onLibraryChanged(); }}`
  - `onCancel={() => setFixing(null)}`
- O toast de `ok === 0` passa a ser: “Nenhum hash foi reconhecido. Use **Adicionar manualmente** para cadastrar cada ROM.”
- A lista de resultados deve mostrar `suggestedPlatform` no `<small>` de itens com erro, quando existir.
- Adicione um helper local `fileStem(path)` para o nome de fallback.

- [ ] **Step 3: Build the frontend**

Run: `pnpm build`
Expected: PASS (tsc + vite).

- [ ] **Step 4: Manual preview check**

Run: `pnpm dev` e abra `Adicionar jogos`. Verifique:

- a linha local abre com os dois modos;
- o modo ROM/Emulador mostra arquivo, nome, plataforma e adicionar;
- em Importar ROMs, uma linha com erro mostra “Adicionar manualmente”;
- o modal abre, preenche os campos e, no modo demo, adiciona sem fechar a lista.

Expected: todos os controles acessíveis por teclado/controle (`data-focusable`) e sem overflow na lista de plataformas.

- [ ] **Step 5: Commit**

```bash
git add src/screens/AddGames.tsx src/styles/app.css
git commit -m "feat(ui): integrate manual ROM fallback"
```

---

### Task 7: Documentation and full verification

**Files:**
- Modify: `README.md`
- Modify: `docs/PLAN.md`
- Modify: `docs/superpowers/specs/2026-12-06-rom-manual-design.md` (status aprovado/implementado)

- [ ] **Step 1: Update the docs**

- `README.md`: na seção “Adicionar jogos (Marco 4)”, documente o fallback manual e o modo ROM/Emulador; mencione que a plataforma é sugerida pela extensão e pode ser corrigida.
- `docs/PLAN.md`: adicione um bloco “Marco 6 — ROM manual” com os itens implementados e a decisão de gravar `platform` legível.
- No design doc, mude `Status` para “aprovado e implementado em 2026-12-06”.

- [ ] **Step 2: Run the full verification**

```bash
cargo test --manifest-path crates/lutris-core/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
pnpm build
python3 -m py_compile crates/lutris-core/src/rom_add.py
```

Expected: todos PASS; `py_compile` sem saída.

- [ ] **Step 3: Real smoke (manual, fora do CI)**

Com o Lutris fechado e uma cópia/backup do `pga.db`:

1. Importe uma pasta com uma ROM reconhecida e uma não reconhecida.
2. Use **Adicionar manualmente** na não reconhecida, confira nome/plataforma sugeridos, ajuste se quiser e adicione.
3. Confirme o jogo na Biblioteca, a plataforma legível e o YAML em `games/`.
4. Confirme que a linha da importação virou “Importado” e que a lista continuou disponível.

Expected: PASS nos quatro pontos.

- [ ] **Step 4: Commit**

```bash
git add README.md docs/PLAN.md docs/superpowers/specs/2026-12-06-rom-manual-design.md
git commit -m "docs: document manual ROM fallback"
```
