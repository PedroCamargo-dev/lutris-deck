# Lutris Deck — design

## Intenção

Transformar o Lutris em um launcher de sofá: a biblioteca que já existe, o motor
que já funciona, mas com uma casca 10-foot navegável por controle, sem abrir a
interface GTK para o uso diário.

- **Modo:** Operate. O visitante quer abrir um jogo e voltar. A expressão serve à
  tarefa; nunca a esconde.
- **Público:** uma pessoa no sofá, a 2–3 m da tela, com um controle na mão e
  possivelmente um teclado/mouse por perto.
- **Ação principal:** abrir o jogo em foco (A / Enter).
- **Não-objetivos:** substituir o Lutris, escrever no `pga.db`, fingir suporte a
  instaladores interativos ou a atalhos globais que o Wayland não permite.

## Direção visual

**Tese:** uma sala de projeção particular. A arte do jogo em foco é a luz da
sala; a interface é o mobiliário escuro ao redor. Nada de cards genéricos de
“feature”, nada de roxo de template, nada de glassmorphism decorativo.

### Contrato de direção

- **THESIS:** a biblioteca como uma sala escura iluminada pela capa do jogo em
  foco; o foco do controle é o feixe de luz.
- **Capa retrato nunca vira fundo panorâmico:** ela é o card nítido; a versão
  desfocada e escurecida é a luz da sala. Isso vale para Home, tela do jogo e
  overlay de lançamento.
- **OWN-WORLD:** tinta quente quase preta (`#07080b`), papel quente
  (`#f5f1e8`), brasa (`#ff7a3d`) como único acento; Archivo Variable para
  display, Inter Variable para UI; cantos suaves, sombras com deslocamento e
  desfoque, nada de borda colorida decorativa.
- **STORY:** “meus jogos estão aqui, eu vejo qual está em foco, aperto A e o
  jogo abre; quando fecha, eu volto para o mesmo lugar”.
- **FIRST VIEWPORT:** topbar com marca, abas e estado; hero de ~64vh com a capa
  do jogo em foco em card nítido à direita, a mesma arte desfocada como luz
  ambiente, título grande, metadados reais (runner, ano, tempo), botão Jogar e
  Detalhes; abaixo, a primeira fileira “Continuar jogando” com um peek dos
  cards; barra de dicas fixa no rodapé.
- **FORM:** direção pinada pelo briefing (Steam Big Picture / Steam Deck /
  Playnite Fullscreen), executada como sala de projeção, não como cópia de
  nenhuma das três. Sem rolagem sequestrada, sem parallax em texto, sem cards
  que aparecem no scroll.
- **FINISH:** a build termina com a verificação visual em 1440, 1024, 820, 768 e
  390, o gate de runtime (build + testes) e este documento atualizado.

### Paleta

| Papel | Token | Uso |
|---|---|---|
| Tinta | `--ink-950 #07080b` | fundo, scrims |
| Superfície | `--ink-850 #10131a` | seções, cards |
| Linha | `rgba(245,241,232,.10)` | separadores, bordas |
| Papel | `--paper #f5f1e8` | texto principal, aba ativa |
| Papel dim | `--paper-dim #c9c3b6` | metadados |
| Papel mute | `--paper-mute #8f8a7e` | labels, contagens |
| Brasa | `--ember #ff7a3d` | ação, foco, marca |
| Brasa soft | `--ember-soft #ffb089` | hover, links |
| OK | `#74e0a4` | instalado, sucesso |
| Alerta | `#f2c45c` | avisos, demo |
| Erro | `#ff6464` | crash, falha |

A paleta é quente e de baixa luminância porque o uso é noturno, a sala está
escura e a arte do jogo precisa ser a fonte de cor. O acento brasa contrasta com
capas frias sem competir com elas.

### Tipografia

- **Display:** Archivo Variable, 700–800, tracking até `-0.05em`. Títulos de
  hero, nome do jogo, títulos de seção.
- **UI:** Inter Variable, 400–650. Metadados, botões, tabelas, paths.
- **Mono:** apenas para paths, logs e códigos — não como fantasia “técnica”.

### Ícones

Uma família só: **Lucide**, stroke **1.8**. Tamanhos seguem o contexto (13–20
em controles, 28–34 em estados), não um tamanho único. Exceções intencionais:
o mark da marca e os glifos de controle (`Glyph`/D-pad), que precisam desenhar
os botões físicos. `×` e `→` de texto não são usados como ícone; remover usa
`X` e diff/histórico usam `ArrowRight`.

### Movimento

- Entrada do hero: uma vez por montagem, 700 ms, ease-out exponencial.
- Foco: 180–200 ms; card sobe 4 px e ganha anel; capa dá zoom de 1.03 dentro do
  frame.
- Fundo: crossfade de 720 ms quando o jogo em foco muda.
- Overlay de lançamento: barra indeterminada; sem spinner genérico.
- `prefers-reduced-motion`: tudo descansa, nada fica escondido.

## Layout

