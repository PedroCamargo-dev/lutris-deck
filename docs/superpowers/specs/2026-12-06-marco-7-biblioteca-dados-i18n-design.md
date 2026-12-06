# Marco 7 — Biblioteca, dados e i18n

**Data:** 2026-12-06
**Status:** design para aprovação
**Escopo aprovado:** gênero com cache/filtro, sincronização controlada de
playtime no `pga.db` e i18n pt-BR + inglês.
**Fora do escopo:** Flatpak, modo sessão, Guide no Wayland, controles físicos e
filtros além de gênero (ano, plataforma, tags).

Este marco é um **programa em três entregas independentes**, nesta ordem:

1. **7.1 — Gênero** (0.6.0): somente leitura de rede + cache local; risco baixo.
2. **7.2 — Playtime** (0.7.0): escrita controlada no `pga.db`; risco médio.
3. **7.3 — i18n** (0.8.0): pt-BR + inglês; risco baixo, trabalho grande.

Cada entrega tem design, plano, testes e release próprios. O Marco 7 só fecha
quando as três estiverem publicadas.

## Intenção e por quê

O Deck já lê e mostra a biblioteca, mas ainda falta o que o usuário usa para
navegar e confiar nos dados:

- **Gênero** não existe no `pga.db`; a única fonte é o endpoint de detalhe do
  Lutris, uma requisição por jogo. Sem cache, filtrar por gênero é inviável.
- **Tempo jogado**: o Deck registra sessões no `sessions.jsonl`, mas o
  `pga.db` do Lutris não recebe esse tempo. O usuário vê “No Lutris” e “No
  Deck” separados e o tempo do Deck nunca chega ao Lutris.
- **Idioma**: a UI é toda pt-BR hardcoded, inclusive números/datas. Quem
  prefere inglês não tem opção.

O objetivo é fechar essas três lacunas **sem** transformar o Deck em outra
coisa e sem abrir mão da regra de nunca perder dados.

## Objetivos

- Filtrar a Biblioteca por gênero, com cache persistente, atualização manual
  (e opcional para instalados) e indicação de quantos jogos ainda não têm gênero.
- Sincronizar o tempo das sessões do Deck para `games.playtime`/`lastplayed`
  com backup, transação atômica, ledger idempotente e rollback.
- Oferecer pt-BR e inglês na UI, com datas/números no locale escolhido.

## Não objetivos

- Escrever no `pga.db` fora do fluxo de playtime (e das exceções já existentes
  de adicionar jogo/ROM).
- Baixar gêneros de jogos que não estão no lutris.net (slug local devolve 404;
  fica “Sem gênero”).
- Traduzir nomes de jogos, caminhos, YAML ou mensagens dinâmicas do Lutris.
- Reescrever todo o backend para códigos de erro estruturados; o i18n cobre a
  UI e mapeia os códigos conhecidos, com detalhe técnico como fallback.
- Flatpak, sessão, Wayland, controles físicos.

## Restrições

- Playtime exige Lutris fechado e nenhum jogo rodando; caso contrário, recusa.
- Backup do `pga.db` (`0600`) antes de qualquer escrita; transação; rollback.
- O ledger de sincronização fica em banco SQLite separado, **anexado** ao
  `pga.db` na mesma transação; não altera o schema do Lutris.
- O cache de gêneros é somente leitura de rede; nunca bloqueia a abertura da
  Biblioteca. Falha de rede vira “gênero desconhecido”, não erro fatal.
- Nenhuma requisição em paralelo descontrolada: 1 a cada ~300 ms, com
  cancelamento.
- i18n não pode quebrar o layout: textos em inglês podem ser mais longos;
  testar as telas com `en-US`.
- Datas/números usam `Intl` do locale; nada de `toLocaleString("pt-BR")` fixo
  nas telas.
- Gate de cada entrega: `cargo test` core/Tauri, `pnpm build`; smokes manuais.

## 7.1 — Gênero

### Fonte

`GET https://lutris.net/api/games/<slug>` devolve `genres: [{name}]`. É a fonte
canônica e não exige credencial. Jogos locais/ROMs com slug que não existe no
lutris.net devolvem 404 e ficam sem gênero.

Alternativas descartadas: IGDB em lote (nomes aproximados, credencial, matching
frágil) e um campo novo no `pga.db` (não é nosso schema).

