# Marco 3 — Configurações completas do Lutris + ajustes do Deck

**Status:** design para aprovação
**Data:** 2026-12-03
**Escopo:** editar `system.yml`, `runners/<runner>.yml` e `games/<config>.yml` pelo Deck, com valor efetivo, origem, diff, backup, journal e undo; mapeamento de controle e comportamento do Deck.
**Fora do escopo:** tema claro, i18n e sons (Marco 5); escrita no `pga.db`; instalação/gerenciamento de runners (Marco 4).

## 1. Intenção

O Deck já abre jogos, mostra a biblioteca e troca capas. O que ainda obriga a
levantar do sofá e abrir a interface GTK do Lutris é ajustar o que faz o jogo
rodar: versão do Wine, DXVK/VKD3D, GameMode, MangoHud, Gamescope, prefixo,
variáveis de ambiente, argumentos e scripts.

Este marco leva essa responsabilidade para o Deck, com a mesma regra do resto
do projeto: **nunca perder dados**. A pessoa precisa ver o valor que o Lutris
realmente usaria, saber de qual camada ele veio, mudar só o que quer, conferir o
diff e poder desfazer.

## 2. O que “completo” significa aqui

- Todas as camadas: `system.yml`, runner e jogo.
- Todas as opções que o Lutris instalado conhece, com tipo, rótulo, ajuda,
  escolhas e padrão — extraídas do próprio Lutris, não de uma lista paralela.
- Qualquer chave fora do catálogo: YAML bruto por arquivo, com validação.
- Valor efetivo + origem por chave (Jogo / Runner / Sistema / Padrão).
- Diff antes de gravar, backup, journal e undo da última gravação.
- Bloqueio de escrita com o Lutris aberto, conferido no backend.
- Ajustes do Deck: mapeamento de controle e comportamento destrutivo.

Não é “completo” neste marco: tema claro, tradução da interface e sons. O
`docs/PLAN.md` já coloca esses três no Marco 5; puxá-los agora transforma o
Marco 3 em três marcos. A UI deixa isso explícito, sem fingir que existe.

## 3. Decisões

1. **Catálogo dinâmico do Lutris (caminho A).** O backend executa um script
   Python curto no Lutris instalado e extrai `system_options`, `game_options` e
   `runner_options`, com os rótulos traduzidos pelo catálogo gettext do Lutris.
   Teste real: 39 opções de sistema + 28 do Wine + 6 de jogo do Wine em 0,65 s.
   Cache por versão do Lutris. Se a extração falhar, o YAML bruto continua
   funcionando e a UI avisa.
2. **YAML bruto como escape hatch.** Cobre chaves que o catálogo não conhece,
   plugins/versões futuras e tipos que a UI ainda não desenha. Mesma validação,
   backup e journal.
3. **Uma gravação por arquivo.** A UI edita um rascunho por arquivo; “Salvar”
   aplica todas as mudanças daquele arquivo em uma única escrita atômica, um
   backup e uma entrada de journal. Isso evita sete backups para sete toggles
   e evita transação multi-arquivo.
4. **Playtime fica no journal do Deck.** Nada de escrever em `pga.db`; o marco
   não sincroniza tempo de jogo. O Lutris continua dono do banco. Se um dia
   houver sincronização, será um opt-in separado, com backup e undo.
5. **Tema/i18n/sons ficam no Marco 5.** O Deck continua escuro e em pt-BR.
   “Idioma” de jogo (`system.locale`) é uma opção do Lutris e entra no catálogo.
6. **Ajustes do jogo gravam no arquivo do jogo.** As abas `Jogo`,
   `<Runner>` e `Sistema` da tela de um jogo editam as seções `game:`,
   `<runner>:` e `system:` **daquele** `games/<config>.yml`. “Configurar” não
   altera silenciosamente todos os jogos do runner. Os ajustes globais vivem
   em `system.yml` e `runners/<runner>.yml`.
