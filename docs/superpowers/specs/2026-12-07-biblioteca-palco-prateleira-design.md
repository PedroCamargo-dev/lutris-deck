# Biblioteca — palco + prateleira (design)

## Intenção

Transformar **somente a Biblioteca** em um palco de lançamento: a arte do jogo
selecionado ocupa a tela, uma prateleira horizontal permite navegar pela
coleção e o jogo abre dali, sem passar pela tela de detalhes. Home, tela do
jogo, Ajustes, Runners e demais telas ficam como estão.

O resto do app é uma sala de projeção escura; esta tela deve parecer o palco
dessa sala, não uma cópia do PS5. A referência do PS5 serve para a composição
(arte full-bleed, prateleira, jogo em destaque, painel lateral), não para a
paleta clara/azul.

## Objetivos

- Ver e iniciar um jogo diretamente da Biblioteca (botão **Jogar** e A/Enter).
- Navegar por uma prateleira horizontal com teclado/controle, mantendo foco,
  rolagem e performance com 1000+ jogos.
- Usar a arte do jogo selecionado como fundo full-bleed; capa/banner do Lutris
  primeiro, IGDB como fallback.
- Painel lateral com **Sobre + imagens do IGDB** (resumo, nota, artworks,
  screenshots) e fallback local (tempo/sessões) quando o IGDB não estiver
  configurado ou falhar.
- Preservar busca, filtros (instalados, favoritos, runner, serviço, gênero,
  ordem), adicionar jogo, atualização de gêneros e estado vazio.
- Manter o visual existente: tinta quente, brasa, Archivo/Inter, foco por anel.

## Não-objetivos

- Não redesenhar Home, GamePage, Ajustes, Runners, Sistema ou o shell.
- Não remover a GamePage: ela continua sendo **Detalhes**.
- Não inventar “updates”/patch notes nem “amigos jogando”: o IGDB não tem
  feed de atualizações nem API social. Steam News só entra depois, para jogos
  Steam, se o usuário pedir.
- Não escrever no `pga.db`; nenhuma nova escrita no Lutris.
- Não fazer autoplay/scroll sequestrado.

## Anti-objetivos

- Uma grade genérica de cards continua sendo a tela principal.
- Um palco que dependa de internet para a Biblioteca abrir.
- Capas cortadas, texto cortado ou foco fora da tela.
- Duplicar botões Voltar/Detalhes/Jogar em mais de um lugar.

## Abordagens consideradas

1. **Palco + prateleira (escolhida).** Arte full-bleed do selecionado,
   prateleira horizontal, Jogar no palco, painel IGDB à direita. Mais próxima
   da referência; mexe só na Biblioteca.
2. **Hero + grade atual.** Um hero grande no topo com Jogar e a grade abaixo.
   Menor risco, mas ainda parece uma grade com banner, não um palco.
3. **Clone PS5 completo.** Palco + prateleira + painel de updates/amigos.
   Rejeitada: sem API de amigos e sem feed de updates no IGDB; exigiria Steam
   News e prometeria o que não temos.

## Estrutura da tela

```text
[ topbar atual ]
[ toolbar: Biblioteca · N jogos · Buscar · Adicionar · Filtros ]
[ prateleira horizontal de capas; item selecionado com anel ]
[ palco full-bleed da arte do selecionado ]
   ├─ esquerda/baixo: título, runner · plataforma · ano, chips
   ├─ Jogar (primário) · Detalhes · Abrir no Lutris
   └─ direita: painel IGDB (Sobre, nota, screenshots) ou atividade local
[ hint bar atualizada: Jogar / Detalhes / Buscar / Filtros ]
```

- **Tela fixa, sem scroll vertical:** topbar → toolbar → prateleira → palco
  (flex: 1) → hint bar. O palco cede a altura da prateleira; não há página
  rolável. Alvo de validação: **1280×800** e **1920×1080**.
- O palco tem `min-height: 0; flex: 1` (nunca um `vh` fixo) e o fundo usa
  `bannerPath ?? coverPath` com scrim; sem arte, gradiente + monograma. O
  painel direito rola por dentro, não a tela.
- O painel direito é uma coluna de 320–360px sobre o palco, com blur leve e
  contraste; em telas estreitas ele desce para baixo do palco.
