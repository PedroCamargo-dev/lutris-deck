# Marco 4 — Adicionar jogos: design

**Data:** 2026-12-05
**Status:** aprovado para implementação (híbrido, com exceção controlada de escrita no `pga.db`)

## Objetivo

Dar ao Lutris Deck a mesma porta de entrada do Lutris: uma tela **Adicionar jogos** com cinco fluxos.

1. Procurar instaladores no site do Lutris.
2. Instalar um jogo do Windows a partir de um instalador `.exe`.
3. Instalar de um script YAML local.
4. Importar ROMs.
5. Adicionar um jogo instalado localmente.

A tela é aberta pela Biblioteca e volta para ela.

## Decisão central

O Deck deixa de ser 100% somente leitura **apenas** em “Adicionar local” e “Importar ROMs”.
Essas duas ações chamam o Python do próprio Lutris (`lutris.database.games`,
`lutris.config.write_game_config`, `lutris.game.Game`, `lutris.scanners.tosec`),
em vez de reimplementar o schema do `pga.db`.

Antes da escrita:

- `lutris_running()` precisa ser falso; senão `lutris_running_config`.
- Copiar `pga.db` para `~/.local/share/lutris-deck/backups/pga.db-<timestamp>` com `0600` e fsync.
- O helper Python recebe os caminhos XDG do Lutris e devolve JSON no stdout.
- Se o helper falhar ou o JSON for inválido, restaurar o backup e remover os
  `games/<slug>-*.yml` criados por esta operação.
- Se o Lutris estiver aberto, a operação inteira é recusada.

Os outros três fluxos nunca escrevem no banco pelo Deck:

- **Site**: busca na API do Lutris e abre `lutris:install/<slug>`.
- **Windows `.exe`**: gera um YAML temporário e executa `lutris -i <arquivo>`.
- **Script YAML**: seletor de arquivo e `lutris -i <arquivo>`.

## Fluxos

### 1. Buscar no site

- `GET https://lutris.net/api/games?search=<texto>` (ureq).
- Resultado: nome, ano, plataformas, slug, capa opcional.
- “Instalar” abre `lutris:install/<slug>` via `LutrisCli`.
- Falha de rede → mensagem e opção “Abrir Lutris”.

### 2. Windows `.exe`

Formulário: nome, slug opcional, preset (Windows 10/11/7/XP/98), locale.
Gera um YAML no cache do Deck (`0600`) equivalente ao `AddGamesWindow`:

```yaml
name: <nome>
game_slug: <slug>
runner: wine
script:
  game: {exe: "WIN32_xXx_", prefix: "$GAMEDIR"}
  files: [{setupfile: "N/A:Selecione o instalador"}]
  installer: [{task: {name: wineexec, executable: setupfile, arch: win64}}]
```

Executa `lutris -i <yaml>`. O instalador do Lutris pede o `.exe`, o prefixo e conclui.

### 3. Script YAML

- Seletor de arquivo (`pickPath(false)`).
- Valida que o arquivo existe e tem extensão `.yml`/`.yaml`.
- Executa `lutris -i <arquivo>`.

### 4. Importar ROMs

- Seletor de pasta.
- Helper Python: percorre arquivos, calcula MD5, consulta
  `/api/tosec/games?md5=...`, escolhe o primeiro resultado, usa
  `DEFAULT_INSTALLERS[platform]`, grava o YAML com `write_game_config` e insere
  via `add_game`.
- Devolve `[{file, name, platform, id?, error?}]` para a UI.
- Respeita a mesma exceção de backup/rollback do “Adicionar local”.

### 5. Adicionar local

Formulário: nome, runner (`wine` ou `linux`), executável, diretório de trabalho,
argumentos, prefixo Wine (opcional), ano (opcional).

- Helper Python cria `Game`, `LutrisConfig(level="game")`, config ID
  `slug-<timestamp>`, grava `games/<id>.yml` e chama `game.save()`.
- Config YAML:
  - `game: {exe, args?, working_dir?}`
  - `wine: {prefix}` (só wine)
- Slug único; se já existir, erro claro.
- Devolve o `Game` completo, como `get_game`.

## UI

- Rota `add` (`Route = "add"`), aberta por **Adicionar jogo** na Biblioteca.
- `AddGamesScreen` com cabeçalho, cinco linhas e subview atual.
- Controller-first: linhas `data-focusable`, B volta, A entra, LB/RB troca de
  subview quando aplicável.
- Formulários usam `TextPrompt`/`pickPath`/`ChoiceModal` existentes.
- Resultado de ROM e busca usam lista focável.
- A tela não usa SaveBar; cada ação é imediata.
- Depois de instalar/importar/adicionar, recarrega a biblioteca ao voltar.

## Segurança e limites

- `pga.db` só é escrito com Lutris fechado, backup, helper do Lutris e rollback.
- Nunca apagar arquivos de jogo; importar ROM só referencia o caminho.
- Nenhum download de jogo/runner neste marco.
- Gerenciador de runners/versões de Wine e Flatpak ficam para o próximo marco.
- Falhas de instalação interativa são mostradas pelo Lutris; o Deck retoma ao voltar.

## Aceite

- Os cinco fluxos aparecem e são acionáveis.
- Adicionar local cria o jogo no `pga.db`, o YAML e exibe na Biblioteca.
- Importar ROMs cria jogos a partir de hashes reconhecidos.
- Backup do `pga.db` existe antes de qualquer escrita e é restaurado em erro.
- `pnpm build`, testes do core, testes do `src-tauri` e um smoke com Lutris fechado passam.