7. **Um rascunho e um hash por arquivo.** Não existe transação multi-arquivo.
   As três abas de formulário do jogo compartilham o rascunho do arquivo do
   jogo (uma gravação, um backup, uma entrada). No Ajustes global, `Sistema`
   e `Runners` têm rascunhos independentes por arquivo; cada SaveBar salva só
   o arquivo atual. `Deck` salva na hora.
8. **Padrões de sistema são por runner.** O catálogo guarda os padrões base e
   os padrões de `sysoptions.with_runner_overrides(runner)`, porque o Lutris
   muda defaults por runner (ex.: Steam/PCSX2 desligam runtime/GameMode). A
   aba `Sistema` de um jogo usa os padrões do runner daquele jogo.
9. **`env` mescla por chave; `overrides` substitui o mapa inteiro.** Só o
   `env` do `system:` tem merge por chave no Lutris. `overrides` é uma opção
   de runner: a camada maior que define o mapa vence inteira. A UI do `env`
   edita subchaves; a de `overrides` edita o mapa local inteiro (com opção de
   copiar o efetivo ao criar o override).
10. **YAML bruto é por arquivo e existe em todo escopo.** Cada escopo
    (sistema, runner, jogo) tem um editor bruto no cabeçalho, com leitura,
    hash, validação, diff, backup e undo. Não é só do jogo.
11. **Lista de runners é a união do banco, das pastas e dos YAMLs.** Candidatos
    = runners distintos no `pga.db` + subpastas de `<data>/runners` + stems de
    `config_root/runners/*.yml`, sempre incluindo `wine` e `linux`. Não se
    importam os ~40 módulos do Lutris. Runner que não importa aparece com
    aviso e acesso ao YAML bruto.
12. **Sem catálogo estático de fallback.** Se o Python falhar, o modo
    degradado é o YAML bruto — completo, porém menos amigável — e a UI diz
    isso. Um catálogo curado paralelo é entrega nova, não deste marco.

## 4. Como o Lutris resolve configuração (fonte da verdade)

O comportamento foi conferido em `/usr/lib/python3.15/site-packages/lutris/`
(`settings.py`, `config.py`, `runners/wine.py`).

- `CONFIG_DIR` é `$XDG_CONFIG_HOME/lutris` se a pasta existir; senão
  `$XDG_DATA_HOME/lutris`. Neste sistema a pasta `~/.config/lutris` não existe,
  então tudo vive em `~/.local/share/lutris`. O Deck usa a mesma regra.
- Arquivos: `system.yml`, `runners/<runner>.yml`, `games/<configpath>.yml`.
- Cascata de leitura, do menor para o maior:
  - sistema: `system` do `system.yml`;
  - runner: `system` + `<runner>` do arquivo do runner;
  - jogo: `system` + `<runner>` + `game` do arquivo do jogo.
- `env` é um mapa que **se mescla** entre camadas; a camada maior vence por
  chave. Não é substituição do mapa inteiro.
- O arquivo do jogo também contém metadados do instalador (`script`, `name`,
  `slug`, `version`, `year`). Eles não são opções e precisam sobreviver a
  qualquer gravação.

## 5. Arquitetura

### 5.1 Core (`crates/lutris-core`)

Novo módulo `settings.rs` (ou `config.rs` expandido) com:

- `ConfigScope`: `System`, `Runner { runner }`, `Game { game_id }`.
- `ConfigTarget`: nível, arquivo absoluto, runner e id de configuração.
- `OptionDef`: `config_section`, `option`, `kind`, `label`, `help`, `group`,
  `default`, `choices`, `advanced`, `dynamic_default`, `dynamic_choices`.
- `ConfigEntry`: definição + valor efetivo + origem + valor local + overridden
  + origens por subchave (só `env`; `overrides` é mapa inteiro).
- `ConfigView`: alvo, `exists`, `hash`, grupos com entradas, `degraded`.
- `ConfigChange`: `{ section, key, subkey?, value?, remove }`.
- `JournalEntry`: id, alvo, escopo, `at`, `kind` (`apply`/`raw`/`undo`),
  `changes[]`, `backup`, `created`, `result_hash`, `undoes?`.
