# Lutris Deck

Uma casca 10-foot para o Lutris: biblioteca, lançamento e diagnóstico em uma
interface feita para sofá e controle. O **Lutris continua sendo o motor**; este
app é só a camada visual e de controle.

**Estado:** Marcos 1, 2 e 3 funcionais. O app lê a biblioteca real, navega por
controle (ou teclado), lança o jogo pelo script autocontido do Lutris, volta
quando o processo termina e oferece tela do jogo, busca com teclado virtual,
filtros, troca de capa e **edição segura das configurações** (`system.yml`,
por runner e por jogo) com diff, backup, journal e undo.

---

## O que já funciona (Marcos 1 a 7.4)

- **Leitura da biblioteca real** em `pga.db`, sempre em modo somente leitura.
- **Detecção de caminhos** espelhando o Lutris 0.5.22:
  `XDG_CONFIG_HOME/lutris` e, se não existir, `DATA_DIR` — mais Flatpak
  (`~/.var/app/net.lutris.Lutris/...`).
- **Home** com destaque, “Continuar jogando”, “Instalados”, “Favoritos” e
  “Recentes”.
- **Biblioteca** em palco full-bleed com prateleira horizontal virtualizada:
  arte do jogo em foco, **Jogar direto da prateleira** e painel **Sobre** com
  resumo/nota/imagens do IGDB (quando disponível). Filtros (incluindo gênero)
  e ordenação ficam no painel **Filtros**; a seleção sobrevive a Detalhes.
- **Controle** lido no Rust com `gilrs` (evdev/udev), com hot-plug, repetição de
  D-pad/analógico, glifos por família (Xbox/PlayStation/Switch) e fallback de
  teclado.
- **Lançamento** via `lutris -b <id>` → script bash autocontido → processo real
  supervisionado (sem o cliente GTK). O Deck esconde a janela, solta o controle
  e volta ao sair. Requer o Lutris fechado; com ele aberto, o Deck explica e
  oferece “Abrir no Lutris”.
- **Voltar com o jogo rodando:** segure **Guide por ~1,2 s** para reabrir o Deck.
  O banner mostra “Voltar ao jogo” e “Encerrar”; encerrar pelo Deck é tratado
  como parada intencional, não como crash. Launchers como o Epic podem minimizar
  para a bandeja ao fechar a janela — nesse caso o processo continua vivo e o
  caminho de volta é o Guide (ou encerrar pela bandeja).
- **Sessões** registradas em `~/.local/share/lutris-deck/sessions.jsonl` (nunca
  no banco do Lutris).
- **Diagnóstico** em Sistema: versão, binário, caminhos, Flatpak, banco,
  controle e última sessão.
- **Estados de erro**: Lutris ausente, `pga.db` ausente/bloqueado, jogo não
  instalado, falha ao gerar script, jogo que sai com código diferente de zero.
- **Tela do jogo** (X/Context na Biblioteca ou “Detalhes” no destaque): hero, capa,
  runner, tempo do Lutris + tempo das sessões do Deck, última sessão, Jogar,
  Trocar capa, Abrir no Lutris, **Configurar** e Desinstalar no Lutris.
- **Busca com teclado virtual** (Y na Biblioteca ou botão Buscar): D-pad navega,
  A digita, X apaga, Y espaço, B fecha; aceita acentos e teclado físico. Os
  resultados filtram ao vivo.
- **Filtros** por instalado/favorito, runner e serviço, com ordenação e
  preferências persistidas em `localStorage`.
- **Trocar capa** com seletor de arquivo, conversão para JPEG 800x1067
  (ImageMagick quando disponível), backup da capa anterior e cache-busting por
  versão.
- **Capas do IGDB** com Client ID/Secret da Twitch salvos em `0600`, token
  cacheado e backup da capa anterior. No painel **Sobre**, clicar numa imagem
  baixa a arte escolhida como banner do palco (backup do banner anterior).
- **Tempo jogado** mostra o valor do Lutris e o total das sessões lançadas pelo
  Deck (`sessions.jsonl`).
- **Runners** (Marco 4): versões de Wine/Proton do lutris.net com tamanho, uso
  por jogo, download com progresso/cancelamento, verificação e remoção para a
  lixeira. Runners não-Wine continuam delegados ao Lutris.
