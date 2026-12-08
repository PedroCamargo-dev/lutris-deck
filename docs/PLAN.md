# Plano — Lutris Deck

## Marco 1 — biblioteca, grid, lançamento (concluído)

- [x] Inspecionar ambiente real (Fedora 45, Wayland, Lutris 0.5.22 nativo,
      configs em `~/.local/share/lutris`).
- [x] Scaffold Tauri 2 + React + TypeScript + Rust.
- [x] `lutris-core`: descoberta de paths com fallback de `CONFIG_DIR`.
- [x] `lutris-core`: leitura de `pga.db` somente leitura + capas/banners.
- [x] `lutris-core`: YAML com merge profundo + escrita atômica + backup.
- [x] `lutris-core`: geração de script (`lutris -b`) e supervisão de processo.
- [x] 16 testes: 13 do adaptador + 3 do IGDB (URL, escape, OAuth).
- [x] Tauri: comandos `get_environment`, `list_games`, `get_home`, `launch_game`,
      `stop_game`, `open_in_lutris`, `open_path`, `get_last_session`.
- [x] `gilrs` no Rust com hot-plug, repetição e famílias de controle.
- [x] UI: Home, Biblioteca com grid virtualizado, filtros, ordenação,
      fundo dinâmico, painel de detalhes, overlay de lançamento, toasts.
- [x] UI: barra de dicas com glifos, skip link, foco visível, reduced motion.
- [x] UI: modo demonstração no navegador com selo explícito.
- [x] Build de produção (`pnpm build`) e binário Tauri (`cargo build`).
- [x] App nativo rodando lendo a biblioteca real.
- [x] Lançamento real validado: *Ubisoft Connect* rodou 18 s e saiu com código 0.
- [x] Guarda de Lutris aberto: mensagem clara + “Abrir no Lutris”.
- [x] Ambiente mínimo para jogo/CLI (allowlist) + teste de regressão.
- [x] Logs de jogo e journal com permissão `0600`; log do primeiro teste redigido.
- [x] Reteste com ambiente blindado: `umu` + GE-Proton + fsync, 10 s, 0 segredos.
- [x] Guide (segurar ~1,2 s) reabre/fecha o Deck com jogo rodando.
- [x] Banner “Voltar ao jogo / Encerrar”; parada intencional não vira crash.
- [x] Retorno após launcher minimizar para a bandeja (Epic) com Guide/Encerrar.
- [x] Lançamento repetido e Guide validados pelo usuário; Marco 1 fechado.
- [x] README + docs (`DESIGN.md`, `PLAN.md`).

## Marco 2 — tela do jogo, busca, capas, tempo (concluído no código; falta validação física)

- [x] Tela do jogo em tela cheia: hero, tempo, última sessão, runner.
- [x] Busca com teclado virtual navegável por controle, com acentos e teclado
      físico.
- [x] Filtros por runner/serviço, ordenação persistida em `localStorage`.
      Gênero não existe no `pga.db`; fica para a API do Lutris (Marco 4).
- [x] Trocar capa com backup, conversão JPEG e cache-busting por versão.
      Pré-visualização antes de salvar fica para o polimento.
- [x] Desinstalar como handoff explícito para o Lutris (o Deck não apaga
      arquivos de jogo).
- [x] Tempo jogado: valor do Lutris + total das sessões do Deck.
- [x] Capas do IGDB: credenciais Twitch em Sistema (0600), token cacheado,
      busca por nome/ano, download e backup da capa anterior.
- [x] 16 testes (13 adaptador + 3 IGDB).
- [x] Build de produção e app nativo rodando.
- [ ] Validar no controle físico a tela do jogo, a busca e os filtros.
- [ ] Testar a troca de capa real com o Lutris fechado e conferir o backup.
- [x] Passe de acabamento: monograma para capa ausente, foco preso em
      busca/painel, alvos de 44px em 390, filtros em scroll horizontal e
      rótulos de ação.
- [x] Retratos em 390/768/1024/1440 sem overflow; console limpo. O checker de
      landing não modela o shell do app (main > section/.wrap), então usei o
      `shoot.mjs` + checklist manual adaptado.

## Marco 3 — configurações (concluído em 2026-12-04)