- **Shell:** topbar (marca, abas, estado) → main (tela) → hint bar. O main é o
  único que rola. As abas ficam **centradas na tela** entre a marca e o estado,
  com **12px** entre si (8px nas abas de Ajustes).
- **Home:** hero + fileiras horizontais. O hero é a peça; as fileiras são o
  corredor.
- **Biblioteca:** palco full-bleed sobre uma **prateleira horizontal
  virtualizada**. O palco é dono do fundo (arte local, capa nítida,
  título/meta/chips, **Jogar/Detalhes/Abrir no Lutris** e painel **Sobre** com
  IGDB ou fallback local); a prateleira fica acima, com **12px de folga no
  topo** e 8px nas laterais para o anel de foco não ser cortado. A prateleira
  preserva a **capa 3:4** e mostra o título só no item selecionado/hover. O
  palco ocupa o resto da tela, **sem scroll vertical**; o painel à direita
  (330px) some abaixo de 980px. A seleção vive no `App`, então abrir Detalhes e
  voltar mantém o jogo.
- **Sistema:** grid de seções com fatos e paths; botões de recarregar/abrir.
- **Ajustes:** cabeçalho com caminho e ações, abas (Sistema/Runners/Deck ou
  Jogo/Runner/Sistema), lista de opções com origem e o SaveBar sticky. O corpo
  é o único que rola; em telas estreitas as abas rolam na horizontal e as
  opções empilham texto/controle.
- **Tela do jogo:** banner como luz ambiente desfocada da capa (banner largo
  de verdade entra nítido), capa nítida à esquerda, título e ações; abaixo,
  “Tempo jogado” (só Lutris + Deck) e “Ações” (pasta, configurar, desinstalar
  no Lutris). Sem “Voltar” repetido no card, sem abrir arquivo da capa e sem
  a nota técnica longa; detalhes já estão no cabeçalho. Os dois cards alinham
  ao topo e abraçam o conteúdo, sem esticar um até a altura do outro. A é
  Jogar; B volta.
- **Busca:** overlay de teclado de sofá, com display da query, acentos, dígitos,
  letras, `&` e ações (espaço/apagar/limpar/concluir). O grid filtra ao vivo,
  ignorando pontuação (`Moss & Machine` casa com “moss machine”); B fecha,
  setas/D-pad navegam. O `ç` aparece uma vez só. O caret fica **depois do
  texto** (não no fim da caixa), `Ctrl+A` seleciona a query e o próximo
  caractere substitui; o X do “Fechar” é alinhado ao texto.
- **Painel de detalhes:** drawer à direita com scrim; foco protegido, B fecha.
- **Estados:** splash, vazio, erro, não instalado, carregando, crash.

## Decisões de engenharia que afetam o design

- **Controle no Rust (`gilrs`)**, não na Gamepad API do WebKitGTK. A UI recebe
  `nav`/`button` normalizados e desenha o glifo da família detectada.
- **Prateleira virtualizada por índice** para 1000+ jogos. O foco do controle
  não depende de todos os cards estarem no DOM; a janela ao redor do item
  selecionado é sempre montada.
- **Lançamento por script autocontido** (`lutris -b`) e supervisão do processo
  real. Isso permite esconder a janela, soltar o controle e medir a sessão.
- **Nenhuma escrita no `pga.db`.** O escritor de YAML atômico com backup,
  journal e undo é o único caminho de gravação; cada save altera um arquivo.
- **Ambiente mínimo:** jogo e CLI do Lutris recebem só a allowlist de sessão;
  logs e journal são `0600`. O primeiro teste real expôs chaves do shell no log
  do `umu` e isso foi corrigido com teste de regressão.
- **Guide:** com um jogo em execução, segurar Guide (~1,2 s) alterna o Deck. O
  banner de jogo em execução oferece “Voltar ao jogo” e “Encerrar”; o controle
  não navega o Deck enquanto o jogo roda (não roubar input). Launchers que
  minimizam para a bandeja continuam vivos, então esse é o caminho de volta.
- **Fallback de capa** desenhado (gradiente + iniciais) em vez de placeholder
  cinza; a ausência de arte não quebra a composição.
- **Troca de capa** com backup da anterior, conversão para JPEG 800x1067 via
  ImageMagick e `?v=<mtime>` na URL para furar o cache do webview.
- **IGDB** para capas: OAuth da Twitch, credenciais em `~/.config/lutris-deck/igdb.json`
  (0600), token cacheado em `0600`, busca por nome/ano e backup antes de aplicar.
  A credencial nunca vai para o log nem para o processo do jogo.
- **Tempo jogado** em duas fontes explícitas: o valor do Lutris e a soma do
  journal do Deck. Nada é somado silenciosamente nem escrito no banco.
- **Busca com teclado** usa ref para digitação, porque vários eventos no mesmo
  tick não podem perder caracteres por closure antigo.

## Configuração — regras visuais (Marco 3)

### Selos de origem