- `resolve_effective` com proveniência por chave, reaproveitando o merge atual
  mas sem perder de qual arquivo veio cada valor.
- `extract_schema` (chama o Python), `load_schema_cache`, `save_schema_cache`.
- `apply_changes`, `save_raw`, `undo_last`, `read_journal`.
- Lock de escrita (`flock`) e conferência de `lutris_running()`.

### 5.2 Extração do catálogo

Script Python embutido no Rust (`src-tauri/src/schema.py` via `include_str!`):

1. `gi.require_version("Gtk", "3.0")` antes de importar runners (o Lutris usa
   Gtk 3; sem isso o import falha com Gtk 4 já carregado).
2. `gettext.translation("lutris", localedir="/usr/share/locale",
   languages=["pt_BR"])` para rótulos/ajudas; fallback para o inglês.
3. `sysoptions.system_options` + `game_options`/`runner_options` de cada
   runner. Para cada runner, chamar `sysoptions.with_runner_overrides(runner)`
   e guardar os defaults efetivos de sistema em `system_defaults_by_runner`;
   `system_defaults` guarda os defaults base (sem runner).
4. Resolver `default`/`choices` chamáveis com try/except e timeout global; se
   falhar, marcar `dynamic_*` e deixar a UI mostrar “Padrão do Lutris” sem
   valor.
5. Imprimir **somente JSON** no stdout; logs/warnings no stderr.

Execução:

- Nativo: `python3 -I -c <script> -- <runners>` com env allowlist
  (`PATH`, `HOME`, `XDG_*`, `LANG`, `LANGUAGE`, `LD_LIBRARY_PATH`,
  `GI_TYPELIB_PATH`). Nada de shell.
- Flatpak: tentar `flatpak run --command=python3 net.lutris.Lutris ...`; se
  falhar, `degraded` + YAML bruto.
- Timeout de 5 s; o comando é async/spawn_blocking para não travar a UI.
- Cache: `~/.cache/lutris-deck/lutris-schema.json`, com
  `schema_version`, `lutris_version`, lista de runners, `defaults_by_runner` e
  `generated_at`. Invalida quando a versão, a lista ou o `schema_version`
  mudam. Botão “Recarregar catálogo” força.
- Slugs validados com `^[a-z0-9_]+$`.
- Candidatos: união dos runners do banco, subpastas de `<data>/runners` e
  stems de `config_root/runners/*.yml`, sempre com `wine` e `linux`. Cada um é
  tentado; falha vira `RunnerSchema { error }` com opções vazias, sem derrubar
  os demais.

### 5.3 Caminhos de escrita

Novos alvos em `paths.rs`:

- `config_root()` = `config_dir` ou `data_dir`.
- `system_yml_target()` = `system_yml` existente ou `config_root/system.yml`.
- `runner_config_target(runner)` = `config_root/runners/<runner>.yml`, mesmo
  que ainda não exista.
- Jogo: `game.config_path` (absoluto, já resolvido pelo core). Se não existir,
  erro claro: abra o jogo uma vez no Lutris.

Todos os alvos são resolvidos no backend a partir do escopo; a UI nunca envia
um caminho arbitrário.

Propriedade de cada tela (o ponto que o revisor pediu para fechar):

| Tela | Aba | Arquivo | Seções alteradas |
|---|---|---|---|
| Ajustes global | Sistema | `system.yml` | `system` |
| Ajustes global | Runners | `runners/<runner>.yml` | `<runner>`, `system` |
| Ajustes do jogo | Jogo | `games/<config>.yml` | `game` |
| Ajustes do jogo | `<Runner>` | `games/<config>.yml` | `<runner>` |
| Ajustes do jogo | Sistema | `games/<config>.yml` | `system` |
| YAML bruto | qualquer | o arquivo do escopo | tudo |