- [x] Ajustes do app: mapeamento de controle (com troca automática entre
      ações) e comportamento (confirmar antes de desinstalar, reduzir
      movimento). Tema claro, i18n e sons ficam para o Marco 5.
- [x] Globais do Lutris (`system.yml`) com o catálogo real: 39 opções de
      sistema, rótulos em pt-BR, valor efetivo e origem.
- [x] Por runner (`runners/<runner>.yml`): 28 opções do Wine + 6 de jogo,
      com default por runner (ex.: `disable_runtime` difere entre wine e
      PCSX2).
- [x] Por jogo (`games/<config>.yml`): edita uma opção de jogo, uma do runner
      e uma de sistema no **mesmo** arquivo, sem tocar em `system.yml` nem em
      `runners/<runner>.yml`.
- [x] UI de valor efetivo + origem (Jogo → Runner → Sistema → Padrão → Não
      definido), selo `override` e remoção de override pelo X.
- [x] Backup antes de cada escrita, diff antes de salvar, undo pelo journal e
      histórico por arquivo.
- [x] Bloqueio com o Lutris aberto (banner, Salvar desabilitado e backend
      recusando com `lutris_running_config`); arquivo alterado por fora vira
      `config_stale` com recarregar.
- [x] Cobertura de config: Wine/Proton, DXVK/VKD3D, esync/fsync, prefixo,
      GameMode, MangoHud, Gamescope, resolução, FPS, env vars, argumentos e
      pré/pós. O que o catálogo do Lutris não expõe abre no YAML bruto.
- [x] Playtime: decisão de **não** escrever no `pga.db`; o Deck mostra o
      valor do Lutris + o journal de sessões e nunca sincroniza de volta.
- [x] 81 testes no `lutris-core` (1 ignorado de rede) + 6 no `src-tauri`;
      build de produção; app nativo e smoke real documentados abaixo.

### Decisões do Marco 3

- **Schema dinâmico, não uma lista fixa.** `crates/lutris-core/src/schema.py`
  roda com `python3 -I`, lê `sysoptions` e os módulos de runner e devolve JSON
  (rótulos já traduzidos). Fica em cache em
  `~/.cache/lutris-deck/lutris-schema.json`; a chave inclui a versão do
  Lutris e o conjunto de runners.
- **Uma gravação = um arquivo.** Sistema, runner e jogo são alvos distintos.
  O fluxo “Configurar” de um jogo escreve apenas o YAML do jogo; as camadas
  herdadas são lidas, nunca reescritas. Há teste que prova isso por hash.
- **Journal + undo exatos.** Cada escrita gera backup e uma linha em
  `config-journal.jsonl`; o undo restaura os **bytes exatos** do backup, não
  um YAML reserializado. Se o journal não puder ser anexado, a escrita é
  revertida e o erro significa “nada mudou”.
- **Sem Vitest.** A lógica de configuração vive no crate Rust e é testada
  com `cargo test`; a UI é verificada por `tsc` + build e pelo smoke real.
  Não foi adicionado um runner de testes JavaScript só para o marco.
- **`schema.py` no core, não no `src-tauri`.** É um detalhe do adaptador do
  Lutris (como `paths.rs`/`db.rs`) e precisa rodar nos testes sem Tauri.

### Caminhos do Marco 3

| O quê | Caminho |
|---|---|
| Journal de escritas | `~/.local/share/lutris-deck/config-journal.jsonl` (0600) |
| Backups de config | `~/.local/share/lutris-deck/backups/config/` (0600) |
| Ajustes do Deck | `~/.config/lutris-deck/settings.json` (0600) |
| Cache do catálogo | `~/.cache/lutris-deck/lutris-schema.json` |
| Lock de escrita | `~/.cache/lutris-deck/config.lock` |

### Smoke real (2026-12-04; janela nativa revalidada em 2026-12-05)

Ambiente: Fedora, GNOME 51.1/Wayland, Lutris **0.5.22** nativo. O Lutris ficou
fechado. A cópia isolada foi recriada em `/tmp/lutris-deck-smoke/lutris` com
`LUTRIS_DECK_DATA_DIR` e `LUTRIS_DECK_CONFIG_DIR` apontando para ela e
`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME` em `/tmp`. O
`~/.local/share/lutris` real **não** foi escrito: `system.yml`
(`c578b518…bbbed`) e os três YAMLs de jogo mantiveram os hashes iniciais.

