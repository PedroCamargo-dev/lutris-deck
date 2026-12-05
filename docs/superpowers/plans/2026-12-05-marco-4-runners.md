# Marco 4 (complemento) — Runners Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Gerenciar versões do runner Wine/Proton dentro do Lutris Deck: listar, instalar com progresso/cancelamento, verificar e remover para a lixeira, sem escrever no `pga.db`.

**Architecture:** Um módulo Rust nativo (`crates/lutris-core/src/runners.rs`) baixa o `.tar.xz` com `ureq`, extrai com `xz2`/`tar`, publica com `renameat2(RENAME_NOREPLACE)` e remove via `trash::delete`. A casca Tauri expõe comandos/eventos; uma tela React controller-first consome o contrato.

**Tech Stack:** Rust 2024, `ureq 2.12`, `xz2 0.1` (static), `tar 0.4`, `trash 5.4`, Tauri 2, React 19, TypeScript 6.

**Spec:** `docs/superpowers/specs/2026-12-05-marco-4-runners-design.md`

## Global Constraints

- Linux desktop apenas; sem suporte a Windows/macOS.
- **Nunca** escrever em `pga.db`, `system.yml`, `runners/<runner>.yml` ou `games/<config>.yml`.
- Escrita apenas em `runners/`, `runners/wine/` e temporários dentro de `runners/wine/`; remoção só para a lixeira XDG no mesmo filesystem.
- Instalar e remover exigem Lutris fechado e nenhum jogo do Deck em execução.
- `runners.rs` não usa `unwrap`/`expect`/`panic!` (o release usa `panic = "abort"`).
- Download só `https://`, arquivo `.tar.xz` com magic bytes de xz; nenhum checksum criptográfico é prometido.
- Espaço exigido: `max(5 × download, 2,5 GiB)`; reconferir entre download e extração.
- Nome de pasta = regra do Lutris (`<version>-<arch>`, `GE-Proton*` sem arch); normalizar versões antigas sem sufixo.
- UI em pt-BR, dark theme, controller-first, todo controle com `data-focusable`; sem Vitest.
- Versão final **0.3.0**.
- **Agentes em paralelo não rodam `git`** (index lock). O integrador revisa e commita.
- Gate final: `cargo test --manifest-path crates/lutris-core/Cargo.toml`, `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo build --manifest-path src-tauri/Cargo.toml`, `pnpm build`.

## Review Focus

1. **Proton em `files/bin/wine`** — instalar/listar `dw-proton-x86_64` não pode resultar em “incompleta”.
2. **Lixeira em outro filesystem** (runners no SD) — remoção deve **recusar**, nunca apagar de verdade.
3. **Cancelar durante extração** de ~1,6 GB — não pode deixar `.install-*` para trás.
4. **Tar malicioso** (symlink absoluto/que escapa, hardlink para fora, xz bomb) — extração deve falhar limpa.
5. **Lutris aberto/jogo rodando** — instalar e remover bloqueados, com mensagem clara.

---

## Task 0: Contrato, dependências e helpers (integrador, antes do paralelo)

**Files:**
- Create: `crates/lutris-core/src/runners.rs`
- Modify: `crates/lutris-core/src/lib.rs`, `crates/lutris-core/src/paths.rs`, `crates/lutris-core/src/error.rs`, `crates/lutris-core/Cargo.toml`

**Interfaces (produz para todas as tarefas):**