- **Tema claro/escuro** (Marco 5): “papel quente” no claro, persistido nos
  ajustes do Deck (schema v2, migra v1) e aplicado antes do primeiro paint útil.
- **Sons de navegação** opcionais (Marco 5): foco, confirmar, voltar e erro,
  desligados por padrão, com botão de teste.
- **Performance** (Marco 5): Home limitada a 24 por fileira com “Ver todos”,
  cache de capas LRU por 48 MB/240 entradas e boot sem esperar a lista inteira.

## Configuração (Marco 3)

### Ajustes

- **Sistema** (`system.yml`): opções globais do Lutris herdadas por todos os
  jogos. O catálogo real é extraído do Lutris (39 opções), com rótulos em
  pt-BR, valor efetivo, origem e ajuda.
- **Runners** (`runners/<runner>.yml`): opções do runner selecionado e as
  opções de jogo daquele runner, com os padrões por runner (por exemplo,
  `disable_runtime` é diferente em Wine e PCSX2). Os chips listam os runners
  instalados.
- **Deck**: mapeamento dos botões do controle (com troca automática quando o
  botão já está em uso; o Guide é fixo) e comportamento (confirmar antes de
  desinstalar, reduzir movimento). Salva na hora, sem botão de confirmar.
- **Configurar no jogo** (na tela do jogo): a mesma UI filtrada para o arquivo
  do jogo. Editar uma opção de jogo, uma do runner e uma de sistema grava
  **somente** `games/<config>.yml`; `system.yml` e `runners/<runner>.yml` são
  lidos como camadas e nunca reescritos.

### Diff, histórico e YAML bruto

- O rascunho mostra quantas alterações existem e o botão **Revisar e salvar**
  abre o diff (valor anterior → novo) antes de gravar.
- Toda gravação cria um backup e uma entrada no journal. O toast oferece
  **Desfazer** e o **Histórico** (Y) lista as gravações por arquivo, com o
  botão de desfazer a última. O undo restaura os bytes exatos do estado
  anterior.
- **YAML bruto** abre o arquivo inteiro para chaves que o catálogo não conhece.
  O hash do arquivo é conferido antes de salvar; se mudou por fora, o Deck
  recusa com `config_stale` e oferece recarregar.

> ⚠️ **Atenção:** feche o Lutris para editar. Com ele aberto, o Deck mostra o
> banner de bloqueio, desabilita o Salvar e o backend recusa a gravação com
> `lutris_running_config`.
>
> ⚠️ **Atenção:** o Lutris reescreve os YAMLs ao salvar as próprias opções;
> comentários e formatação manual não sobrevivem. O Deck também normaliza o
> YAML no caminho estruturado — use o YAML bruto quando precisar do texto
> exato.
>
> ⚠️ **Atenção:** o `pga.db` é aberto somente para leitura na navegação. O
> Deck só escreve no banco em **Adicionar local**, **Importar ROMs**,
> **Adicionar ROM manualmente** e **Sincronizar tempo do Deck**, sempre com o
> Lutris fechado, backup e rollback.

### Caminhos da configuração

| O quê | Caminho |
|---|---|
| Journal de escritas | `~/.local/share/lutris-deck/config-journal.jsonl` (0600) |
| Backups antes de gravar | `~/.local/share/lutris-deck/backups/config/` (0600) |
| Ajustes do Deck | `~/.config/lutris-deck/settings.json` (0600) |
| Cache do catálogo | `~/.cache/lutris-deck/lutris-schema.json` |

### Controles em Ajustes

| Ação | Controle | Teclado |
|---|---|---|
| Confirmar / editar | A / Cross | Enter |
| Voltar / descartar | B / Circle | Esc |
| Remover override | X / Square | X |
| Histórico / secundário | Y / Triangle | Y |
| Aba anterior / próxima | LB / RB | Q / E |
| Rolar a página | LT / RT | Page Up / Page Down |
| Abrir/fechar o Deck com jogo rodando | Segurar Guide (~1,2 s) | — |

O Guide fica fixo e não pode ser remapeado. O mapeamento vale na hora, sem
reiniciar; o mapeamento por família (Xbox/PlayStation/Switch) continua
automático.

## Adicionar jogos (Marco 4)

