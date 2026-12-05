# Marco 4 (complemento) — gerenciador de runners e versões de Wine

**Data:** 2026-12-05
**Status:** design para aprovação
**Escopo escolhido:** os dois itens pendentes do Marco 4 (gerenciador de
runners/versões de Wine e o ciclo espaço → download → verificação → remoção
segura).

## Intenção e por quê

O Deck já adiciona jogos, mas ainda manda o usuário ao Lutris para escolher uma
versão de Wine/Proton. O objetivo é fechar essa última porta de entrada sem sair
do controle: listar as versões disponíveis no lutris.net, mostrar o que está
instalado e quanto ocupa, baixar com progresso, verificar a extração e remover
uma versão com segurança (lixeira XDG, nunca `rm -rf`).

O caminho principal é **nativo em Rust**, sem depender do Python do Lutris para
baixar/extrair. O Lutris continua sendo o motor para runners não-Wine, que o Deck
não finge gerenciar.

## Objetivos

- Tela **Runners** acessível pelo controle, a partir de **Sistema**.
- Listar as versões do runner Wine vindas de
  `https://lutris.net/api/runners/wine` (`version`, `architecture`, `url`) e
  marcar a recomendada com a mesma regra do Lutris.
- Cruzar com o que já existe em `~/.local/share/lutris/runners/wine/`, com
  tamanho em disco e jogos que usam cada versão.
- Instalar uma versão: checar espaço, baixar com progresso e cancelamento,
  extrair, verificar e publicar a pasta de forma atômica.
- Remover uma versão instalada: exigir confirmação, bloquear com Lutris aberto,
  mandar para a lixeira XDG e nunca apagar em definitivo.
- Listar os demais runners instalados (PCSX2, PPSSPP, RPCS3, ShadPS4) e abrir o
  Lutris para instalar/remover, deixando claro que essa parte é delegada.

## Não objetivos

- Não escreve no `pga.db` nem em `system.yml`, `runners/<runner>.yml` ou
  `games/<config>.yml`.
- Não baixa jogos, não instala jogos e não mexe em prefixos Wine.
- Não gerencia DXVK, VKD3D, runtime do Lutris ou componentes do Lutris
  separadamente; só as versões do runner Wine.
- Não promete checksum criptográfico: a API não publica hash. A verificação é
  integridade da extração + estrutura mínima do Wine/Proton (`bin/wine`,
  `dist/bin/wine` ou `files/bin/wine`, executável).
- Não gerencia runners não-Wine pelo Deck: para eles, abre o Lutris.
- Não sobrescreve nem “conserta” uma versão existente; o usuário remove primeiro.

## Restrições

- Linux desktop (o app já é Tauri/Linux). Sem suporte a Windows/macOS.
- Nome da pasta deve ser idêntico ao do Lutris:
  `<version>-<architecture>`, exceto versões `GE-Proton*`, que não levam
  arquitetura. A implementação replica `format_runner_version`.
- A URL de download vem da API do lutris.net; só `https://` é aceito, o agente
  recusa downgrade em redirect (`.https_only(true)`) e o arquivo precisa ser
  `.tar.xz` com magic bytes de xz.
- Remoção só via lixeira. Se a lixeira não estiver no mesmo filesystem ou
  falhar, a remoção é recusada; não existe fallback destrutivo.
- **Instalação e remoção exigem Lutris fechado e nenhum jogo do Deck em
  execução.** Fechar o Lutris também evita que ele liste as pastas temporárias
  `.install-*`/`.download-*` como se fossem versões.
- O download não pode derrubar o app: roda em thread bloqueante com eventos de
  progresso, timeout de conexão/leitura, cancelamento por flag atômica e
  **nenhum `unwrap`/`expect` em `runners.rs`** (o profile release usa
  `panic = "abort"`).
- Escrita permitida em `runners/` e `runners/wine/` (criação com `0755`) e,
  durante a instalação, apenas nas pastas temporárias dentro de `runners/wine/`.
  Qualquer outro caminho é rejeitado antes de tocar no disco.

## Abordagens consideradas

1. **Helper Python + módulos do Lutris** — fiel ao Lutris, mas mantém dependência
   de Python/GTK e um protocolo JSON-lines extra. Boa, mas o usuário escolheu
   não depender disso.