Comandos base (repetidos para cada janela):

```bash
export LUTRIS_DECK_DATA_DIR=/tmp/lutris-deck-smoke/lutris
export LUTRIS_DECK_CONFIG_DIR=/tmp/lutris-deck-smoke/lutris
export XDG_DATA_HOME=/tmp/lutris-deck-smoke/share
export XDG_CONFIG_HOME=/tmp/lutris-deck-smoke/config
export XDG_CACHE_HOME=/tmp/lutris-deck-smoke/cache
GDK_BACKEND=x11 LUTRIS_DECK_FULLSCREEN=0 \
  ./src-tauri/target/debug/lutris-deck
sha256sum /tmp/lutris-deck-smoke/lutris/system.yml \
  /tmp/lutris-deck-smoke/lutris/runners/wine.yml \
  /tmp/lutris-deck-smoke/lutris/games/*.yml
```

**Passou**

1. **Ajustes → Sistema** na janela nativa: 39 opções reais com rótulos em
   pt-BR, valor efetivo e origem; caminho isolado no cabeçalho.
2. **Ajustes → Runners → Wine**: 28 opções de runner e 6 de jogo; chips dos
   runners instalados (Linux, PCSX2, ppsspp, RPCS3, ShadPS4, Wine). O
   catálogo confirma `disable_runtime` padrão `false` no wine e `true` no
   PCSX2.
3. **Bool → diff → salvar**: `disable_runtime` foi para `true`, o diff mostrou
   `Desligado → Ligado`, o save criou backup em `backups/config/` e entrada
   `apply` no journal; ambos `0600`.
4. **YAML bruto (janela nativa)**: em Ajustes → Sistema → YAML bruto foi
   adicionada a chave `native_smoke_key: 1` ao `system.yml` e salva. O toast
   “YAML bruto salvo · backup e entrada no histórico criados” apareceu com
   **Desfazer**; a view recarregou. `system.yml` passou de
   `c578b5181022ea1d1f44eb1eaecba43500adba2f855ec3aca1e0f768a28bbbed` para
   `7a395f7fc525e307e2d6beaa26a912d31241dfedf5ebdfa74f26f220d0f347c9`
   (64 caracteres; confere com o `resultHash` do journal). O undo por
   **Y → Histórico → Desfazer última** devolveu exatamente
   `c578b5181022ea1d1f44eb1eaecba43500adba2f855ec3aca1e0f768a28bbbed`.
5. **Jogo → Configurar (janela nativa)**: no jogo 2 (Ubisoft Connect/Wine),
   com hashes antes de `system.yml` = `c578b518…bbbed` e
   `runners/wine.yml` = `56450e7a…e8cd3`, foram editadas uma opção de cada
   aba no mesmo rascunho:
   `game.desktop_integration`, `wine.eac` e `system.reset_desktop`. O diff
   listou as três; o save gravou **somente**
   `games/ubisoft-connect-latest-1796183092.yml` (novo hash
   `f44f9a71…87373`) com as seções `wine:` e `system:`. Os dois hashes
   registrados **não mudaram**. O undo restaurou o estado anterior
   (`b64a4e2e…d672d`).
6. **Remover override com X (janela nativa)**: o override local
   `wine.eac: false` foi removido com **X** no arquivo do jogo. O diff mostrou
   `Desligado → herdado`; após salvar, a seção `wine:` vazia foi podada e a
   linha voltou a **“Ligado herdado”** (origem Padrão), sem o X. Os hashes de
   `system.yml` e `runners/wine.yml` seguiam `c578b518…bbbed` e
   `56450e7a…e8cd3`.
7. **Lutris aberto**: com um processo de Lutris simulado, a janela nativa
   mostrou o banner “O Lutris está aberto”, desabilitou o Salvar com “Feche o
   Lutris para salvar.” e o backend recusou com `lutris_running_config` sem
   alterar o arquivo.
