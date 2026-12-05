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

### Smoke real (2026-12-04)

Ambiente: Fedora, GNOME 51.1/Wayland, Lutris **0.5.22** nativo. O Lutris ficou
fechado. Para não escrever no diretório real, a cópia isolada foi
`/tmp/lutris-deck-smoke/lutris` (com `LUTRIS_DECK_DATA_DIR`,
`LUTRIS_DECK_CONFIG_DIR` e `XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME`
apontando para `/tmp`). O `system.yml` real manteve o hash
`c578b518…bbbed` antes e depois.

**Passou**

1. **Ajustes → Sistema** na janela nativa: opções reais com rótulos em pt-BR,
   valor efetivo e origem; 39 opções; caminho isolado no cabeçalho.
2. **Ajustes → Runners → Wine**: 28 opções de runner e 6 de jogo; chips dos
   runners instalados (Linux, PCSX2, ppsspp, RPCS3, ShadPS4, Wine). O
   catálogo confirma `disable_runtime` padrão `false` no wine e `true` no
   PCSX2.
3. **Bool → diff → salvar**: `disable_runtime` foi para `true`, o diff mostrou
   `Desligado → Ligado`, o save criou backup em `backups/config/` e entrada
   `apply` no journal; ambos `0600`.
4. **Undo**: o harness do núcleo (mesma cópia real) desfez a gravação e o
   arquivo voltou aos bytes anteriores exatos. O botão do toast é apenas para
   ponteiro; pelo controle/teclado o caminho é **Y → Histórico**.
5. **YAML bruto**: chave fora do catálogo adicionada, salva, relida e desfeita
   com restauração exata pelo núcleo. O editor, o foco no textarea e a dica de
   Page Up/Down foram verificados na UI.
6. **Jogo → Configurar**: no jogo 2 (Ubisoft Connect/Wine) foram salvas uma
   opção `game`, uma `wine` e uma `system` no mesmo arquivo. Por `sha256`, só
   `games/ubisoft-connect-latest-1796183092.yml` mudou; `system.yml` e os
   demais jogos ficaram intactos; `runners/wine.yml` continuou ausente.
7. **Remover override com X**: um override de `system.gamemode` no arquivo do
   jogo foi removido e o valor herdado de `system.yml` (`true`, origem
   Sistema) voltou.
8. **Lutris aberto**: com um processo de Lutris simulado, a janela nativa
   mostrou o banner “O Lutris está aberto”, desabilitou o Salvar com “Feche o
   Lutris para salvar.” e o backend recusou com `lutris_running_config` sem
   alterar o arquivo.
9. **Arquivo alterado por fora**: o núcleo recusou com `config_stale` e o
   arquivo permaneceu como estava; a UI tem o modal de recarregar.
10. **Deck**: remapear “Visualizar” para o botão Sul trocou com “Confirmar”
    na hora (toast “Trocado com Confirmar”), sem reiniciar; “Reduzir
    movimento” aplica `app--reduce-motion`; o switch de confirmação de
    desinstalação está presente.

**Limites registrados**

- Os fluxos de jogo, YAML bruto e `config_stale` foram provados no núcleo
  contra a mesma cópia real e na UI em modo demonstração; a janela nativa foi
  usada para sistema, runner, save/backup, bloqueio e remapeamento.
- O “Desfazer” do toast não é focável (o toast é `data-focus-scope="off"`);
  o caminho de controle/teclado é Y → Histórico.
- O PCSX2 aparece como runner instalado, mas não tem jogo no `pga.db` da
  cópia; por isso não houve edição por jogo com PCSX2.
- A janela nativa exige um teclado virtual (`uinput`) para automação neste
  GNOME/Wayland; XTEST não entrega eventos ao XWayland.


## Marco 4 — instalação e runners

- [ ] Cliente da API do lutris.net (busca, jogo, installers).
- [ ] Fluxo de instalação com progresso e log.
- [ ] Instaladores interativos → janela do Lutris + retomada.
- [ ] Gerenciador de runners e versões de Wine/Proton.
- [ ] Detecção de espaço, download, verificação e remoção segura.
- [ ] “Abrir no Lutris” em cada ponto não coberto.

## Marco 5 — polimento

- [ ] Sons de navegação opcionais e tema claro/escuro.
- [ ] Modo sessão no login manager (opcional).
- [ ] Atalho “segurar Guide” via portal/udev, se o ambiente permitir.
- [ ] Perf: 1000+ jogos, memória, tempo de boot, cache de miniaturas.
- [ ] Empacotamento AppImage/deb/rpm + Flatpak.
- [ ] Teste com controles Xbox/PlayStation/Switch reais.

## Regras do projeto

1. Nunca perder dados: backup + escrita atômica + undo.
2. Nunca escrever no `pga.db` com o Lutris aberto (o Deck nunca escreve).
3. Não fingir suporte: o que não é coberto abre no Lutris.
4. O adaptador é isolado da UI e testável com fixtures.
5. Cada marco termina rodando de verdade, não só compilando.