2. **Nativo em Rust (escolhida)** — `ureq` para API/download, `xz2` + `tar` para
   extrair, `trash` para a lixeira. Progresso e cancelamento reais, sem Python.
   Custo: replicar a nomenclatura e a extração do Lutris, coberto por testes.
3. **Delegar ao `lutris -r`/`-u`** — risco zero e comportamento idêntico, mas
   abre o diálogo GTK, não mostra progresso no Deck e não é um gerenciador.
   Fica só como fallback para runners não-Wine.

## Desenho

### Backend: `crates/lutris-core/src/runners.rs`

Tipos públicos:

```rust
/// Item cru da API do lutris.net.
pub struct ApiWineVersion {
    pub version: String,
    pub architecture: String,
    pub url: String,
    pub default: bool,
}

pub struct InstalledWineVersion {
    pub folder: String,
    pub version: String,
    pub architecture: String,
    pub path: PathBuf,
    pub health: InstallHealth,
    pub size_bytes: u64,
}

pub struct WineUsage {
    pub by_folder: HashMap<String, Vec<GameUsage>>,
    pub unspecified: Vec<GameUsage>,
}

pub struct WineVersionInfo {
    /// Identidade canônica = nome da pasta, ex. `wine-ge-8-26-x86_64`.
    pub folder: String,
    pub version: String,
    pub architecture: String,
    pub url: Option<String>,
    pub recommended: bool,
    pub installed: bool,
    pub health: Option<InstallHealth>, // None = não instalada
    pub path: Option<PathBuf>,
    pub size_bytes: u64,
    /// Só jogos que nomeiam explicitamente esta pasta.
    pub used_by: Vec<GameUsage>,
    /// Jogos sem `wine.version` ou com sentinela (ge-proton, system, winehq-*, custom).
    pub unspecified_users: Vec<GameUsage>,
}

pub struct GameUsage {
    pub id: i64,
    pub name: String,
}

pub struct Preflight {
    pub download_bytes: Option<u64>,
    pub free_bytes: u64,
    pub required_bytes: u64,
    pub ok: bool,
}

pub struct RunnerProgress {
    pub folder: String,
    pub phase: RunnerPhase, // Checking, Downloading, Extracting, Verifying
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
    pub message: String,
}

pub struct RunnerDone {
    pub folder: String,
    pub status: RunnerDoneStatus, // Success | Cancelled | Error
    pub message: String,
}
```

Funções:

- `fetch_wine_versions() -> Result<Vec<ApiWineVersion>>`
  - `GET https://lutris.net/api/runners/wine` com um `Agent` de timeout global
    15 s e `https_only(true)`. JSON: `{ versions: [{ version, architecture,
    url, default }] }`.
  - Erro de rede vira `LutrisError::Config` com mensagem em pt-BR; a UI mantém a
    lista local e mostra “não foi possível consultar o lutris.net”.
- `recommended_index(versions: &[ApiWineVersion]) -> Option<usize>`
  - Cadeia completa do Lutris (`iter_get_from_api_candidates`): `arch + default`
    → `arch` (primeira) → (64-bit) `default` de qualquer arch → primeira.
  - Teste cobre `default: true` fora da primeira posição.
- `installed_wine_versions(paths) -> Vec<InstalledWineVersion>`
  - Usa `LutrisPaths::wine_runners_dir()` (`data_dir/runners/wine`), que não
    depende da pasta existir; ausente → lista vazia, não erro.
  - Ignora arquivos e pastas ocultas (temporários). Separa `version` e
    `architecture`; sem sufixo, assume a arquitetura do sistema; `GE-Proton*`
    fica sem sufixo.
  - `health = Complete` quando existe `bin/wine`, `dist/bin/wine` ou
    `files/bin/wine` como arquivo executável (regular ou symlink que resolve
    dentro da pasta). Caso contrário `Incomplete`. Pastas incompletas aparecem
    para o usuário limpar, mas não contam como “instalada”.
  - Calcula o tamanho somando arquivos sem seguir symlinks.
- `wine_version_usage(paths) -> Result<WineUsage>`
  - Lê os jogos `runner = "wine"` e instalados pelo `Library` existente.
  - Para cada jogo, resolve o YAML e lê `wine.version`. **Normaliza** como o
    Lutris: se não termina em `-i386`/`-x86_64`, anexa a arquitetura do sistema
    (exceto `GE-Proton*`). Configs antigas (`wine-ge-8-26`) passam a casar com a
    pasta (`wine-ge-8-26-x86_64`).
  - Se o jogo não define `wine.version`, usa `wine.version` de
    `runners/wine.yml`; se também não houver, fica em `unspecified_users`.
  - Sentinelas (`ge-proton`, `system`, `winehq-*`, `custom`) e nomes que não
    correspondem a uma pasta instalada também ficam em `unspecified_users`, com
    o rótulo “especial/padrão do Lutris”; **nunca** são atribuídos à versão
    recomendada.