Na **Biblioteca → Adicionar**:

| Fluxo | O que faz |
|---|---|
| Procurar no site do Lutris | Busca a API pública e abre `lutris:install/<slug>`. |
| Windows `.exe` | Cria um YAML temporário e abre o instalador do Lutris. |
| Script local | Executa um `.yml`/`.yaml` com `lutris -i`. |
| Importar ROMs | Calcula MD5, consulta TOSEC/No-Intro/Redump e cria o jogo. |
| Adicionar local ou ROM de emulador | Formulário nativo para executável (Wine/Linux) ou cadastro manual de uma ROM, com plataforma sugerida pela extensão e editável. |

**Fallback de ROM sem hash:** quando o MD5 não está no catálogo, a linha do
resultado ganha **Adicionar manualmente**. O formulário abre por cima da lista
(já com nome e plataforma sugeridos), usa o instalador padrão da plataforma
(`libretro`, `pcsx2`, `dolphin`, `mame` etc.) e grava a plataforma legível em
`games.platform`. A lista de resultados continua disponível para corrigir as
outras ROMs sem reescanear a pasta.

**Importante:** “Importar ROMs” e “Adicionar local ou ROM de emulador” escrevem
no `pga.db` usando os módulos do próprio Lutris. Isso só acontece com o Lutris
**fechado**, após backup em `~/.local/share/lutris-deck/backups/pga.db-*`
(`0600`); se o helper falhar, o banco é restaurado. Os outros fluxos apenas
delegam ao Lutris.

Cada ação aparece no painel **Atividade** do hub, com sucesso ou erro. Para
acompanhar um instalador em andamento, use **Abrir log do Lutris**.

## Runners (Marco 4)

Em **Sistema → Lutris → Gerenciar runners**:

| Ação | O que faz |
|---|---|
| Listar | Versões do `lutris.net/api/runners/wine` + pastas locais, tamanho em disco e jogos que usam cada uma. |
| Instalar | Confere espaço, baixa o `.tar.xz` com progresso e cancelamento, extrai e publica a pasta de forma atômica. |
| Remover | Exige Lutris fechado, manda a pasta para a lixeira XDG e nunca apaga em definitivo. |
| Emuladores | PCSX2, PPSSPP, RPCS3 e ShadPS4 aparecem com **Configurar**, que abre o editor de runner do Deck, e **Abrir no Lutris** para instalar/atualizar. |
| PCSX2 · Configurações | Aba **Essencial** com upscaling 1x–6x e aba **Avançado** com **todas as chaves** do `PCSX2.ini` (505 no 2.6.2), busca e edição. Backup `0600`, escrita atômica e rollback; exige o PCSX2 fechado. Também aparece na aba **PCSX2** ao configurar um jogo. |

A verificação aceita os três layouts reais do Wine/Proton (`bin/wine`,
`dist/bin/wine` e `files/bin/wine`). O lutris.net não publica checksum: o Deck
verifica a integridade da extração e a presença de um Wine executável, e não
promete mais do que isso. Instalação e remoção exigem o Lutris fechado.

O resultado da última instalação/remoção fica guardado: se você sair da tela
durante o download, o Deck mostra o desfecho ao voltar — inclusive falhas e
cancelamentos.

## Gênero e filtro (Marco 7.1)

A Biblioteca ganha o filtro **Gênero**. O `pga.db` não guarda gênero, então o
Deck consulta `https://lutris.net/api/games/<slug>` e mantém um cache local em
`~/.cache/lutris-deck/genres.json` (`0600`, escrita atômica):

| Situação | Comportamento |
|---|---|
| Jogo com gênero | Entra no filtro e mostra os gêneros na tela do jogo. |
| Jogo sem detalhe no lutris.net | Fica como “sem fonte” e não entra no filtro. |
| Ainda não consultado | Aparece como “pendente”; o painel **Filtros** oferece **Atualizar** e **Só instalados**. |

O enriquecimento é **manual e opt-in**, uma requisição a cada ~300 ms, com
progresso e cancelamento. O cache de sucesso vale 7 dias e o de “não
encontrado” vale 1 dia; um cache vencido continua visível até você atualizar.
**Atualizar** força a re-busca. Nenhuma escrita é feita no `pga.db`. Os nomes
de gênero são exibidos como o Lutris devolve (canônico em inglês).