Consequência: o escopo `Game { id }` sempre resolve para o arquivo do jogo; o
`ConfigChange.section` diz qual das três seções daquele arquivo muda. O escopo
`Runner { runner }` e `System` só existem no Ajustes global.

### 5.4 IPC (Tauri)

```ts
get_config_schema(force?: boolean): SchemaResponse
get_config(scope: ConfigScope): ConfigView
apply_config_changes(scope, changes: ConfigChange[], expectedHash: string): ConfigApplyResult
get_raw_config(scope): RawConfig            // { text, hash, path, exists }
save_raw_config(scope, text: string, expectedHash: string): ConfigApplyResult
get_config_history(scope): JournalEntry[]
undo_last_config(scope): ConfigApplyResult
get_deck_settings(): DeckSettings
save_deck_settings(settings: DeckSettings): DeckSettings
```

`ConfigApplyResult` devolve `{ entry, view }` para a UI atualizar sem um
segundo round-trip. Erros usam o `LutrisError` serializado (`code` + `message`).

Novos códigos de erro:

- `config_stale`: o arquivo mudou fora do Deck; recarregue antes de salvar.
- `config_symlink`: alvo é symlink; o Deck não substitui o link.
- `config_locked`: outra instância do Deck está gravando.
- `config_not_found`: jogo sem arquivo de configuração.
- `schema_unavailable`: catálogo indisponível; YAML bruto segue funcionando.
- `lutris_running_config`: Lutris aberto; feche para editar.

### 5.5 UI (React)

`src/screens/Settings.tsx` (novo) e `src/components/settings/*`:

- `SettingsScreen` — rota `settings`; decide entre escopo global e jogo.
- `SettingsHeader` — título, subtítulo, ações (Recarregar, Abrir arquivo,
  Histórico, Abrir Lutris).
- `SettingsTabs` — trilha segmentada; global: `Sistema | Runners | Deck`;
  jogo: `Jogo | <Runner> | Sistema`. O YAML bruto é uma ação do cabeçalho
  (`RawEditor`), não uma aba, e existe em todos os escopos.
- `OptionGroup` / `OptionRow` — label, ajuda, controle, origem, remover.
- `OptionControl` — bool, texto, número, path/file/directory, choice,
  choice-with-entry, mapping.
- `ChoiceModal` — lista de escolhas com foco; “Personalizado…” quando
  `choice_with_entry`.
- `TextPrompt` — teclado virtual reaproveitando o layout da busca, com linha
  de símbolos (`= : / \ . _ - + ; , " '`) e ações Aplicar/Cancelar. Usado para
  args, env, paths e valores personalizados.
- `RawEditor` — tela/modal de arquivo inteiro: path, aviso “o Lutris reescreve
  o YAML”, textarea mono, hash, diff de linhas, salvar. Mesma guarda de hash,
  backup, journal e undo. Disponível em sistema, runner e jogo.
- `DiffModal` — lista `rótulo: antes → depois`, com Aplicar/Cancelar.
- `HistoryPanel` — drawer com as entradas do alvo; “Desfazer” só na última
  gravação não desfeita.
- `SaveBar` — “N alterações” + Descartar + Revisar e salvar.
- `SettingsDeck` — mapeamento de controle e comportamento.

A tela global entra como nova aba de topo **Ajustes** (`SlidersHorizontal`);
o ícone de `Sistema` vira `Info` para não duplicar engrenagem. O jogo abre a
mesma tela pelo botão **Configurar** da página do jogo.

## 6. Modelo de dados

### 6.1 Rust