```rust
pub enum InstallHealth { Complete, Incomplete }
pub struct GameUsage { pub id: i64, pub name: String }
pub struct ApiWineVersion { pub version: String, pub architecture: String,
    pub url: String, pub default: bool }
pub struct InstalledWineVersion { pub folder: String, pub version: String,
    pub architecture: String, pub path: PathBuf, pub health: InstallHealth,
    pub size_bytes: u64 }
pub struct WineUsage { pub by_folder: HashMap<String, Vec<GameUsage>>,
    pub unspecified: Vec<GameUsage> }
pub struct WineVersionInfo {
    pub folder: String, pub version: String, pub architecture: String,
    pub url: Option<String>, pub recommended: bool, pub installed: bool,
    pub health: Option<InstallHealth>, pub path: Option<PathBuf>,
    pub size_bytes: u64, pub used_by: Vec<GameUsage>,
    pub unspecified_users: Vec<GameUsage>,
}
pub struct Preflight { pub download_bytes: Option<u64>, pub free_bytes: u64,
    pub required_bytes: u64, pub ok: bool }
pub enum RunnerPhase { Checking, Downloading, Extracting, Verifying }
pub struct RunnerProgress { pub folder: String, pub phase: RunnerPhase,
    pub downloaded: u64, pub total: u64, pub percent: f64, pub message: String }
pub enum RunnerDoneStatus { Success, Cancelled, Error }
pub struct RunnerDone { pub folder: String, pub status: RunnerDoneStatus, pub message: String }
```

Funções (stubs compiláveis nesta tarefa; corpos nas Tarefas 1–2):
`fetch_wine_versions() -> Result<Vec<ApiWineVersion>>`, `recommended_index`,
`installed_wine_versions`, `wine_version_usage`, `free_bytes`, `required_space`,
`head_size`, `preflight_wine_install`, `stage_archive`, `publish_staged`,
`install_wine_version`, `remove_wine_version_with`, `remove_wine_version`,
`version_folder`, `normalize_wine_version`, `cleanup_orphans`.

- [ ] **Step 1: Adicionar dependências em `crates/lutris-core/Cargo.toml`**

`xz2 = { version = "0.1", features = ["static"] }`, `tar = "0.4"`, `trash = "5.4"`. Manter `ureq` 2.12.

- [ ] **Step 2: Criar os tipos e assinaturas em `runners.rs`**

Corpos retornam `Err(LutrisError::Config("não implementado".into()))` ou valores vazios. `#![allow(dead_code)]` temporário? Não: exporte tudo via `pub mod runners;`.

- [ ] **Step 3: Adicionar `pub mod runners;` em `lib.rs`**

- [ ] **Step 4: Adicionar `LutrisPaths::wine_runners_dir(&self) -> PathBuf`**

`self.data_dir.join("runners").join("wine")`, sem exigir existência.

- [ ] **Step 5: Adicionar as variantes de erro e códigos**

`RunnerBusy`, `RunnerLutrisRunning`, `RunnerDiskFull { needed: u64, free: u64 }`, `RunnerTrash(String)`, `RunnerArchive(String)`, `RunnerNotFound(String)`, com códigos `runner_busy`, `runner_lutris_running`, `runner_disk_full`, `runner_trash_failed`, `runner_archive_invalid`, `runner_not_found`. Atualizar o `match` exaustivo de `code()`.

- [ ] **Step 6: Verificar**

Run: `cargo check --manifest-path crates/lutris-core/Cargo.toml`
Expected: compila com os stubs.

- [ ] **Step 7: Commit**

```bash
git add crates/lutris-core/src/runners.rs crates/lutris-core/src/lib.rs \
  crates/lutris-core/src/paths.rs crates/lutris-core/src/error.rs \
  crates/lutris-core/Cargo.toml crates/lutris-core/Cargo.lock
git commit -m "chore: add runners module contract"
```

---

## Task 1: Funções puras do core (Agente A)

**Files:**
- Modify: `crates/lutris-core/src/runners.rs`
- Create: `crates/lutris-core/tests/runners.rs`

**Interfaces:**
- Consumes: tipos/assinaturas da Task 0.
- Produces: `version_folder(&str,&str)->String`, `normalize_wine_version(&str,&str)->String`, `recommended_index(&[ApiWineVersion])->Option<usize>`, `required_space(Option<u64>)->u64`, `free_bytes(&Path)->Result<u64>`, `installed_wine_versions(&LutrisPaths)->Vec<InstalledWineVersion>`, `wine_version_usage(&LutrisPaths)->Result<WineUsage>`.