- A toolbar é uma linha compacta; os filtros avançados ficam em um botão
  **Filtros** com contagem ativa, abrindo um painel/modal com os mesmos
  controles atuais. Instalados/Favoritos podem ficar como chips na toolbar.
- **Não há download automático de arte IGDB para o palco.** O palco é local
  (Lutris/cache); IGDB entra no painel lateral e em ações manuais: “Baixar
  capa do IGDB” em Detalhes e clicar numa imagem do painel para baixá-la como
  banner do Lutris (com backup).

## Prateleira

- Uma linha horizontal virtualizada; cada item é uma capa 3:4 (ou o card
  atual sem corpo), largura ~120–150px, com anel de foco.
- Itens renderizados: janela ao redor do selecionado (ex.: visíveis + 4 de
  cada lado), não os 1000 de uma vez.
- Setas/D-pad movem; `page` avança uma tela; a seleção rola para ficar
  visível. Mouse: clique seleciona; duplo clique/Play inicia; botão direito
  abre Detalhes.
- `resetKey` (filtros/busca) volta ao primeiro resultado e ao topo.
- O jogo selecionado atualiza o palco e o painel; se o filtro remover o
  selecionado, seleciona o primeiro da nova lista.
- **Seleção preservada:** o `App` guarda `librarySelection` (id do jogo). Ao
  abrir Detalhes/Adicionar e voltar, a prateleira reencontra o id e rola até
  ele; se ele não existir mais no filtro, cai no primeiro. O scroll exato
  dentro da fileira não é persistido; a posição do item selecionado é.

## Ações e navegação

- **Jogar**: botão do palco e A/Enter na prateleira **quando instalado**.
  Chama `onPlay(game)`, reutilizando o fluxo de lançamento existente.
- **Jogo não instalado:** A/Enter e o botão Play abrem **Detalhes** (GamePage),
  que já oferece “Abrir no Lutris”; o palco mostra “Não instalado”. O hint bar
  troca o rótulo para “Detalhes” quando a seleção não está instalada.
- **Detalhes**: botão do palco e X/Context; chama `onOpenGame(game)` (GamePage
  atual). Continua sendo o caminho para configuração, capa, desinstalar etc.
- **Abrir no Lutris**: mantém o handoff atual.
- **Buscar** (Y) e **Adicionar** continuam; **Filtros** abre o painel.
- **Nenhuma ação nova no controle:** não há botão para Filtros. Chega-se à
  toolbar com o D-pad para cima e A abre Filtros. `confirm` continua sendo
  A/Enter; `page` continua LT/RT; `context` continua X. Nada muda em
  `ControllerMap`, remapeamento ou glifos.
- O hint bar da Biblioteca passa a dizer “Jogar” (ou “Detalhes” para não
  instalado) no confirmar e “Detalhes” no contexto, em vez de “Abrir”.

## IGDB — painel lateral

- Novo comando `get_igdb_details(gameId)` no Tauri. O core resolve o jogo no
  `pga.db` (somente leitura), consulta o IGDB por nome/ano e devolve:
  `summary`, `rating`, `aggregatedRating`, `artworks`, `screenshots`,
  `firstReleaseDate` e `igdbId`.
- Campos IGDB: `summary, rating, aggregated_rating, artworks.url,
  screenshots.url, first_release_date, cover.url`.
- **Confiança do match:** normalizar nome (minúsculas, sem acento/pontuação) e
  exigir similaridade de tokens ≥ 0,6; se o ano do Lutris existir, o ano do
  IGDB precisa bater. Sem confiança, o estado é `not_found` (não é “IGDB
  indisponível”) e o painel cai no fallback local com “Sem detalhes do IGDB
  para este jogo”. Cache negativo de 7 dias.
- Imagens: o core devolve no máximo **1 artwork + 3 screenshots** já em
  `t_1080p`; o webview carrega as URLs HTTPS direto, com
  `referrerPolicy="no-referrer"`, sem download para o disco na v1. Se uma
  imagem falhar, ela some e o painel mantém o resumo. Cache de metadados por
  slug com TTL de 30 dias (negativo 7); não há cache de imagens próprio.