- `free_bytes(path) -> Result<u64>`
  - Sobe até o primeiro ancestral existente; usa
    `f_bavail * (f_frsize != 0 ? f_frsize : f_bsize)` com `checked_mul`.
- `head_size(url) -> Option<u64>`
  - `Agent` com `timeout_connect(15s)` + `timeout_read(30s)`, sem `timeout()`
    global e com `https_only(true)`. `Content-Length: 0` ou ausente = `None`.
- `required_space(download_bytes: Option<u64>) -> u64`
  - `max(5 × download, 2,5 GiB)`; sem tamanho, 2,5 GiB. Justificativa: o tarball
    fica no disco durante a extração e a razão real do `.tar.xz` chega a ~4,7×
    (dw-proton: 339 MB → 1,6 GB).
- `preflight_wine_install(paths, url) -> Result<Preflight>`
  - Devolve números reais para o modal **antes** de começar.
  - O install repete a checagem (inclusive entre download e extração).
- `stage_archive(archive, folder, expected_bytes, cancel) -> Result<PathBuf>`
  - Cria `runners/wine/.install-<folder>-<pid>/` com modo `0700`.
  - Itera `tar::Archive::entries()` (nunca `unpack` cego) e, por entrada:
    - aceita `Regular`, `Directory` e `Symlink`; `Link` (hardlink) só se o alvo
      resolver dentro da raiz; qualquer outro tipo → erro;
    - rejeita symlink absoluto ou que escape da raiz (checagem lexical do alvo
      relativo ao diretório do link);
    - soma `header().size()` num orçamento `max(4 GiB, 4 × download)` e aborta
      se estourar (proteção contra xz bomb);
    - checa `cancel` a cada N entradas;
    - usa `entry.unpack_in(&staging)`.
  - `set_mask(0o022)` e **não** chama `set_preserve_permissions(true)` (esse flag
    preserva setuid/setgid; o modo normal e o bit de execução já são aplicados).
  - Se o arquivo tiver um único diretório raiz, promove o conteúdo, como o
    `merge_single` do Lutris.
  - Verifica `bin/wine`, `dist/bin/wine` e `files/bin/wine`: precisa ser arquivo
    executável, ou symlink cujo alvo canônico continue dentro do staging e seja
    executável. Falha se nenhum existir.
- `publish_staged(staged, final) -> Result<()>`
  - `renameat2(..., RENAME_NOREPLACE)` para não sobrescrever um diretório vazio
    numa corrida; `EEXIST` → erro “já existe”. Em kernels sem suporte
    (`ENOSYS`/`EINVAL`), fallback `rename` só depois de confirmar ausência.
  - `fsync` do diretório pai depois do rename.
  - Staging e destino ficam dentro de `runners/wine/`, garantindo o mesmo
    filesystem (inclusive quando `wine/` é symlink para o SD).
- `install_wine_version(paths, folder, url, progress, cancel)`
  1. Valida `folder` (`[A-Za-z0-9._+-]`), URL `https://` e sufixo `.tar.xz`.
  2. Cria `runners/` e `runners/wine/` (`0755`) se faltarem.
  3. Recusa se a pasta final já existe (mesmo incompleta: a UI oferece remover
     primeiro).
  4. Checa `cancel`; faz `HEAD`, calcula `required_space` e exige livre
     suficiente; sem `Content-Length`, exige 2,5 GiB.
  5. Baixa para `.download-<folder>-<pid>.tar.xz` (modo `0600`) em blocos de
     64 KiB, comparando com `Content-Length` quando conhecido (truncamento →
     erro). Emite `RunnerProgress` no máximo a cada ~250 ms ou 1 MiB.
  6. Valida magic bytes de xz e **reconfere o espaço livre** antes de extrair.
  7. Chama `stage_archive` e depois `publish_staged`.
  8. Remove o arquivo baixado e o staging. Em erro **ou cancelamento**, limpa
     tudo e nunca toca em versões existentes.
  - Temporários órfãos (`.download-*`/`.install-*` com mais de 24 h) são
    limpos na listagem, sem tocar em pastas de versão.