```rust
pub enum ConfigScope {
    System,
    Runner { runner: String },
    Game { game_id: i64 },
}

pub enum Origin { Game, Runner, System, Default, Unset }

pub struct ConfigEntry {
    pub section: String,        // "system" | "game" | "<runner>"
    pub option: String,         // "dxvk", "env", "args"...
    pub kind: String,           // bool, choice, mapping...
    pub label: String,
    pub help: String,
    pub group: String,
    pub advanced: bool,
    pub effective: Option<serde_json::Value>,
    pub origin: Origin,
    pub local: Option<serde_json::Value>,
    pub overridden: bool,
    pub effective_origins: Option<BTreeMap<String, Origin>>, // só env
    pub choices: Option<Vec<Choice>>,
    pub dynamic_default: bool,
    pub dynamic_choices: bool,
}
```

`ConfigView` carrega `entries` já agrupadas por `group`, `exists`, `hash`,
`target_path`, `runner`, `degraded` e `note`. O `default` de cada entrada é
resolvido com os defaults do runner em contexto (ou base, no Sistema global);
`effective_origins` só é preenchido para `env`, que mescla por chave.
`overrides` é tratado como mapa inteiro: a origem é da camada que define o
mapa, e editar cria/substitui o mapa local.

### 6.2 TypeScript

`src/lib/types.ts` espelha os tipos acima. `ConfigScope` usa união discriminada
por `kind` (`system`/`runner`/`game`), com camelCase no IPC.

## 7. Escrita segura

Ordem de uma gravação (`apply_changes`/`save_raw`), sempre de **um arquivo**:

1. Resolver o alvo a partir do escopo; recusar caminho fora das pastas de
   configuração.
2. Recusar symlink.
3. `lutris_running()` → `lutris_running_config`.
4. Adquirir `flock` exclusivo em `~/.cache/lutris-deck/config.lock`.
5. Ler o arquivo atual e comparar o hash com `expected_hash`; se mudou →
   `config_stale` (nada é escrito).
6. Parsear YAML; exigir mapa na raiz; exigir que as seções alteradas sejam
   mapas (criar se ausentes).
7. Aplicar as mudanças em memória. Para `env`, aceitar subchave e fazer
   merge por chave; para `overrides` e outros mappings, aceitar o mapa
   inteiro. Remover mapas vazios; preservar `script`, `name`, `slug` e demais
   chaves.
8. Serializar; validar de novo; backup do original em
   `~/.local/share/lutris-deck/backups/config/`; arquivo temporário no mesmo
   diretório; `fsync`; `rename`; `fsync` do diretório.
9. Preservar o modo do arquivo original; para arquivo novo, `0600`.
10. Anexar entrada no journal `~/.local/share/lutris-deck/config-journal.jsonl`
    (0600), com diff, backup, `result_hash` e `created`.
11. Devolver a entrada + a view recarregada.

Invariantes:

- Nunca abrir `pga.db` em modo escrita. O banco continua somente leitura.
- Nunca gravar com o Lutris aberto, nem “só essa chave”.
- Nunca apagar chave que não foi alterada pelo Deck.
- Nunca perder `script:`/metadados do instalador.
- Uma gravação nunca cruza arquivos: o jogo inteiro (três abas) é um arquivo;
  `Sistema` e cada runner global são arquivos distintos.
- Comentários YAML não sobrevivem (o próprio Lutris também não os preserva);
  isso é documentado na UI como “o Lutris reescreve o arquivo”.
- Logs citam caminho e chave, nunca valores de `env`.

Undo:

- Só a última gravação não desfeita do alvo é desfazível.
- Se o hash atual do arquivo for diferente do `result_hash`, recusar:
  “o arquivo mudou depois; desfaça manualmente”.
- Undo faz backup do estado atual antes de restaurar; se a gravação criou o
  arquivo, o undo o remove (com backup).
- Undo também entra no journal (`kind: undo`, `undoes: <id>`), então o
  histórico mostra a operação.

## 8. Ajustes do Deck

Arquivo `~/.config/lutris-deck/settings.json` (0600):

```json
{
  "version": 1,
  "controller": {
    "confirm": "south",
    "back": "east",
    "context": "north",
    "secondary": "west",
    "menu": "start",
    "view": "select",
    "lb": "lb",
    "rb": "rb",
    "lt": "lt",
    "rt": "rt"
  },
  "behavior": {
    "confirmDestructive": true,
    "reduceMotion": false
  }
}
```