## Tempo jogado (Marco 7.2)

O Deck registra no journal `~/.local/share/lutris-deck/sessions.jsonl` cada
sessão que lançou. Em **Ajustes → Deck → Tempo jogado → Ver prévia** você vê,
por jogo, quanto o Lutris já tem, quanto está pendente e como ficaria depois.
**Sincronizar** é sempre manual e:

| Etapa | O que acontece |
|---|---|
| Prévia | Soma por jogo; sessões já sincronizadas não entram de novo. |
| Confirmação | Recusa com Lutris aberto, jogo rodando ou banco em WAL. |
| Backup | `VACUUM INTO` em `~/.local/share/lutris-deck/backups/pga.db-*` (`0600`). |
| Escrita | `games.playtime += duração / 3.600.000` (horas) e `lastplayed`; o ledger e o `pga.db` ficam na **mesma transação**. |
| Falha | Rollback e restauração do backup; nada fica pela metade. |
| Idempotência | Cada sessão tem um hash em `playtime-sync.db`; o segundo sync não soma de novo. |

Sessões de jogos removidos do Lutris são ignoradas com contagem e não bloqueiam
as demais. O `Game.playtimeSeconds` agora converte corretamente **horas →
segundos** para a UI. Um `flock` único serializa add local, add ROM, importação
e sync.

## Idioma (Marcos 7.3 e 7.4)

Em **Ajustes → Deck → Aparência e som → Idioma** você alterna entre
**Português (Brasil)** (padrão) e **English (US)**. A escolha vai para o
`settings.json` (schema v3), sobrevive ao reinício e vale na hora.

A base é um dicionário tipado: `ptBR` é a fonte de `MessageKey` e `enUS` precisa
cobrir todas as chaves, senão o build quebra. `formatPlaytime`,
`formatLastPlayed`, `errorText` e os labels de controle também seguem o idioma.
A tradução cobre **shell, Home, Biblioteca, Jogo, busca, painéis, Ajustes do
Deck, editor de configuração, Adicionar, Runners e Sistema**. O gate
`pnpm check:i18n` roda no CI e falha se sobrar texto de UI em português fora do
dicionário. Nomes de jogos, gêneros e runners vindos do Lutris não são
traduzidos.

## Tema, sons e performance (Marco 5)

Em **Ajustes → Deck → Aparência e som**:

| Ajuste | O que faz |
|---|---|
| Tema | Escuro (padrão) ou claro “papel quente”; salva na hora e persiste. |
| Sons de navegação | Foco, confirmar, voltar e erro; desligado por padrão, com “Testar som”. |

O tema claro cobre Home, Biblioteca, Jogo, Ajustes, Adicionar, Runners,
Sistema, busca, teclado virtual, modais, toasts e foco. A arte de fallback
(gradientes/monogramas de capa ausente) continua escura nos dois temas, de
propósito, como um pôster.

**Performance medida (2026-12-06):**

| Cenário | Medição |
|---|---|
| Preview com `?bench=1000` | FCP ~440 ms; Home → Biblioteca 28 ms; filtro 18 ms |
| Preview com `?bench=5000` | FCP ~428 ms; Home → Biblioteca 28 ms; filtro 35 ms |
| Backend `Library::games()` | 27 ms (1000) / 135 ms (5000) |

Reproduza com `python3 scripts/bench_fixture.py --count 1000 --out /tmp/lutris-deck-bench`
e `LUTRIS_DECK_DATA_DIR`/`LUTRIS_DECK_CONFIG_DIR` apontando para a fixture no
app nativo; no preview, abra `http://localhost:1420/?bench=1000` (ou `5000`).
O preview mede layout/filtro/rolagem; capas reais e áudio controller-only
precisam ser validados na janela nativa.

## O que ainda não existe (honesto)

- **Flatpak** (decidido fora do Marco 5; AppImage/DEB/RPM já existem).
- **Modo sessão no login manager**.
- Atalho global “segurar Guide” no Wayland. Exige portal GlobalShortcuts ou
  regra udev/`input`.