8. **Arquivo alterado por fora (janela nativa)**: com um rascunho aberto no
   jogo, o YAML alvo foi alterado por fora com
   `printf '# alterado por fora do Deck\n' >> …` (hash
   `b705aa06…3d06d`). Ao salvar, a janela mostrou o modal **“Arquivo
   alterado — O arquivo mudou fora do Deck. Recarregue antes de salvar.”**.
   O arquivo permaneceu com o comentário e sem a chave do rascunho (hash
   inalterado); “Recarregar” recarregou a view sem sobrescrever.
9. **Deck**: remapear “Visualizar” para o botão Sul trocou com “Confirmar”
   na hora (toast “Trocado com Confirmar”), sem reiniciar; “Reduzir
   movimento” aplica `app--reduce-motion`; o switch de confirmação de
   desinstalação está presente.
10. **CSS de valor longo**: em 390 px o `.option-value__text` (o span do
    texto, não só o botão pai) calcula `white-space: normal`,
    `overflow-wrap: anywhere` e `text-overflow: clip`; com um valor longo de
    38+ caracteres, `scrollWidth == clientWidth` (322 px) e a altura foi de
    75 px (4 linhas de 18,75 px). Em 1440 px continua `nowrap`/`ellipsis`
    (`scrollWidth 791 > clientWidth 321`, uma linha). Nenhum scroll horizontal
    em 390/1024/1440.

**Limites registrados**

- O caminho **ponteiro** do “Desfazer” do toast não foi exercitado: o toast é
  `data-focus-scope="off"` e só responde a ponteiro, e a injeção sintética de
  ponteiro neste GNOME/Wayland não moveu o cursor (XTEST e mouse `uinput`
  não chegaram à janela). O caminho de controle/teclado **Y → Histórico** foi
  verificado três vezes.
- O PCSX2 aparece como runner instalado, mas não tem jogo no `pga.db` da
  cópia; por isso não houve edição por jogo com PCSX2.
- A automação da janela nativa usou teclado virtual `uinput` e a janela foi
  movida para uma área de trabalho vazia para manter o foco; XTEST não
  entrega eventos ao XWayland nesta sessão.
- Após um save global acidental no teste, `system.yml` da **cópia isolada**
  foi restaurado a partir do arquivo real (hash `c578b518…bbbed`) antes da
  prova limpa do fluxo de jogo. O arquivo real nunca foi tocado.



## Marco 4 — adicionar jogos (concluído em 2026-12-05)

- [x] Hub **Adicionar jogos** na Biblioteca com as cinco opções do Lutris.
- [x] Busca no site do Lutris (API pública) e abertura do instalador.
- [x] Instalador Windows `.exe` via YAML temporário + `lutris -i`.
- [x] Script YAML local via `lutris -i`.
- [x] Importação de ROMs por MD5 (TOSEC/No-Intro/Redump) usando os módulos do Lutris.
- [x] Adicionar jogo local nativo (nome, runner, executável, diretório, args e prefixo Wine).
- [x] Exceção controlada de escrita no `pga.db`: somente local/ROMs, Lutris fechado,
      backup `0600`, helper Python do Lutris e restauração em erro.
- [x] Gerenciador de runners e versões de Wine/Proton: API do lutris.net, estado
      local, tamanho em disco e uso por jogo.
- [x] Detecção de espaço (5× download, piso de 2,5 GiB), download com progresso e
      cancelamento, extração `xz`/`tar` com orçamento, verificação dos três
      layouts (`bin`, `dist/bin`, `files/bin`) e remoção para a lixeira XDG no
      mesmo filesystem.
- [x] Instalação/publicação atômica (`renameat2` + fsync), erros `runner_*` e
      testes com tar sintético, symlink/hardlink, xz bomb e cross-device.
- [x] Resultado persistente ao voltar à tela e smoke real da lixeira, de um
      segundo layout (Kron4ek) e do cancelamento durante a extração.

## Marco 5 — polimento (concluído em 2026-12-06, com limites)

- [x] Sons de navegação opcionais e tema claro/escuro.
- [ ] Modo sessão no login manager (opcional; fora deste marco).
- [ ] Atalho “segurar Guide” via portal/udev (fora deste marco; depende do ambiente).
- [x] Perf: 1000+ jogos, memória, tempo de boot, cache de capas (LRU).
      Medido no preview/backend: FCP ~430 ms, filtro 18–35 ms, `games()` 27/135 ms
      (1000/5000); capas com LRU de 48 MB/240. Miniaturas em disco ficaram
      condicionais e não foram necessárias na medição; capas reais no nativo e
      áudio controller-only ficam para validação manual.