### Cache

`~/.cache/lutris-deck/genres.json` (modo `0600`; não é segredo, mas mantém o
padrão do cache do Deck):

```json
{
  "version": 1,
  "games": {
    "celeste": { "genres": ["Platformer"], "fetched_at": 1796500000 },
    "meu-jogo-local": { "genres": [], "fetched_at": 1796500000, "not_found": true }
  }
}
```

- `fetched_at` em epoch segundos; sucesso vale 7 dias; `not_found` vale 1 dia;
  falha de rede não é cacheada.
- Escrita atômica (temp + rename + fsync), como os YAMLs.

### Core (`crates/lutris-core/src/genres.rs`)

```rust
pub enum GenreFetch { Found(Vec<String>), NotFound }
pub struct GenreEntry { pub genres: Vec<String>, pub fetched_at: i64, pub not_found: bool }
pub struct GenreCache { pub version: u32, pub games: HashMap<String, GenreEntry> }
pub struct GenreStats { pub known: usize, pub not_found: usize, pub pending: usize, pub total: usize }

pub fn load_cache(paths: &LutrisPaths) -> GenreCache;
pub fn fetch_genre(slug: &str) -> Result<GenreFetch>; // 404/429/timeout tratados
pub fn decorate_game(game: &mut Game, cache: &GenreCache);
pub fn decorate_games(games: &mut [Game], cache: &GenreCache);
pub fn genre_stats(games: &[Game], cache: &GenreCache) -> GenreStats;
pub fn enrich_missing(
    paths: &LutrisPaths,
    games: &[Game],
    only_installed: bool,
    force: bool,
    cancel: &AtomicBool,
    progress: impl FnMut(GenreProgress),
) -> Result<usize>;
```

- `Game` ganha `#[serde(default)] pub genres: Vec<String>` e
  `#[serde(default)] pub genre_state: GenreState` (`known`, `not_found`,
  `missing`); `db.rs` inicializa `missing`/vazio; os comandos Tauri decoram a
  partir do cache.
- `fetch_genre` mapeia `ureq::Error::Status(404, _)` para `NotFound`; 429/5xx/
  timeout/rede viram erro (não cacheado). JSON tolerante a `[{name}]` e
  `["X"]`. User-Agent e timeout 15 s.
- `decorate_game`/`decorate_games` são aplicados em **todo comando que devolve
  `Game`**: `list_games`, `get_home` (antes de `home_from_games`), `get_game`,
  `set_cover`, `fetch_igdb_cover`, `add_local_game`, `add_rom_game`. Sem isso,
  trocar capa/adicionar jogo “apaga” os gêneros da tela até recarregar.
- `enrich_missing` ignora entradas válidas quando `force=false`; “Atualizar”
  usa `force=true` (re-busca mesmo dentro do TTL). Grava o cache a cada item,
  emite progresso e checa `cancel` em fatias de ~50 ms (o sleep de 300 ms não
  pode atrasar o cancelamento).
- Cache em `LutrisPaths::deck_cache_dir()/genres.json` (não `~/.cache` fixo);
  escrita atômica `0600`; sucesso TTL 7 dias, `not_found` TTL 1 dia.

### Tauri

- `list_games`/`get_home`/`get_game`/`set_cover`/`fetch_igdb_cover`/
  `add_local_game`/`add_rom_game` decoram `Game` com o cache.
- `genre_stats` devolve `known/not_found/pending/total` para o banner; `pending`
  é o que ainda não foi consultado; `not_found` já está resolvido.
- `refresh_genres(app, state, only_installed, force)` em `spawn_blocking`,
  estado `GenreTask` (cancel + último progresso), eventos `genre-progress` e
  `genre-done`; um por vez. `cancel_genre_refresh` e `get_genre_task`.
- Lutris aberto não impede a leitura de gêneros (é só rede/cache).

### UI

- `Library` ganha o botão **Gênero: Todos** (ou o gênero atual) que abre
  `ChoiceModal` com `Rótulo · N jogos`, ordenado; `Prefs` ganha
  `genre: string` (persistido, validado no `loadPrefs`, resetado se o gênero
  sumir e incluído no `resetKey`).
- Banner discreto quando `pending > 0`: “Gêneros: 12 com gênero · 3 sem fonte ·
  12 pendentes · Atualizar”; “Atualizar” usa `force=true`; “Só instalados” usa
  `only_installed=true`. `not_found` **não** mantém o banner aceso.