- Instaladores interativos: o Deck entrega a janela ao Lutris e retoma depois.
- **Lançar com o Lutris aberto.** O `lutris -b` é encaminhado para a instância
  já aberta (GApplication) e o script vai para o CWD dela. O Deck exige o
  Lutris fechado para o lançamento supervisionado; com ele aberto, avisa e
  oferece “Abrir no Lutris”. O caminho `lutris:rungameid` + monitoramento fica
  para um próximo marco.
- **Fallback para controles sem Guide exposto ao evdev.** Hoje o caminho de
  volta com jogo rodando é segurar Guide (ou encerrar o launcher pela bandeja).
  Se o seu controle não entrega o botão Guide ao `/dev/input`, me avise: a
  alternativa é minimizar o Deck em vez de escondê-lo, ou um atalho global.
- **Trocar capa com o Lutris aberto.** O arquivo é escrito de forma atômica
  com backup e o Deck nunca escreve no `pga.db`; se o Lutris estiver aberto,
  reinicie-o para ver a nova arte.
- **Desinstalar de verdade.** O botão abre o Lutris; o Deck não apaga arquivos
  de jogo.

---

## Requisitos

- Linux com Lutris **0.5.22+** (nativo ou Flatpak).
- Node 22+, pnpm 10+.
- Rust 1.85+.
- Fedora: `webkit2gtk4.1-devel`, `gtk3-devel`, `libsoup3-devel`,
  `javascriptcoregtk4.1-devel`, `openssl-devel`, `librsvg2-devel`,
  `systemd-devel` (libudev), `sqlite-devel`.
- Para empacotar: `flatpak-builder` (Flatpak) e as ferramentas que o Tauri baixa
  para AppImage.

## Rodar

```bash
cd ~/projects/lutris-deck
pnpm install

# App nativo (Tauri + Vite)
pnpm tauri dev

# Só a UI no navegador, com dados sintéticos marcados “Demonstração”
pnpm dev
```

O app nativo usa a biblioteca real. O modo navegador só serve para iterar a UI:
`isDemo` é verdadeiro quando não há Tauri e a tela mostra o selo **Demonstração**.

### Capas do IGDB

O IGDB usa OAuth da Twitch. Crie um app em `dev.twitch.tv/console/apps` e
informe Client ID/Secret em **Sistema → IGDB**. O Deck salva em
`~/.config/lutris-deck/igdb.json` (0600), cacheia o token em
`~/.cache/lutris-deck/igdb-token.json` (0600) e também aceita
`IGDB_CLIENT_ID`/`IGDB_CLIENT_SECRET` no ambiente. Na tela do jogo, **Baixar
capa do IGDB** busca pelo nome/ano, baixa a arte, converte para JPEG 800x1067 e
guarda a capa anterior em backup. A troca grava o arquivo de forma atômica; se o
Lutris estiver aberto, reinicie-o para ele ver a nova capa.

Para o **lançamento supervisionado**, feche o Lutris. Se ele estiver aberto, o
Deck explica e oferece “Abrir no Lutris” (o `lutris -b` seria encaminhado para a
instância aberta, que escreve o script no CWD dela). O Deck nunca escreve no
`pga.db`.

### Variáveis úteis

| Variável | Efeito |
|---|---|
| `LUTRIS_DECK_DATA_DIR` | Força o diretório de dados (útil para fixtures) |
| `LUTRIS_DECK_CONFIG_DIR` | Força o diretório de config |
| `LUTRIS_DECK_LUTRIS_BIN` | Força o binário do Lutris |
| `LUTRIS_DECK_FULLSCREEN=0` | Abre em janela (debug já abre assim) |
| `LUTRIS_DECK_FULLSCREEN=1` | Força tela cheia |

## Controles

| Ação | Controle | Teclado |
|---|---|---|
| Navegar | D-pad / analógico esquerdo | Setas |
| Confirmar / abrir | A / Cross | Enter |
| Voltar / fechar | B / Circle | Esc |
| Detalhes | X / Square | X |
| Buscar (Biblioteca) | Y / Triangle | / |
| Jogar / abrir Detalhes (Biblioteca) | A / Cross | Enter |
| Abas (Início/Biblioteca/Sistema) | LB / RB | Q / E |
| Página | LT / RT | Page Up / Page Down |
| Sistema | Start | F10 |
| Abrir/fechar o Deck com jogo rodando | Segurar Guide (~1,2 s) | — |
| Alternar foco | — | Tab |