- [x] Empacotamento AppImage/deb/rpm. **Flatpak ficou fora** deste marco.
- [ ] Teste com controles Xbox/PlayStation/Switch reais (depende do hardware).
- [x] Migração dos ajustes do Deck para v2 preservando o mapeamento.

## Marco 6 — ROM manual (concluído em 2026-12-06)

- [x] Fallback **Adicionar manualmente** nas ROMs cujo hash não foi reconhecido.
- [x] Modo **ROM/Emulador** no “Adicionar local”, sem depender de MD5.
- [x] Catálogo das 44 plataformas de `DEFAULT_INSTALLERS` do Lutris 0.5.22 e
      sugestão de plataforma pela extensão do arquivo.
- [x] Cadastro manual grava a plataforma legível em `games.platform`; o fluxo
      por hash continua como antes.
- [x] Lista de resultados preservada ao corrigir várias ROMs na mesma importação.
- [x] Helper Python `rom_add.py` valida arquivo, slug e plataforma; backend faz
      backup `0600`, fsync e rollback como no fluxo local.

## Marco 7 — biblioteca, dados e i18n (em andamento)

### 7.1 — Gênero com filtro (concluído em 2026-12-06)

- [x] `Game.genres`/`genreState` (`known`/`not_found`/`missing`) em Rust e TS.
- [x] Cache persistente em `~/.cache/lutris-deck/genres.json` (`0600`,
      escrita atômica), TTL de 7 dias para sucesso e 1 dia para 404.
- [x] `fetch_genre` com timeout, User-Agent, 404 = “sem fonte” e
      429/5xx/rede sem cache.
- [x] Enriquecimento manual/opt-in, uma requisição a cada ~300 ms, cancelável,
      com `force` em **Atualizar** e opção **Só instalados**.
- [x] `Game` decorado em todos os comandos que o devolvem.
- [x] Filtro **Gênero** na Biblioteca com contagem por gênero, banner de
      pendentes e gêneros na tela do jogo.
- [x] Nenhuma escrita no `pga.db` neste subprojeto.

### 7.2 — Playtime (concluído em 2026-12-06)

- [x] `db.rs` lê `games.playtime` como **horas** e converte para segundos.
- [x] Backup via `VACUUM INTO` e restore com `integrity_check`, `rename` e
      remoção de `-wal`/`-shm`; `flock` único para todos os escritores.
- [x] Ledger `playtime-sync.db` (`0600`) anexado ao `pga.db` na mesma
      transação; idempotência por hash em `applied_sessions`.
- [x] Sync manual com prévia, confirmação, backup e rollback; recusa WAL,
      Lutris aberto e jogo rodando.
- [x] Sessões de jogos removidos viram `skipped_sessions` sem bloquear.
- [x] `SessionStats` com `syncedMs`/`pendingMs`; painel em Ajustes e detalhes
      no GamePage.

### 7.3 — i18n base (concluído em 2026-12-06; 0.8.0)

- [x] Dicionário tipado (`ptBR` → `MessageKey`, `enUS` obrigatório) e `t()`.
- [x] Settings v3 com `language` (`pt-BR` padrão), migração 1/2 → 3.
- [x] Seletor de idioma em **Deck → Aparência e som**, aplicado na hora.
- [x] `format.ts`, `errorText` e labels de controle seguem o idioma.
- [x] Shell, Home, Biblioteca, Jogo, busca, painéis, DeckPane e estados
      traduzidos.

### 7.4 — i18n restante (concluído em 2026-12-06; 0.9.0)

- [x] Editor de configuração (`ConfigPane`, diff, histórico, YAML bruto).
- [x] Adicionar jogos/ROMs, Runners e Sistema.
- [x] `scripts/check-i18n.mjs` no CI para impedir strings PT fora do dicionário.

### 7.5 — Emuladores na tela de runners (concluído em 2026-12-06; 0.10.0)

- [x] Seção **Emuladores** em **Sistema → Gerenciar runners**.
- [x] **Configurar** abre Ajustes → Runners já no runner escolhido, usando o
      editor e o schema reais (PCSX2, RPCS3, ShadPS4, Dolphin etc.).