- Progresso no banner (N/M) e **Cancelar**; falha vira toast, sem bloquear.
- `GamePage` mostra os gêneros quando existirem; `gameMeta` pode incluí-los.
- O filtro é por **qualquer** gênero do jogo (OR), como os filtros atuais.

### Testes

- `fetch_genre` com 404 (NotFound), 429/5xx/timeout (erro, sem cache) e JSON
  com/sem `genres`, usando fetcher injetado.
- `decorate_game(s)` em todos os comandos que devolvem `Game`; `get_home` com
  gênero após truncate; `genre_stats` com `not_found`/`pending`.
- `enrich_missing` com `force`, `only_installed`, cancelamento e cache
  expirado; TTL.
- `Library`/`Prefs`: gênero selecionado persiste; gênero inexistente reseta.
- Smoke real: abrir a Biblioteca com a biblioteca real e conferir 2–3 gêneros
  no Lutris.

## 7.2 — Playtime

### Modelo

O journal registra `started_at`/`ended_at` em **segundos** e `duration_ms` em
milissegundos. O `pga.db` do Lutris 0.5.x grava **`playtime` em HORAS**
(`game.py`: `playtime += duration / 3600`) e `lastplayed` em epoch segundos.
Confirmado no banco real: `God Of War` tem `playtime = 0.0039` e a sessão de
13.885 ms → 0,0039 h ≈ 14 s.

A sincronização soma `duration_ms / 3_600_000.0` **horas** em `games.playtime`
e atualiza `lastplayed` para o maior `ended_at`. O `db.rs` passa a converter
`playtime` horas → segundos no `Game.playtime_seconds` (corrige o read-path
atual, que lê horas como se fossem segundos); a UI/demo continuam em segundos.

### Ledger transacional

`~/.local/share/lutris-deck/playtime-sync.db` (modo `0600`), SQLite separado,
**anexado** ao `pga.db` durante a transação:

```sql
CREATE TABLE IF NOT EXISTS deck.playtime_sync (
  game_id INTEGER PRIMARY KEY,
  synced_ms INTEGER NOT NULL DEFAULT 0,
  last_ended_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS deck.applied_sessions (
  hash TEXT PRIMARY KEY,
  game_id INTEGER NOT NULL,
  ended_at INTEGER NOT NULL,
  duration_ms INTEGER NOT NULL
);
```

- A identidade de uma sessão é um **hash estável** de
  `(game_id, started_at, ended_at, duration_ms, log_path)` (SHA-256), não
  `ended_at`: duas sessões no mesmo segundo ou relógio voltando não se perdem.
- `pending = sessões do journal cujo hash não está em applied_sessions`;
  `preview` e `sync` usam a **mesma** função `pending_sessions`.
- `ATTACH` fora da transação (a gramática não aceita dentro), com caminho
  vinculado (`ATTACH DATABASE ?1 AS deck`) e ledger pré-criado `0600`;
  depois `BEGIN IMMEDIATE` → updates → `DETACH`/drop.
- Por jogo: `UPDATE games SET playtime=COALESCE(playtime,0)+?,
  lastplayed=MAX(COALESCE(lastplayed,0),?) WHERE id=?`; upsert em
  `playtime_sync`; `INSERT` dos hashes em `applied_sessions`. `COMMIT` único.
- **WAL:** se `pga.db` ou o ledger estiverem em `journal_mode=wal`, a transação
  entre bancos anexados não é atômica; o sync **recusa** com
  `playtime_journal_mode_unsupported` e mensagem clara. O ledger novo nasce em
  `delete`; o `pga.db` real está em `delete` hoje.
- **Backup:** usar `VACUUM INTO` (ou a API de backup do `rusqlite`), não
  `fs::copy`; restore valida `PRAGMA integrity_check`, copia para temp,
  `rename` e **remove `pga.db-wal`/`-shm`** antes de reabrir. O helper de
  backup/restore vira compartilhado (`db_write.rs`) e é usado também por
  add local/ROM.
- **Lock de escrita:** um lock único (arquivo `flock` ou `Mutex` de estado)
  serializa add local, add ROM, import ROMs e playtime sync; sem isso um
  backup/restore pode intercalar com outra escrita.