> Com um jogo em execução, o Deck **não navega** pelo controle (para não roubar
> input). Segure **Guide** por ~1,2 s para alternar o Deck; o banner oferece
> “Voltar ao jogo” e “Encerrar”. Teclado e mouse continuam funcionando.

O mapeamento por família é automático. O controle é lido no backend, então a
UI não depende da Gamepad API do WebKitGTK.

> **Se o controle não aparecer:** ele precisa ser legível em `/dev/input`. Em
> Fedora, o logind normalmente libera o device via ACL para a sessão. Se não,
> adicione o usuário ao grupo `input` e faça logout/login:
> `sudo usermod -aG input $USER`.

## Testes

```bash
# Adaptador: banco fixture, YAML, herança, backup atômico, exit code real
cargo test --manifest-path crates/lutris-core/Cargo.toml

# Backend Tauri: ajustes do Deck, remap, permissões 0600
cargo test --manifest-path src-tauri/Cargo.toml

# UI: TypeScript + build de produção
pnpm build
```

Hoje são **126 testes** no `lutris-core` (1 ignorado de rede) e **11 no
`src-tauri`**. Os testes do adaptador cobrem:

- leitura de biblioteca com capas, favoritos e flags;
- herança `system.yml` → `runners/<runner>.yml` → `games/<config>.yml`;
- merge profundo de YAML;
- escrita atômica com backup e restauração;
- **um arquivo por gravação**: o fluxo de jogo só altera `games/<config>.yml`;
- diff, journal `0600`, undo com bytes exatos e rollback se o journal falhar;
- remoção de override e valor herdado;
- recusa com `lutris_running_config`, `config_stale` e alvos fora das raízes;
- script falso com saída `7` (o supervisor reporta o código real);
- journal de sessões em JSONL;
- fallback de `CONFIG_DIR` para `DATA_DIR` (igual ao Lutris);
- o processo do jogo **não herda segredos** do shell (allowlist de ambiente);
- soma de sessões por jogo no journal;
- troca de capa com backup e validação de formato;
- coerção de colunas numéricas gravadas como TEXT pelo Lutris;
- normalização de URL e escape de busca do IGDB.

## Arquitetura

```
┌──────────────────────── UI (React + TS) ─────────────────────────┐
│ Home · Biblioteca · Sistema · painel · overlay · teclado virtual │
│ Focus Engine (DOM + prateleira virtualizada) · glifos · temas    │
└───────────────▲──────────────────────────────┬───────────────────┘
                │ Tauri IPC (commands/events)  │
┌───────────────┴──────────────────────────────▼───────────────────┐
│                    lutris-core (crate Rust)                      │
│ paths · sqlite(ro) · yaml+backup+atômico · herança · processo    │
│ schema.py (catálogo) · settings (origem/diff/journal/undo)      │
│ runner mgr nativo · lutris.net (download/extract/trash)         │
└───────▲────────────────────▲──────────────────────▲──────────────┘
        │                    │                      │
   pga.db (RO)      games/*.yml, system.yml     lutris CLI / jogo
```

### Por que Tauri + Rust + gilrs

- A UI web dá o nível de acabamento e animação que um launcher 10-foot pede.
- O WebKitGTK **não** expõe a Gamepad API de forma confiável no Linux; por isso
  o controle é lido no Rust com `gilrs` e a UI recebe eventos normalizados.
- SQLite, YAML, processos, backups e journal ficam em um crate isolado
  (`crates/lutris-core`), testável sem Tauri.
- O binário final é leve e o AppImage/deb/rpm são o caminho natural.

### Lançamento sem o cliente GTK

`lutris -b <id>` gera um bash autocontido (`<slug>.sh`) no diretório atual. O
Deck:

1. gera o script em `~/.cache/lutris-deck/launch/<id>-<ts>/`;
2. esconde a janela e marca o controle como pausado;
3. executa `bash <script>` em um process group próprio, com log em
   `~/.cache/lutris-deck/logs/`;
4. espera o processo real terminar;
5. volta, reativa o `gilrs`, registra a sessão e mostra o resultado.

Isso evita manter o Lutris GTK aberto durante o jogo e dá um código de saída
confiável para detectar crash.

