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

## Marco 3 — configurações

- [ ] Ajustes do app (tema, sons, idioma, mapeamento de controle).
- [ ] Globais do Lutris (`system.yml`).
- [ ] Por runner (`runners/<runner>.yml`).
- [ ] Por jogo (`games/<config>.yml`).
- [ ] UI de valor efetivo + origem (sistema → runner → jogo).
- [ ] Backup antes de cada escrita, diff, undo e journal.
- [ ] Bloqueio quando o Lutris está aberto; nunca escrever no `pga.db`.
- [ ] Cobertura: Wine/Proton, DXVK/VKD3D, esync/fsync, prefixo, GameMode,
      MangoHud, Gamescope, resolução, FPS, env vars, argumentos, pré/pós.
- [ ] Decidir sincronização de playtime no `pga.db` (com backup e undo) ou
      manter apenas o journal do Deck.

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