- Se não houver sessão pendente, `delta = 0`: **não** cria backup nem abre
  transação; devolve zero. Sessões de jogos removidos do Lutris são
  **ignoradas com contagem** (`skipped_sessions`), nunca bloqueiam o sync.
- Revalidar `lutris_running()` e jogo rodando **dentro do core** no momento do
  sync (além do bool do jogo do Deck vindo do Tauri).

Backup do `pga.db` antes; `0600`; se a transação falhar, rollback e restore do
backup; se o backup não puder ser criado, recusa.

### Core (`crates/lutris-core/src/playtime.rs`)

```rust
pub struct PlaytimePreview { pub game_id: i64, pub name: String,
    pub db_seconds: f64, pub pending_ms: u64, pub new_seconds: f64,
    pub last_ended_at: Option<i64> }
pub struct PlaytimeSyncResult { pub games: usize, pub added_ms: u64 }

pub fn preview(paths: &LutrisPaths, sessions: &Path, ledger: &Path)
    -> Result<Vec<PlaytimePreview>>;
pub fn sync(paths: &LutrisPaths, sessions: &Path, ledger: &Path,
    backup_dir: &Path, game_running: bool) -> Result<PlaytimeSyncResult>;
```

- Recusa Lutris aberto, jogo rodando, sessão sem `game_id` existente no banco.
- Reaproveita o helper de backup do `pga.db` (hoje privado em `acquisition.rs`;
  mover para um módulo compartilhado `db_write.rs`).
- O ledger é criado no primeiro sync; se ausente, `last_ended_at=0`.

### UI

- **Ajustes → Deck → Tempo jogado**: botão **Sincronizar tempo do Deck**.
- Abre `ConfirmModal`/painel com prévia: por jogo, “No Lutris agora”, “Do Deck
  pendente”, “Depois”; soma total. Se Lutris aberto/jogo rodando, desabilita.
- Confirmar → backup + sync + toast “N sessões sincronizadas”; recarrega
  Home/Biblioteca/GamePage.
- O GamePage passa a mostrar:
  - “No Lutris” = `game.playtimeSeconds` (agora inclui o que foi sincronizado);
  - “Sessões do Deck” = total do journal, com “X já sincronizadas”;
  - “Pendente de sincronizar” quando houver.
  - `SessionStats` ganha `syncedMs`/`pendingMs` (calculados pelo ledger) para
    não sugerir que os tempos são aditivos.

### Testes

- Preview com sessões sintéticas: soma por jogo, ignora `ended_at` já no ledger.
- Sync com `rusqlite` em fixtures: `playtime` e `lastplayed` corretos,
  idempotência (dois syncs seguidos = zero no segundo), rollback com falha
  injetada, ledger e banco na mesma transação.
- Backup `0600`; recusa com Lutris aberto/jogo rodando.
- Smoke real em uma **cópia** do `pga.db`, nunca no original.

## 7.3 — i18n

### Idiomas e escopo

- **pt-BR** (padrão) e **en-US**.
- Toda string de UI: telas, componentes, modais, toasts, labels de acessibilidade,
  formatos de data/número.
- Mensagens dinâmicas do backend (Lutris/Python/I/O) continuam como detalhe
  técnico; a UI mostra um título localizado + o detalhe. Onde `LutrisError.code()`
  existe, mapear para uma mensagem localizada; `Config/Process/Io` usam um
  texto genérico localizado + detalhe.

### Estrutura

```
src/i18n/
├── index.tsx        # I18nProvider, useI18n, t(key, params), plural
├── pt-BR.ts         # Record<MessageKey, string>
└── en-US.ts         # Record<MessageKey, string>
```

- `MessageKey` é uma união gerada a partir do `pt-BR` (`keyof typeof ptBR`);
  `en-US` é `Record<MessageKey, string>` — chave faltando quebra o `tsc`.
- `t` aceita `{name}`, `{count}`, `{total}`; plurais por `plural(key, count)`
  com `one/other` no dicionário.
- `I18nProvider` recebe `language` de `DeckSettings`; `useI18n()` devolve
  `{ t, plural, locale, language }`.
- `format.ts` recebe `locale` (ou usa um `createFormatters(locale)`); as telas
  passam o locale do hook. Nada de `"pt-BR"` fixo.
- `document.documentElement.lang` e `meta` acompanham o idioma.

### Settings v3

