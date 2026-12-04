# Lutris Deck

Uma casca 10-foot para o Lutris: biblioteca, lançamento e diagnóstico em uma
interface feita para sofá e controle. O **Lutris continua sendo o motor**; este
app é só a camada visual e de controle.

**Estado:** Marcos 1 e 2 funcionais. O app lê a biblioteca real, navega por
controle (ou teclado), lança o jogo pelo script autocontido do Lutris, volta
quando o processo termina e oferece tela do jogo, busca com teclado virtual,
filtros e troca de capa.

---

## O que já funciona (Marcos 1 e 2)

- **Leitura da biblioteca real** em `pga.db`, sempre em modo somente leitura.
- **Detecção de caminhos** espelhando o Lutris 0.5.22:
  `XDG_CONFIG_HOME/lutris` e, se não existir, `DATA_DIR` — mais Flatpak
  (`~/.var/app/net.lutris.Lutris/...`).
- **Home** com destaque, “Continuar jogando”, “Instalados”, “Favoritos” e
  “Recentes”.
- **Biblioteca** em grid virtualizado, filtros (Todos/Instalados/Favoritos),
  ordenação (A–Z/Recentes/Mais jogados) e fundo dinâmico com a arte do jogo em
  foco.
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
- **Tela do jogo** (A na Biblioteca ou “Detalhes” no destaque): hero, capa,
  runner, tempo do Lutris + tempo das sessões do Deck, última sessão, Jogar,
  Trocar capa, Abrir no Lutris, Configurar (aviso do Marco 3) e Desinstalar no
  Lutris.
- **Busca com teclado virtual** (Y na Biblioteca ou botão Buscar): D-pad navega,
  A digita, X apaga, Y espaço, B fecha; aceita acentos e teclado físico. Os
  resultados filtram ao vivo.
- **Filtros** por instalado/favorito, runner e serviço, com ordenação e
  preferências persistidas em `localStorage`.
- **Trocar capa** com seletor de arquivo, conversão para JPEG 800x1067
  (ImageMagick quando disponível), backup da capa anterior e cache-busting por
  versão.
- **Capas do IGDB** com Client ID/Secret da Twitch salvos em `0600`, token
  cacheado e backup da capa anterior.
- **Tempo jogado** mostra o valor do Lutris e o total das sessões lançadas pelo
  Deck (`sessions.jsonl`).

## O que ainda não existe (honesto)

- Instalação pela API do lutris.net e gerenciador de runners (Marco 4).
- Configurações do app, globais, por runner e por jogo (Marco 3).
- Sincronizar o tempo jogado de volta no `pga.db`. O Deck **não escreve** no
  banco; mostra o tempo que o Lutris já tem + o journal de sessões do Deck.
- Atalho global “segurar Guide” no Wayland. Exige portal GlobalShortcuts ou
  regra udev/`input`; fica para o Marco 5.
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
- **Filtro por gênero.** O `pga.db` não expõe gênero; virá da API do Lutris no
  Marco 4.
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
| Abrir a tela do jogo (Biblioteca) | A / Cross | Enter |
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

# UI: TypeScript + build de produção
pnpm build
```

Os testes do adaptador cobrem:

- leitura de biblioteca com capas, favoritos e flags;
- herança `system.yml` → `runners/<runner>.yml` → `games/<config>.yml`;
- merge profundo de YAML;
- escrita atômica com backup e restauração;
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
│ Focus Engine (DOM + grid virtualizado) · glifos · temas          │
└───────────────▲──────────────────────────────┬───────────────────┘
                │ Tauri IPC (commands/events)  │
┌───────────────┴──────────────────────────────▼───────────────────┐
│                    lutris-core (crate Rust)                      │
│ paths · sqlite(ro) · yaml+backup+atômico · herança · processo    │
│ runner mgr (Marco 4) · lutris.net (Marco 4) · journal/undo       │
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

- `pga.db` é aberto com `SQLITE_OPEN_READ_ONLY` e `PRAGMA query_only=ON`.
- Nenhuma escrita no banco do Lutris.
- O escritor de YAML (`atomic_write_with_backup`) já existe e é testado:
  valida o YAML antes de tocar no original, copia o backup, grava em arquivo
  temporário no mesmo diretório, faz `fsync` e `rename` atômico.
- Sessões ficam fora do Lutris, em `~/.local/share/lutris-deck/sessions.jsonl`.
- Backups de configs futuras irão para `~/.local/share/lutris-deck/backups/`.
- **Ambiente mínimo:** todo processo iniciado pelo Deck (jogo e CLI do Lutris)
  recebe apenas a allowlist de sessão em `crates/lutris-core/src/env.rs`. O log
  do `umu` não herda chaves de API do shell; há teste de regressão. Logs de jogo
  e o journal são criados com permissão `0600`.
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
│   ├── src/{paths,db,cli,config,covers,env,launch,model,error}.rs
│   └── tests/adapter.rs
├── src/                     # React + TS
│   ├── components/          # TopBar, Hero, Grid, painel, overlay...
│   ├── screens/             # Library, System
│   ├── lib/                 # api, focus, gamepad, format, demo
│   └── styles/              # tokens, base, app
├── src-tauri/               # comandos Tauri + gilrs + supervisão
│   ├── src/{lib,gamepad}.rs
│   └── tauri.conf.json
├── docs/DESIGN.md
├── docs/PLAN.md
└── README.md
```

## Próximos marcos

3. Configurações do app, globais, por runner e por jogo, com backup e undo.
4. Instalação pela API do lutris.net + gerenciador de runners/versões de Wine.
5. Polimento: sons, temas, modo sessão no login manager, atalho Guide (se o
   ambiente permitir), pré-visualização de capa e filtro por gênero.