- `remove_wine_version(paths, folder, game_running: bool)`
  - Valida que o caminho final está dentro de `runners/wine/` (sem `..`) e que a
    pasta da versão **não é symlink** (o `trash` moveria só o link).
  - Recusa se o Lutris estiver aberto, se `game_running` for verdadeiro ou se a
    pasta não existir.
  - Descobre a lixeira que será usada e compara `st_dev` com a pasta da versão;
    se não for o mesmo filesystem, recusa com mensagem clara (o crate tem
    fallback `copy + remove_dir_all` em `EXDEV`, que violaria “nunca apaga”).
  - Chama `trash::delete(path)` (**API correta**; não existe `trash::trash`). Se
    falhar, devolve erro e não apaga.
  - Não altera YAMLs; a UI avisa que jogos que apontavam para a versão podem
    precisar de outra.

### Erros novos em `crates/lutris-core/src/error.rs`

Variantes com código estável para a UI decidir a ação:

| Variante | Código | Uso |
|---|---|---|
| `RunnerBusy` | `runner_busy` | install/remove concorrente |
| `RunnerLutrisRunning` | `runner_lutris_running` | Lutris aberto para gerenciar runner |
| `RunnerDiskFull { needed, free }` | `runner_disk_full` | pré-voo ou ENOSPC |
| `RunnerTrash(String)` | `runner_trash_failed` | lixeira indisponível/cross-device |
| `RunnerArchive(String)` | `runner_archive_invalid` | xz/tar/estrutura inválida |
| `RunnerNotFound(String)` | `runner_not_found` | remover versão ausente |

`code()` (match exaustivo) e a UI são atualizados; hoje a UI só trata
`lutris_running`.

### Tauri: `src-tauri/src/lib.rs`

- `LutrisPaths::wine_runners_dir()` em `paths.rs`.
- Estado `RunnerState { task: Mutex<Option<RunnerTask>> }`, onde `RunnerTask`
  guarda `folder`, `cancel: Arc<AtomicBool>`, `kind: Install | Remove` e o último
  `RunnerProgress`.
- Comandos:
  - `list_wine_versions` → mescla API + instalado + uso; se a API falhar,
    devolve as instaladas com `api_error`.
  - `preflight_wine_install(url)` → números reais de download/espaço.
  - `install_wine_version(app, state, folder, url)` → recusa se já houver task,
    recusa com Lutris aberto/jogo rodando, cria a flag, roda em
    `spawn_blocking`, emite `runner-progress` e, ao final, `runner-done` com
    `Success | Cancelled | Error`.
  - `cancel_runner_install(state)` → seta a flag; o download/extração para no
    próximo ponto de checagem e limpa os temporários. `Cancelled` não é erro.
  - `get_runner_task` → permite voltar à tela e retomar o progresso.
  - `remove_wine_version(state, folder)` → passa
    `state.running.lock().unwrap().is_some()` e as guardas acima; lixeira.
- Checar-e-setar do slot sob o mesmo lock (`replace`) para não aceitar duas
  instalações. Install e remove são mutuamente exclusivos.
- Um guard `Drop` limpa o slot em todos os `?`; `runners.rs` não usa
  `unwrap`/`expect` (com `panic = "abort"` um panic derrubaria o app).
- Sair da tela **não** cancela: o progresso reaparece ao voltar (estado no
  `RunnerState`, não no componente).

### UI: `src/screens/Runners.tsx` + rota `runners`

- Entrada em **Sistema → Lutris → “Gerenciar runners”**; voltar retorna a
  `system`. `Route` ganha `"runners"` e o `HintBar` ganha a dica (e corrige o
  “Marco 3” fixo no rodapé).
- Cabeçalho “Runners” e subtítulo curto.
- **Wine / Proton**:
  - Um cartão por versão, com nome, arquitetura, selos `recomendada`,
    `instalada` e `incompleta`, tamanho em MB e “N jogos usam esta versão”.
  - Jogos sem versão/sentinela aparecem num aviso separado (“X jogos usam o
    padrão do Lutris”), nunca somados a um cartão.
  - Botão **Instalar** (modal com download e espaço reais) ou **Remover**;
    pasta incompleta mostra **Remover** para o usuário limpar o resto.
  - Com Lutris aberto ou jogo rodando, instalar/remover ficam desabilitados com
    explicação.
  - Se a API falhar, banner com “Tentar de novo” e a lista local continua.