`DeckSettings` ganha `language: "pt-BR" | "en-US"` (padrão `pt-BR`);
`SETTINGS_VERSION = 3`. `load_from` migra v1 → v2 → v3 e v2 → v3, preservando
controle, comportamento, tema e sons; `save_to` grava v3. O frontend
`DEFAULT_DECK_SETTINGS` e o demo acompanham; o `localStorage` do demo migra.

### UI

- Ajustes → Deck → Aparência e som ganha **Idioma: Português (Brasil) / English**.
- Trocar o idioma salva e aplica na hora; sem reiniciar.
- Textos em inglês mais longos: revisar Home, Biblioteca, Jogo, Ajustes,
  Adicionar, Runners, Sistema, modais, busca, teclado, toasts e rodapé.

### Tradução

- Extrair todas as strings para `pt-BR.ts` (mesmo texto atual) e escrever
  `en-US.ts` equivalente.
- Nomes de jogos, caminhos, YAML, mensagens do Lutris e dados do demo não são
  traduzidos.
- Termos técnicos (runner, prefixo, YAML, Flatpak, Proton) permanecem.

### Testes

- `pnpm build`: `tsc` garante que `en-US` cobre todas as chaves.
- `scripts/check-i18n.mjs` (sem dependência): compara as chaves dos dois
  dicionários e falha se faltar/sobrar; roda no gate.
- Revisão visual nas duas línguas; checar overflow/truncamento em botões,
  chips, modais e rodapé.
- `format.ts` com locales pt-BR/en-US: datas relativas, durações, números.

## Decisões da revisão técnica (2026-12-06)

1. **Playtime em horas:** o sync grava `duration_ms / 3_600_000.0`; o `db.rs`
   converte horas → segundos em `Game.playtime_seconds`. Teste: `0,5 h` no
   banco → `1800 s` na UI; sync de `3.600.000 ms` → `+1.0 h`.
2. **Sessões órfãs:** ignoradas com contagem (`skipped_sessions`), não bloqueiam
   o sync. O hash entra em `applied_sessions` com `skipped=1` para não repetir
   o aviso; se o jogo voltar, a sessão antiga não é reaplicada.
3. **Identidade de sessão:** hash SHA-256 de
   `(game_id, started_at, ended_at, duration_ms, log_path)` em
   `applied_sessions`; `preview` e `sync` usam a mesma `pending_sessions`.
4. **WAL/backup/lock:** recusar sync se `pga.db` ou ledger estiverem em WAL;
   backup via `VACUUM INTO`/API; restore com `integrity_check`, temp+rename e
   remoção de `-wal`/`-shm`; lock único para todos os escritores do `pga.db`;
   `delta=0` não abre transação nem cria backup.
5. **`SessionStats`:** ganha `syncedMs`/`pendingMs`; `get_session_stats(state)`
   calcula do ledger; demo/types/GamePage atualizados; após sync, App recarrega
   home+games+gamePage+stats; labels “Total no Lutris” / “Registrado pelo Deck”
   / “Sincronizado” / “Pendente”.
6. **Estado do gênero:** `Game.genreState` (`known`/`not_found`/`missing`);
   `genre_stats {known,notFound,pending,total}`; o banner só aparece com
   `pending>0` e mostra “X com gênero · Y sem fonte · Z pendentes”. Cache
   vencido continua sendo exibido/filtrado (stale-while-revalidate) até uma
   atualização; “Atualizar” usa `force=true`.
7. **`fetch_genre`:** `GenreFetch::{Found,NotFound}`; 404 = `NotFound`,
   429/5xx/timeout/rede = erro não cacheado; JSON tolerante a `[{name}]` e
   `["X"]`; caminho via `deck_cache_dir()`; escrita atômica `0600`.
8. **Decorar `Game` em todo lugar:** `list_games`, `get_home` (antes de
   `home_from_games`), `get_game`, `set_cover`, `fetch_igdb_cover`,
   `add_local_game`, `add_rom_game`.
9. **Nomes de gênero:** exibidos como o Lutris devolve (canônico em inglês);
   não traduzimos dados do Lutris. A UI em pt-BR traduz apenas os rótulos
   próprios, não os nomes de gênero.
10. **Testes de rede:** `enrich_missing`/`fetch_genre` aceitam fetcher injetado
    para testar 404/429/timeout/JSON sem rede.