- [ ] **Step 1: Escrever testes de `version_folder` e `normalize_wine_version`**

Casos: `("wine-ge-8-26","x86_64") -> "wine-ge-8-26-x86_64"`; `("GE-Proton9-20","x86_64") -> "GE-Proton9-20"`; `normalize("wine-ge-8-26","x86_64") -> "wine-ge-8-26-x86_64"`; `normalize("wine-ge-8-26-x86_64","x86_64")` idem; `normalize("GE-Proton9-20","x86_64")` idem.

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test runners version_folder`
Expected: FAIL (stub).

- [ ] **Step 3: Implementar as duas funções**

- [ ] **Step 4: Teste da cadeia de recomendada**

Fixture com `default: true` na segunda posição → índice 1; sem default → primeira `x86_64`; só `i386` em máquina 64-bit com default `i386` → a default; vazio → `None`.

- [ ] **Step 5: Teste de `required_space` e `free_bytes`**

`required_space(Some(339_000_000)) == 2_684_354_560` (o piso de 2,5 GiB vence o 5×); `required_space(Some(1_000_000_000)) == 5_000_000_000`; `required_space(None) == 2_684_354_560`. `free_bytes(tempdir) > 0`; `free_bytes(tempdir.join("nao-existe")) > 0`.

- [ ] **Step 6: Teste de `installed_wine_versions`**

Fixture em `tempdir`: `wine-a-x86_64/bin/wine` (0755) → `Complete`; `dw-proton-x86_64/files/bin/wine` → `Complete`; `wine-b-x86_64/` vazia → `Incomplete`; arquivo solto e pasta oculta ignorados; `wine-ge-8-26` sem sufixo → arch do sistema.

- [ ] **Step 7: Teste de `wine_version_usage`**

Fixture com 3 jogos wine: YAML com `wine.version: wine-ge-8-26` (normaliza), YAML sem versão com `runners/wine.yml` contendo `wine.version: wine-staging` (herda), YAML com `wine.version: ge-proton` (sentinel → `unspecified`). Verificar ids/nomes e que nenhum sentinel cai em `by_folder`.

- [ ] **Step 8: Implementar e rodar tudo**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml --test runners`
Expected: PASS.

---

## Task 2: Instalação, extração, publicação e remoção (Agente A)

**Files:**
- Modify: `crates/lutris-core/src/runners.rs`
- Modify: `crates/lutris-core/tests/runners.rs`

**Interfaces:**
- Consumes: Task 1.
- Produces: `stage_archive(&Path,&Path,Option<u64>,&AtomicBool)->Result<()>`, `publish_staged(&Path,&Path)->Result<()>`, `same_filesystem_with(&Path,&Path,impl Fn(&Path)->std::io::Result<u64>)->bool`, `install_wine_version(&LutrisPaths,&str,&str,impl FnMut(RunnerProgress),&AtomicBool)->Result<()>`, `remove_wine_version_with(&LutrisPaths,&str,bool,impl FnOnce(&Path)->Result<()>)->Result<()>`, `remove_wine_version(&LutrisPaths,&str,bool)->Result<()>`, `cleanup_orphans(&Path,SystemTime)->Result<()>`.

- [ ] **Step 1: Helper de teste para criar `.tar.xz`**

`fn archive_with(files: &[(&str, &[u8], u32)]) -> NamedTempFile` usando `tar::Builder` + `xz2::write::XzEncoder`. Incluir modo 0o755 no `bin/wine`.

- [ ] **Step 2: Testes de extração feliz**

`bin/wine` → staging com `bin/wine` 0755; `files/bin/wine` (Proton) → OK; `dist/bin/wine` → OK. Sem nenhum → `RunnerArchive`.

- [ ] **Step 3: Testes de política do tar**

Symlink absoluto → erro; symlink `../../fora` → erro; symlink interno → OK; hardlink para fora → erro; tipo especial (fifo) → erro; soma de tamanhos acima do orçamento → erro. `cancel` setado antes → staging vazio/removido.