- Estados do painel: `loading`, `found`, `not_found`, `unavailable`.
  Sem credenciais/erro: fallback local e “IGDB indisponível”; sem match:
  fallback local e “Sem detalhes do IGDB para este jogo”. A Biblioteca nunca
  falha por causa do IGDB.
- **As imagens do painel são ações manuais.** Clicar baixa a imagem escolhida
  (artwork ou screenshot do IGDB) e a grava como banner do Lutris, com backup
  e JPEG 1920x1080; nada é baixado sem clique. Não há lightbox.
- **Banner minúsculo não vira fundo.** Se o banner local tiver menos de 960px
  de largura, o palco usa a capa ambiente (desfocada) em vez de ampliar uma
  imagem 184x69 e mostrar pixelização.
- Demo: metadados sintéticos para o preview; sem rede e sem imagens remotas.
- O Client Secret do IGDB continua pendente de rotação; se o token falhar, o
  painel cai no fallback local como qualquer erro.

## Fundo e shell

- O palco é dono do fundo na Biblioteca. O `App` **não renderiza o
  `<Backdrop>` global quando `route === "library"`**, para não desenhar a mesma
  arte duas vezes; nas outras rotas ele continua igual. Essa é a única mudança
  fora da Biblioteca e é condicionada à rota.
- A troca de seleção faz um crossfade curto no palco (respeitando
  `prefers-reduced-motion`), sem animação no `<Backdrop>`.

## Filtros e gêneros

- O banner full-width de gêneros sai. O estado (pendentes/progresso) vira uma
  linha dentro do painel **Filtros**, com “Atualizar”, “Só instalados” e
  “Cancelar”; a toolbar mostra um ponto/contagem discreta quando há pendentes.
- As prefs atuais continuam em `localStorage`; Filtros só muda a apresentação,
  não a semântica de filtro/ordem.

## Dados e performance

- `Game` não ganha campos novos; os detalhes IGDB são um objeto separado por
  jogo selecionado.
- A prateleira usa a lista filtrada em memória (já existe) e virtualiza uma
  linha; nenhuma consulta nova ao banco.
- O palco só troca a arte quando a seleção muda; imagens usam o cache de capas
  existente (LRU). IGDB é buscado com debounce (~250 ms) e cancelamento lógico
  (ignora resposta de seleção antiga).
- Sem prefetch de screenshots para toda a lista.

## i18n, acessibilidade e estados

- Textos novos em pt-BR/inglês no dicionário; gate `check:i18n` continua.
- `aria-label` na prateleira, botões nomeados, foco visível, sem `tabindex`
  positivo; a prateleira é uma lista horizontal com `aria-current` no
  selecionado.
- Estados: carregando (skeleton do palco/painel), vazio (biblioteca sem
  jogos), filtro sem resultado, IGDB indisponível, jogo não instalado.
- `prefers-reduced-motion`: transições de fundo/seleção desligadas; nada fica
  escondido.

## O que fica para o builder

- Definir o componente exato (`LibraryStage`, `LibraryShelf`,
  `IgdbDetailsPanel`) e o handle de navegação que o `App` consome.
- Adaptar a toolbar e o painel de filtros preservando as prefs existentes.
- Escolher o formato do cache IGDB e os testes com fetcher injetado.
- Manter `CoverGrid` apenas se sobrar uso; remover da Biblioteca se o novo
  shelf o substituir.

## Testes

- Core: parsing/seleção de detalhes IGDB, cache/TTL, download atômico,
  fallback sem credenciais, imagens `0600`; com fetcher injetado, sem rede.
- UI: build + gate i18n; preview com 27 jogos e com `?bench=1000` em
  **1280×800** e **1920×1080**; foco, setas, page, clique, Play, Detalhes,
  filtros, busca, vazio, IGDB off/not_found; conferir que não há scroll
  vertical da Biblioteca e que o palco não cobre a hint bar.
- Real: abrir a Biblioteca nativa, navegar, iniciar um jogo e voltar; conferir
  que `pga.db` não foi tocado.

## Rollout

- Um release **0.13.0**; só a Biblioteca muda.
- Se o custo do IGDB atrasar, a prateleira/palco entram primeiro com fallback
  local, e o painel IGDB liga na sequência sem mudar o layout.