- Guide continua fixo (segurar para voltar ao jogo); não é remapeável.
- Captura: o backend emite `physical` junto do botão normalizado; a UI em
  modo captura pega o próximo press. Também há seleção por lista para quem
  estiver no teclado.
- Conflito de botão físico é recusado com mensagem clara.
- O mapeamento é lido pela thread do `gilrs` a cada evento; salvar aplica na
  hora, sem reiniciar. `Deck` não usa SaveBar: cada mudança grava o
  `settings.json` imediatamente (com toast e rollback em erro).
- “Confirmar antes de desinstalar” adiciona um modal de confirmação ao botão
  que hoje só mostra um aviso.
- “Reduzir movimento” adiciona uma classe no shell que desliga animações
  (respeita também `prefers-reduced-motion`).

## 9. Navegação, foco e estados

- Nova rota `settings`. Topbar: `Início · Biblioteca · Ajustes · Sistema`.
- `Ajustes` sem jogo: abas `Sistema | Runners | Deck`; `Runners` tem uma
  trilha de runners instalados (Wine, Linux, PCSX2, …) antes das opções.
- `Ajustes` com jogo (aberto por **Configurar**): abas
  `Jogo | <Runner> | Sistema`; o YAML bruto fica no cabeçalho; voltar retorna
  à página do jogo.
- Cada opção mostra o valor efetivo e um selo de origem. Editar cria override
  **no arquivo da tela**; **X** remove o override e volta a herdar.
- Rascunho é por arquivo. As três abas de formulário do jogo compartilham um
  rascunho; no global, cada arquivo tem o seu. Trocar de aba preserva o
  rascunho do arquivo; sair da tela com rascunho sujo pede confirmação.
- Abrir o YAML bruto de um arquivo com rascunho de formulário sujo pede para
  salvar ou descartar antes (nunca mistura dois rascunhos no mesmo arquivo).
- Rodapé de gravação fixo quando há rascunho; **Y** abre o histórico.
- `HintBar` ganha a variante de ajustes: A Editar, B Voltar, X Remover,
  Y Histórico, LB/RB Seções.
- Foco inicial: primeira aba; ao voltar do jogo, foca **Configurar**.
- Texto usa `TextPrompt` (controle) e teclado físico; paths usam o diálogo
  nativo + opção de digitar.
- `Lutris aberto`: banner de bloqueio e Salvar desabilitado; a checagem
  decisiva é no backend.
- `degraded`: aviso “catálogo indisponível; use o YAML bruto”.
- `stale`: modal “o arquivo mudou; recarregue”.
- `sem arquivo`: mostra padrões e avisa que o arquivo será criado ao salvar.
- Vazio (runner sem opções), carregando (skeleton), erro (retry).

## 10. Testes

Core (Rust):

- proveniência: sistema → runner → jogo; `env` mesclado por chave; `overrides`
  substituído inteiro; padrão base e padrão por runner; não definido.
- escrita: bool/string/int; override e remoção; `env` por subchave; `overrides`
  como mapa inteiro; seção vazia removida; `script:` preservado; backup
  criado; modo preservado; gravação do jogo toca só o arquivo do jogo.
- rascunhos: três abas do jogo no mesmo hash; `Sistema`/`Runners` globais com
  hashes independentes.
- hash obsoleto, symlink, Lutris aberto e lock recusam sem tocar no arquivo.
- journal: append/read; undo restaura; undo de arquivo criado remove; undo
  recusa se o hash mudou; `result_hash`.
- schema: JSON fixture, labels traduzidos, defaults por runner, cache
  hit/miss, JSON inválido, Python ausente → degraded; candidatos união.
- raw: `get_raw_config` devolve texto+hash; save_raw valida, faz backup e
  undo; hash obsoleto recusa.