- [ ] **Step 4: Testes de `publish_staged`**

Destino ausente → move; destino existente (mesmo vazio) → erro; staging permanece intacto no erro.

- [ ] **Step 5: Testes de `remove_wine_version_with`**

Path válido → a closure recebe o caminho e nada é apagado pelo Deck; erro da closure → `RunnerTrash`; `game_running=true` → `AlreadyRunning`/novo erro; path fora de `runners/wine` → `InvalidPath`; pasta que é symlink → `InvalidPath`; pasta ausente → `RunnerNotFound`. `same_filesystem_with` com dev fake diferente → `false` e `remove` recusa com `RunnerTrash`; com dev igual → `true`.

- [ ] **Step 6: Teste de `cleanup_orphans`**

Cria `.download-x`/`.install-y` com mtime > 24 h e `wine-z-x86_64/bin/wine`; após limpar, só a versão real permanece.

- [ ] **Step 7: Implementar extração/publicação/remoção**

Detalhes obrigatórios: sem `set_preserve_permissions`; `set_mask(0o022)`; staging `0700`; `renameat2(RENAME_NOREPLACE)` + `fsync` do pai; `trash::delete`; comparar `st_dev` antes da lixeira; checar `cancel` por bloco e por entrada.

- [ ] **Step 8: Implementar `install_wine_version` e `preflight_wine_install`**

Validar https/.tar.xz, HEAD, 5×/2,5 GiB, reconferir antes de extrair, magic bytes xz, download 0600, progresso ≤4/s, limpeza total em erro/cancelamento.

- [ ] **Step 9: Rodar a suíte do core**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: todos passam.

---

## Task 3: Comandos Tauri, tipos e API do frontend (Agente B)