O valor efetivo de uma opção sempre mostra **de onde ele veio**. A origem é uma
informação, não decoração: é o que permite entender por que um jogo tem um
valor diferente do global.

| Selo | Significado | Tratamento |
|---|---|---|
| **Jogo** | definido no `games/<config>.yml` | brasa (acento) |
| **Runner** | definido em `runners/<runner>.yml` | azul frio |
| **Sistema** | definido no `system.yml` | verde |
| **Padrão** | default do catálogo do Lutris | neutro |
| **Não definido** | sem valor resolvido | borda tracejada |

- Precedência: **Jogo → Runner → Sistema → Padrão → Não definido**.
- O texto pequeno **override** aparece quando o arquivo em edição define a
  chave; é o que o X remove. Remover um override devolve o valor herdado da
  camada de baixo.
- A seção `game` nunca é herdada: só existe no arquivo do jogo.
- `env` é mesclado **por chave** entre as camadas; `overrides` é um mapa
  inteiro e vence a camada mais alta que o define.
- A área “Avançadas” fica escondida por padrão; o catálogo real é a fonte dos
  rótulos em pt-BR, da ajuda e dos defaults por runner.

### SaveBar, diff e bloqueio

- O SaveBar é **por arquivo**: o rascunho de `system.yml` não se mistura com o
  do runner ou do jogo. Ele mostra a contagem e “Descartar”/“Revisar e salvar”.
- “Revisar e salvar” abre o diff `valor anterior → novo`; o backend só grava
  quando o hash esperado confere.
- **Lutris aberto:** banner de bloqueio no topo da lista, Salvar desabilitado
  com o motivo e o backend recusando com `lutris_running_config`. O Deck não
  grava com o Lutris rodando.
- **Arquivo alterado por fora:** `config_stale`, modal de recarregar e nenhuma
  sobrescrita. O YAML bruto segue a mesma regra de hash.
- **YAML bruto:** aviso explícito de que comentários não sobrevivem à escrita
  do Lutris; o undo restaura os bytes exatos do backup.

### Escopo deste marco

- Entram: Sistema, Runners, jogo, YAML bruto, diff, histórico/undo e os
  ajustes do Deck (remapeamento + comportamento).
- **Não entram:** tema claro/escuro, i18n e sons — ficam para o Marco 5. Não
  há seletor de tema nem troca de idioma nesta tela.

## Riscos e limites

- Wayland restringe foco e atalhos globais; “segurar Guide” fica para o Marco 5.
- Instaladores interativos exigem handoff para o Lutris; não há simulação.
- O tempo jogado do Marco 1 não volta para o banco do Lutris; o journal do Deck
  registra a sessão e o valor do Lutris é exibido como está.
- A biblioteca de teste tem 2 entradas; os fixtures sintéticos existem só no modo
  navegador e aparecem com o selo “Demonstração”.
- Flatpak é detectado, mas o caminho de lançamento foi validado no Lutris nativo.
- Gênero não existe no `pga.db`; o filtro por gênero espera a API do Lutris.
- A troca de capa é atômica e tem backup; o Lutris aberto pode precisar de
  reinício para mostrar a arte nova. O Deck nunca escreve no `pga.db`.
- Desinstalar é handoff para o Lutris, não remoção de arquivos pelo Deck.

## Critérios de sucesso do Marco 1

- Abrir o app e ver a biblioteca real sem tocar em GTK.
- Navegar Home/Biblioteca com D-pad e teclado.
- Abrir um jogo instalado e voltar ao Deck quando ele fecha.
- Não corromper nem escrever no `pga.db`.
- Falhar de forma compreensível quando o Lutris não está lá, o banco está
  bloqueado ou o jogo crasha.

## Critérios de sucesso do Marco 2

- Abrir a tela do jogo pela Biblioteca e ver capa, runner, tempo do Lutris e do
  Deck, última sessão e ações.
- Buscar com o teclado virtual (ou físico) e ver a prateleira filtrar ao vivo.
- Filtrar por runner/serviço e manter a preferência depois de reabrir.
- Trocar a capa com backup e ver a nova arte sem cache antigo.
- Não escrever no `pga.db`; desinstalar apenas abre o Lutris.

## Critérios de sucesso do Marco 3

- Ver as opções reais de Sistema e de um runner com rótulo em pt-BR, valor
  efetivo e origem.
- Editar um bool, revisar o diff, salvar e saber que backup + journal existem;
  desfazer devolve os bytes anteriores.
- Configurar um jogo alterando só `games/<config>.yml`, sem tocar em
  `system.yml` ou no YAML do runner.
- Remover um override com X e ver o valor herdado voltar.
- Com o Lutris aberto, ver o bloqueio e não conseguir salvar; com o arquivo
  alterado por fora, ver `config_stale` e recarregar.
- Editar YAML bruto (inclusive chave fora do catálogo) e desfazer.
- Remapear um botão do Deck e ver a mudança valer na hora; o Guide continua
  fixo.
- Nenhuma escrita no `pga.db` e nenhum backup/journal fora dos caminhos
  documentados.