- settings do Deck: defaults, load/save, conflito, 0600.
- smoke real (exemplo, não CI): extrair o schema do Lutris instalado.

Frontend:

- `pnpm build` (tsc + vite).
- Verificação visual das telas em 1440, 1024 e 390 (CSS real).
- Teste manual: abrir Ajustes, editar um toggle, ver diff, salvar, desfazer;
  abrir Ajustes com Lutris aberto e confirmar bloqueio; remapear um botão.

## 11. Entregas

1. **Motor**: paths/targets, proveniência (env por chave, overrides inteiro),
   schema+cache com defaults por runner, `get_raw_config`, writer, journal,
   undo, lock, testes.
2. **IPC + tipos + demo**: comandos, `api.ts`, `types.ts`, fixtures de
   demonstração.
3. **UI global**: aba Ajustes, Sistema/Runners/Deck, controles, YAML bruto,
   diff, savebar por arquivo, estados.
4. **UI do jogo**: rota, abas Jogo/Runner/Sistema, YAML bruto no cabeçalho,
   entrada pelo Configurar.
5. **Deck**: settings.json, mapeamento com captura, confirmação destrutiva,
   reduzir movimento.
6. **Polimento**: foco/controle, responsivo, acessibilidade, hints, docs,
   build final e smoke real.

Cada entrega compila e roda; o marco só fecha quando o caminho completo
(editar → diff → salvar → desfazer) funciona na janela nativa.

## 12. Riscos e limites

- Extração Python depende do Lutris nativo; no Flatpak pode falhar. O modo
  degradado é só o YAML bruto — completo, menos amigável; não há catálogo
  estático paralelo neste marco.
- Defaults/choices dinâmicos podem ser indisponíveis; a UI não inventa valor.
- `serde_yaml` reescreve o arquivo e perde comentários (o Lutris também).
- Escrita com o Lutris aberto é bloqueada, mas uma corrida entre a checagem e
  o rename é possível; o lock do Deck reduz a janela, não elimina a do Lutris.
- Texto livre no sofá é limitado; o `TextPrompt` cobre o essencial, mas YAML
  bruto e paths longos pedem teclado.
- Tema/i18n/sons não entram; a UI diz onde eles ficam.

## 13. Arquivos tocados (previsto)

- `crates/lutris-core/src/settings.rs` (novo)
- `crates/lutris-core/src/config.rs`, `paths.rs`, `model.rs`, `error.rs`
- `crates/lutris-core/tests/settings.rs` (novo)
- `src-tauri/src/lib.rs`, `src-tauri/src/schema.py` (novo), `gamepad.rs`
- `src-tauri/Cargo.toml`, `crates/lutris-core/Cargo.toml` (lock/deps)
- `src/lib/api.ts`, `types.ts`, `demo.ts`
- `src/screens/Settings.tsx` (novo), `src/screens/System.tsx`
- `src/components/settings/*` (novo), `TopBar.tsx`, `HintBar.tsx`,
  `GamePage.tsx`, `App.tsx`
- `src/styles/app.css`
- `docs/PLAN.md`, `README.md`, `docs/DESIGN.md`

## 14. Critérios de aceite

- Abrir **Ajustes** e ver todas as opções de sistema e de cada runner
  instalado, com rótulo em pt-BR, valor efetivo e origem.
- Abrir **Configurar** em um jogo e editar opções de jogo, runner e sistema
  **no arquivo daquele jogo**; remover um override e ver o valor herdado
  voltar, sem afetar os outros jogos do runner.
- Ver o diff, salvar em uma única gravação e desfazer pelo toast/histórico.
- Editar uma chave fora do catálogo pelo YAML bruto em qualquer escopo
  (sistema, runner e jogo), com a mesma segurança.
- Com o Lutris aberto, nenhuma escrita acontece e a UI explica o motivo.
- Remapear um botão do controle e ver a mudança valer sem reiniciar.
- Nenhuma escrita em `pga.db`; nenhum dado perdido; backups e journal em 0600.