**Files:**
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/types.ts`
- Modify: `src/lib/api.ts`

**Interfaces:**
- Consumes: Tarefas 1–2 (`lutris_core::runners::*`).
- Produces: comandos `list_wine_versions`, `preflight_wine_install`, `install_wine_version`, `cancel_runner_install`, `get_runner_task`, `remove_wine_version`; eventos `runner-progress`, `runner-done`; tipos TS `WineVersionInfo`, `OtherRunner`, `RunnerList`, `Preflight`, `RunnerProgress`, `RunnerDone`, `InstallHealth`.

- [ ] **Step 1: Tipos TS (camelCase)**

`Route` ganha `"runners"`. `WineVersionInfo` com `folder`, `version`, `architecture`, `url`, `recommended`, `installed`, `health: "complete"|"incomplete"|null`, `path`, `sizeBytes`, `usedBy`, `unspecifiedUsers`. `RunnerList { versions; others; apiError }`. `Preflight { downloadBytes; freeBytes; requiredBytes; ok }`.

- [ ] **Step 2: Estado e guardas no `lib.rs`**

`RunnerState { task: Mutex<Option<RunnerTask>> }` com `folder`, `cancel`, `kind`, `lastProgress`. Checar-e-setar sob o mesmo lock; install/remove mutuamente exclusivos; `Drop` guard limpa o slot; sem `unwrap` em `runners.rs` (no `lib.rs` o padrão existente pode usar lock, mas evitar panic).

- [ ] **Step 3: Comandos**

`list_wine_versions` mescla API + instalado + uso; em erro de API devolve `apiError` e a lista local. `install_wine_version` verifica Lutris aberto e jogo rodando, cria a task e usa `spawn_blocking`, emitindo eventos. `cancel_runner_install` seta a flag. `get_runner_task` devolve o último progresso. `remove_wine_version` passa `state.running.lock()...is_some()`.

- [ ] **Step 4: Registrar tudo em `invoke_handler`**

- [ ] **Step 5: `api.ts`**

Métodos com `invoke` e fallback de demonstração (`isDemo`) devolvendo dados sintéticos ou no-op.

- [ ] **Step 6: Verificar**

Run: `cargo check --manifest-path src-tauri/Cargo.toml` (depois que A terminar) e `pnpm build` (depois que C terminar). O integrador roda o gate.

---

## Task 4: Tela Runners e navegação (Agente C)

**Files:**
- Create: `src/screens/Runners.tsx`
- Modify: `src/screens/System.tsx`, `src/App.tsx`, `src/components/HintBar.tsx`, `src/styles/app.css`, `src/lib/demo.ts` (se necessário)

**Interfaces:**
- Consumes: tipos/métodos da Task 3.
- Produces: rota `runners`, tela controller-first, botão “Gerenciar runners” em Sistema.

- [ ] **Step 1: Estrutura da tela**

Header “Runners”, subtítulo, estados loading/erro/vazio, `data-scroll-root`. Banner se Lutris aberto.

- [ ] **Step 2: Cartões Wine/Proton**

Nome, arch, selos recomendada/instalada/incompleta, tamanho MB, “N jogos usam”. Aviso separado para `unspecifiedUsers`. Botões Instalar/Remover com `data-focusable`.

- [ ] **Step 3: Instalação**

Ao clicar Instalar, chamar `preflightWineInstall(url)` e abrir `ConfirmModal` com download/espaço reais; se `!ok`, desabilitar com a falta. Confirmar → `installWineVersion`. Assinar `runner-progress`/`runner-done` via `listen`; mostrar barra, fase, MB e Cancelar (B). Ao voltar à tela, `getRunnerTask` restaura.

- [ ] **Step 4: Remoção**

`ConfirmModal` danger com `usedBy`, aviso de lixeira e aviso extra se recomendada; se Lutris aberto/jogo rodando, desabilitar. Confirmar → `removeWineVersion`, toast e recarga.

- [ ] **Step 5: Outros runners**

Lista PCSX2/PPSSPP/RPCS3/ShadPS4 + extras; “instalado/não instalado”; botão “Abrir no Lutris” (`api.openInLutris`).

- [ ] **Step 6: Navegação**

`System.tsx` ganha botão “Gerenciar runners” que chama `onOpenRunners`; `App.tsx` adiciona a rota e o handler; `HintBar` adiciona dicas e troca “Marco 3” por “Marco 4”.

- [ ] **Step 7: Demonstração e build**

Dados sintéticos em `isDemo`; rodar `pnpm build` no integrador.

---

## Task 5: Integração, gate, smoke e release (integrador)

**Files:** todos os anteriores + `README.md`, `docs/PLAN.md`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`.

- [ ] **Step 1: Revisar os três diffs**

Conferir que nenhum agente tocou arquivo fora do seu escopo; resolver costuras de tipos/nomes.

- [ ] **Step 2: Rodar o gate**

`cargo test --manifest-path crates/lutris-core/Cargo.toml`
`cargo test --manifest-path src-tauri/Cargo.toml`
`cargo build --manifest-path src-tauri/Cargo.toml`
`pnpm build` (com o PATH do pnpm do projeto).

- [ ] **Step 3: Smoke real isolado**

Criar `crates/lutris-core/examples/runner_smoke.rs` que usa um `LutrisPaths` temporário, baixa a menor versão da API para `runners/wine`, lista e remove o temporário. Rodar uma vez; apagar o exemplo. Não tocar em `~/.local/share/lutris/runners` real.

- [ ] **Step 4: Docs e versão**

Atualizar README (“o que já funciona”, limites honestos, fluxo de runners) e PLAN (marcar os dois itens). Subir para `0.3.0` em `package.json`, `src-tauri/Cargo.toml`, `tauri.conf.json`.

- [ ] **Step 5: Commit, merge e release**

Commit único do marco, `git checkout main && git merge --ff-only`, `git push origin main`, `git tag v0.3.0 && git push origin v0.3.0`. Acompanhar CI/Release e conferir os três assets.

- [ ] **Step 6: Limpeza**

Remover temporários de smoke, backups de teste e o exemplo `runner_smoke.rs`; garantir `git status` limpo.