- [x] Runner sem catálogo (ex.: PPSSPP no Lutris 0.5.22) fica desabilitado com
      aviso; instalar/atualizar continua abrindo o Lutris.

### 7.6 — Gráficos do PCSX2 (concluído em 2026-12-07; 0.11.0)

- [x] Painel **PCSX2 → Gráficos** na tela de runners e na aba PCSX2 do jogo.
- [x] Aba **Essencial** com upscaling 1x–6x em `[EmuCore/GS] upscale_multiplier`.
- [x] Aba **Avançado** com todas as seções/chaves do `PCSX2.ini`, busca e edição
      em lote.
- [x] Backup `0600`, escrita atômica, rollback e bloqueio com o PCSX2 aberto;
      demais chaves/comentários preservados.
- [x] Caminho nativo e Flatpak do `PCSX2.ini`.

### 7.7 — Biblioteca em palco + prateleira (concluído em 2026-12-07; 0.13.0)

- [x] **Prateleira horizontal virtualizada** (`LibraryShelf`) com janela de
      itens, scroll suave, setas/página e o mesmo handle de navegação do grid.
- [x] **Palco full-bleed** com arte local (`bannerPath ?? coverPath`), capa
      nítida, título/meta/chips e **Jogar** direto da prateleira.
- [x] A/Enter joga o instalado e abre Detalhes quando não instalado; X/Context
      abre Detalhes. Hint bar reflete a ação; nenhum mapeamento novo.
- [x] **Painel Sobre** com `get_igdb_details`: resumo, nota, artwork e até 3
      screenshots remotas (`t_1080p`), match por ano + similaridade ≥ 0,6,
      estados `found`/`not_found`/`unavailable` e cache 30d/7d.
- [x] Filtros (incluindo gênero/progresso) movidos para o painel **Filtros**;
      seleção preservada no `App` ao ir e voltar de Detalhes.
- [x] `Backdrop` global desligado só em `library`; palco é dono do fundo.
- [x] **Sem scroll vertical** em 1280×800 e 1920×1080; fallback sem IGDB,
      jogo não instalado, filtro vazio e reduced motion cobertos.
- [x] Gate `cargo test` (core/Tauri), `pnpm build` e `pnpm check:i18n`.
- [x] Nenhuma escrita nova no `pga.db`; imagens IGDB não vão para o disco.

### 7.8 — Arte do palco (concluído em 2026-12-07; 0.13.1)

- [x] Banner local com menos de 960px de largura não é ampliado; o palco usa a
      capa ambiente desfocada.
- [x] Imagens do IGDB no painel **Sobre** viram ações: clique baixa a arte
      escolhida e a salva como banner do Lutris (backup, JPEG 1920x1080).
- [x] Comando `fetch_igdb_banner(id, url?)`, com validação de
      `images.igdb.com`; a arte aplicada aparece na hora.
- [x] Sem download automático e sem escrita no `pga.db`.

### 7.9 — Controle e arte (concluído em 2026-12-08; 0.13.2)

- [x] **D-pad** tratado como botões e como eixos do hat; toque rápido não se
      perde (latch) e o repeat continua valendo para segurar.
- [x] Nas bordas da prateleira, esquerda/direita não jogam mais o foco para a
      toolbar; subir/descer continuam saindo para a tela.
- [x] Match do IGDB por **plataforma** (Windows/PS2/PS3/PS4/Linux), além de
      ano e similaridade, para não trocar God of War 2018 com os do PS2.
- [x] Fundos do palco usam arte larga nativa quando existe; fontes minúsculas
      caem na capa ambiente em vez de serem ampliadas.

## Regras do projeto

1. Nunca perder dados: backup + escrita atômica + undo.
2. O `pga.db` é somente leitura, exceto em **Adicionar local**, **Importar ROMs**,
   **Adicionar ROM manualmente** e **Sincronizar tempo do Deck**: essas ações
   exigem Lutris fechado, backup, helper do Lutris e rollback em erro.
3. Não fingir suporte: o que não é coberto abre no Lutris.
4. O adaptador é isolado da UI e testável com fixtures.
5. Cada marco termina rodando de verdade, não só compilando.