- **Outros runners**: lista fixa conhecida (PCSX2, PPSSPP, RPCS3, ShadPS4) +
  qualquer pasta extra em `runners/`. “Instalado” = pasta existe e tem ao menos
  um item; “não instalado” = pasta ausente. Ação **Abrir no Lutris**.
- **Progresso**: painel com versão, fase (checando/baixando/extraindo/
  verificando), barra, MB baixados/total e **Cancelar** (B). Cancelar durante o
  download ou a extração aborta e limpa; durante a verificação final, o botão
  fica desabilitado por ser rápido. Ao terminar, toast e recarga.
- **Remoção**: `ConfirmModal` em tom de perigo, lista de jogos que usam
  explicitamente a versão, aviso de que vai para a lixeira e, se for a
  recomendada, um aviso extra de que novos jogos podem escolhê-la. Se a lixeira
  não estiver no mesmo filesystem, o modal explica e não oferece remover.
- Modo demonstração: lista sintética e ações viram toast “indisponível na
  demonstração”.
- Todos os controles com `data-focusable`; modais seguem o padrão existente
  (`data-modal-close`, foco inicial, B cancela).

### Dependências novas (Rust)

- `ureq` já existe no core (2.12).
- `xz2 = { version = "0.1", features = ["static"] }` para não depender de
  `liblzma-dev` no CI.
- `tar = "0.4"` (puro Rust; `unpack_in` + `set_mask`).
- `trash = "5.4"` (lixeira XDG; usar `trash::delete`).

## Testes

- Parsing da API e recomendada: `default: true` fora da primeira posição,
  `arch + default` → `arch` → `default` → primeira.
- Nome de pasta e parsing de versão/arquitetura, incluindo `GE-Proton` e
  normalização de `wine-ge-8-26` → `wine-ge-8-26-x86_64`.
- Uso por jogo: versão explícita no YAML do jogo, versão no `runners/wine.yml`,
  jogo sem versão e sentinela (`ge-proton`, `system`) — os dois últimos vão para
  `unspecified_users` e nunca para um cartão.
- `free_bytes` > 0 em `tempdir`; `free_bytes` em caminho inexistente sobe para o
  ancestral; `required_space` com e sem tamanho.
- Validação de caminho: `../`, caminho absoluto fora de `runners/wine`, pasta de
  versão que é symlink → erro.
- Extração sintética de `.tar.xz` (gerado no teste com `xz2`/`tar`):
  - layout Proton `files/bin/wine` e layout clássico `bin/wine` → `Complete`;
  - pasta sem nenhum dos três → `Incomplete`;
  - symlink dentro do staging → aceito; symlink absoluto/que escapa → erro;
  - hardlink para fora → erro; tipo especial → erro; orçamento estourado →
    erro; cancelamento no meio → staging removido;
  - modo do `bin/wine` preservado (executável) e sem setuid.
- `publish_staged`: pasta final existente → erro (`RENAME_NOREPLACE`); sucesso
  move o staging e o fsync do pai não falha.
- Cancelamento: flag antes do download e durante a extração aborta sem deixar
  temporários e devolve `Cancelled`.
- Limpeza de `.download-*`/`.install-*` órfãos com mais de 24 h não toca em
  pastas de versão.
- Remoção com função de lixeira injetada: pasta válida é entregue à lixeira;
  falha da lixeira devolve `RunnerTrash`; `game_running=true` recusa; Lutris
  aberto recusa; cross-device (helper de `st_dev`) recusa.
- Gate: `cargo test --manifest-path crates/lutris-core/Cargo.toml`,
  `cargo test --manifest-path src-tauri/Cargo.toml`,
  `cargo build --manifest-path src-tauri/Cargo.toml`, `pnpm build`.
- Smoke real: listar as versões instaladas de verdade e conferir tamanhos e
  layouts (`dw-proton` usa `files/bin/wine`); não baixar um Wine inteiro na CI.

## Decisões tomadas nas revisões (chamadas minhas)

1. **Identidade canônica = nome da pasta** (`wine-ge-8-26-x86_64`), porque é
   isso que o Lutris grava em `wine.version`. A API fornece `version` +
   `architecture`; o Deck calcula a pasta com a mesma regra do Lutris.