## Segurança e dados

- `pga.db` é aberto com `SQLITE_OPEN_READ_ONLY` e `PRAGMA query_only=ON` na
  navegação. As únicas escritas são adicionar jogo/ROM e o sync **manual** de
  playtime; todas exigem Lutris fechado, backup, lock e rollback.
- O escritor de YAML (`atomic_write_with_backup`) valida o YAML antes de tocar
  no original, copia o backup, grava em arquivo temporário no mesmo diretório,
  faz `fsync` e `rename` atômico.
- Configuração: uma gravação altera **um** arquivo, com backup em
  `~/.local/share/lutris-deck/backups/config/` (0600) e entrada em
  `~/.local/share/lutris-deck/config-journal.jsonl` (0600). O undo restaura os
  bytes exatos do backup.
- Ajustes do Deck ficam em `~/.config/lutris-deck/settings.json` (0600).
- Sessões ficam fora do Lutris, em `~/.local/share/lutris-deck/sessions.jsonl`.
- **Ambiente mínimo:** todo processo iniciado pelo Deck (jogo, CLI do Lutris e
  o `python3` do catálogo) recebe apenas a allowlist de sessão em
  `crates/lutris-core/src/env.rs`. O log do `umu` não herda chaves de API do
  shell; há teste de regressão. Logs de jogo e o journal são criados com
  permissão `0600`.
- O primeiro teste real expôs variáveis do shell no log do `umu`; o log foi
  redigido, o spawn foi corrigido e o teste de vazamento foi adicionado.

## Empacotar

```bash
pnpm tauri build
```

Alvos configurados: **AppImage**, **deb** e **rpm**.

- AppImage: o Tauri baixa `linuxdeploy`/`AppRun` na primeira vez.
- Flatpak: instale `flatpak-builder` e use um manifesto próprio; o app já
  detecta dados em `~/.var/app/net.lutris.Lutris/`.
- O binário de debug fica em `src-tauri/target/debug/lutris-deck`; o release em
  `src-tauri/target/release/lutris-deck`.

## Estrutura

```
lutris-deck/
├── crates/lutris-core/      # adaptador isolado + testes
│   ├── src/{paths,db,cli,config,settings,schema,env,launch,model,error,runners}.rs
│   ├── src/schema.py        # catálogo de opções do Lutris (JSON)
│   └── tests/{adapter,settings,schema,runners}.rs
├── src/                     # React + TS
│   ├── components/          # TopBar, Hero, Shelf, Stage, painel...
│   ├── components/settings/ # ConfigPane, OptionRow, RawEditor, History...
│   ├── screens/             # Library, AddGames, Runners, Settings, System
│   ├── lib/                 # api, focus, gamepad, sounds, demo, visual
│   └── styles/              # tokens, base, app
├── public/sounds/           # WAVs de navegação (gerados por scripts/)
├── scripts/                 # generate_sounds.py, bench_fixture.py
├── src-tauri/               # comandos Tauri + gilrs + supervisão
│   ├── src/{lib,gamepad,deck_settings}.rs
│   └── tauri.conf.json
├── docs/DESIGN.md
├── docs/PLAN.md
└── README.md
```

## Próximos marcos

4. ~~Instalação pela API do lutris.net + gerenciador de runners/versões de Wine~~
   — adicionar jogos na 0.2.0; runners na 0.3.0.
5. ~~Polimento: tema claro/escuro, sons, performance 1000+ e AppImage/DEB/RPM~~
   — 0.4.0. Flatpak, gênero, i18n, modo sessão e Guide no Wayland ficaram fora.
6. ~~Marco 7.1: filtro por gênero com cache do lutris.net~~ — 0.6.0.
7. ~~Marco 7.2: sincronizar playtime com ledger, backup e rollback~~ — 0.7.0.
8. ~~Marco 7.3: base i18n pt-BR/inglês + telas principais~~ — 0.8.0.
9. ~~Marco 7.4: i18n do editor de configuração, Adicionar, Runners e Sistema~~ — 0.9.0.
10. Próximos passos: Flatpak/Flathub e modo sessão. Roteiro completo em
    `docs/superpowers/specs/2026-12-06-marco-7-biblioteca-dados-i18n-design.md`.