11. **i18n:** labels em constantes de módulo (`ACTION_LABELS`,
    `PHYSICAL_LABELS`, `SORT_LABEL`, `DEFAULT_PREFS`) viram funções/`useMemo`
    dependentes do idioma; `format.ts` vira `createFormatters(locale,t)` (não só
    locale); inventário cobre **todo** o app, incluindo editor de configuração
    (`ConfigPane`, `OptionRow`, `OriginBadge`, `SaveBar`, `DiffModal`,
    `HistoryPanel`, `RawEditor`, `ChoiceModal`, `TextPrompt`, `States`,
    `TopBar`, `HintBar`, `SearchOverlay`) e não só as telas listadas.
12. **Settings v3:** migração 1→3 e 2→3 preenchendo `language: PtBr`;
    `Language` com `#[serde(rename = "pt-BR")]`; `normalizeDeckSettings` aceita
    3; `DEFAULT_DECK_SETTINGS`/demo em 3; teste de versão desconhecida passa a
    usar 4; `MessageKey = keyof typeof ptBR` com `ptBR as const`;
    `check-i18n.mjs` roda no gate (Node 22 com type stripping ou parser).
13. **Mensagens do backend:** a UI usa `phase`/`status` de enums para progresso
    e conclusão; `RunnerProgress.message`/`RunnerDone.message` são detalhe de
    debug, não texto principal. `apiError`/notas usam título localizado +
    detalhe; `errorText(error, t)` mapeia `code` para `error.<code>` e mantém
    `message` como detalhe. Novos códigos: `playtime_journal_mode_unsupported`,
    `playtime_lutris_running`, `playtime_game_running`, `playtime_no_pending`.
14. **Props de estado:** `DeckPane` recebe `lutrisRunning`/`gameRunning` de
    `SettingsScreen`/`App`; playtime e gênero recarregam os dados após concluir.
15. **`lutris_running`:** checar o processo real (`comm`/executável
    `lutris`/`net.lutris.Lutris`) em vez de substring de cmdline, para não
    bloquear sync por um `xdg-open` ou pelo prefixo Wine do próprio jogo.

## Rollout

| Entrega | Versão | Conteúdo |
|---|---|---|
| 7.1 | **0.6.0** | Gênero/cache/filtro |
| 7.2 | **0.7.0** | Playtime sync + ledger + prévia |
| 7.3 | **0.8.0** | i18n pt-BR/en-US |

Cada uma: docs/PLAN/README, testes, tag e release com AppImage/DEB/RPM.

## Riscos

| Risco | Mitigação |
|---|---|
| API do Lutris limitar/derrubar | 300 ms entre requisições, cancelar, cache, 404 separado, sem bloquear a UI. |
| Gênero desatualizado | TTL 7 dias + “Atualizar”; 404 TTL 1 dia. |
| Playtime contar duas vezes | Ledger transacional anexado; idempotência testada; sync manual. |
| Sync corromper o banco | Backup `0600`, `BEGIN IMMEDIATE`, rollback, restore; Lutris fechado. |
| Ledger apagado | Documentar que apagar o ledger duplica o tempo; o Deck não apaga. |
| UI mostrar tempos aditivos | `SessionStats` separa sincronizado/pendente; labels explícitos. |
| i18n quebrar layout | Revisão nas duas línguas; textos longos; `tsc` + check de chaves. |
| Tradução incompleta | `Record<MessageKey,string>` + `check-i18n.mjs` no gate. |
| Migração v2→v3 perder ajustes | Testes de migração preservando controle/tema/sons. |

## Decisões tomadas (chamadas minhas)

1. Gênero vem do **Lutris detail API** com cache; IGDB em lote fica de fora.
2. Enriquecimento é **manual/opt-in** (não dispara rede sozinho no boot);
   “Atualizar” pode limitar a instalados.
3. Playtime é **manual**, com prévia e confirmação; nunca automático.
4. Ledger em **SQLite anexado** na mesma transação do `pga.db`; sem alterar o
   schema do Lutris.
5. `directory` e `platform_label` do Marco 6 permanecem como estão.
6. i18n **pt-BR + en-US**, UI completa; detalhes dinâmicos do backend ficam
   como detalhe técnico localizado por código quando possível.
7. O Marco 7 é entregue em **três releases** (0.6.0, 0.7.0, 0.8.0).