2. **Sentinelas e jogos sem versão não são atribuídos a um cartão.** Vão para
   `unspecified_users` com o rótulo “padrão/especial do Lutris”. Evita aviso
   falso de uso e remoção perigosa. A versão recomendada ganha apenas um aviso
   genérico na remoção.
3. **Recomendada = cadeia completa do Lutris**, não “primeira x86_64”.
4. **Cancelar** vale para download e extração; na verificação final o botão fica
   desabilitado. `Cancelled` é um resultado próprio, não erro. Sair da tela não
   cancela: a task continua e o progresso reaparece ao voltar.
5. **Pré-voo com números reais** (`preflight_wine_install`) antes do modal; o
   install repete a checagem, inclusive entre download e extração.
6. **Pasta sem Wine é `Incomplete`**: aparece para limpeza, não conta como
   instalada e não é sobrescrita por um install (o usuário remove primeiro).
7. **Verificação aceita os três layouts reais**: `bin/wine`, `dist/bin/wine` e
   `files/bin/wine` (dw-proton), com symlink só se resolver dentro da pasta.
8. **Sem `set_preserve_permissions`**: o flag preserva setuid/setgid e é o
   oposto do seguro. O modo normal já é aplicado; `set_mask(0o022)`.
9. **Espaço = 5× com piso de 2,5 GiB**, e reconferência antes de extrair; o
   cálculo de 3× subestimava o dw-proton (1,94 GB reais).
10. **Lixeira só no mesmo filesystem.** O crate tem fallback `EXDEV` que apaga a
    origem; comparamos `st_dev` e recusamos cross-device. A API é
    `trash::delete`.
11. **Instalar e remover exigem Lutris fechado** (e nenhum jogo rodando), o que
    também evita que o Lutris liste as pastas temporárias.
12. **Publicação com `renameat2(RENAME_NOREPLACE)` + fsync do pai**, staging
    dentro de `runners/wine/` para garantir o mesmo filesystem.
13. **Extração entrada por entrada** com política de tipos/symlinks, orçamento
    de descompressão e cancelamento; `unpack` cego não é usado.
14. **`ureq` com agentes explícitos**: API 15 s; download com `timeout_connect`
    + `timeout_read`, sem `timeout()` global, e `https_only(true)`.

## Rollout

- Versão **0.3.0** (recurso novo), tag e release com AppImage/DEB/RPM.
- Atualizar `README.md` (“o que já funciona” e limites honestos) e `docs/PLAN.md`
  (marcar os dois itens como concluídos).
- O smoke real de download fica para o app nativo do usuário; a CI cobre
  parsing, extração sintética e guardas de caminho.

## Riscos e mitigação

| Risco | Mitigação |
|---|---|
| API sem checksum | Verificação honesta: extração íntegra + Wine executável em um dos três layouts; a UI não diz “checksum”. |
| Proton em `files/bin/wine` | Aceitar `bin`, `dist/bin` e `files/bin`; teste com fixture realista. |
| `set_preserve_permissions` | Removido; `set_mask(0o022)` e modo normal. |
| GitHub com redirect/limite | `ureq` segue redirects, `https_only`, timeout e botão “Tentar de novo”. |
| `Content-Length` ausente/0 | Tratar como desconhecido; exigir 2,5 GiB e comparar bytes quando conhecido. |
| Disco cheio no meio | 5×/2,5 GiB + reconferência antes de extrair; temporários e limpeza em ENOSPC. |
| xz bomb / tar malicioso | Orçamento de descompressão, política de tipos, symlink só dentro, `unpack_in`, staging `0700` e validação final. |
| `rename` sobrescreve diretório vazio | `renameat2(RENAME_NOREPLACE)` + fsync do pai. |
| Lixeira cross-device apaga | Comparar `st_dev` e recusar; nunca `remove_dir_all`. |
| Lutris aberto usando a versão | Instalação/remoção bloqueadas; o modal explica. |
| Download grande travado | Timeouts de conexão/leitura + Cancelar que para no próximo bloco/entrada e limpa. |
| `panic = "abort"` derruba o app | Nenhum `unwrap`/`expect` em `runners.rs`; caminho 100% `Result`. |

## O que fica para o próximo marco

- Gerenciar DXVK/VKD3D/runtime e reparar prefixos.
- Instalar/remover runners não-Wine dentro do Deck.
- Checksums assinados, se o lutris.net passar a publicá-los.
