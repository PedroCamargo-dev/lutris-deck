# Marco 5 — Polimento: tema, sons e performance

**Data:** 2026-12-06
**Status:** design para aprovação
**Escopo aprovado:** tema claro/escuro, sons de navegação opcionais, performance
com 1000+ jogos e migração dos ajustes do Deck para `v2`.
**Fora do escopo:** Flatpak, filtro por gênero, i18n, sincronizar playtime no
`pga.db`, modo sessão no login manager, atalho Guide no Wayland e teste com
controles físicos.

## Intenção e por quê

O Deck já é funcional e tem identidade própria no escuro. O Marco 5 é sobre
**conforto de sofá**: um tema claro legível de dia, feedback sonoro discreto
(opcional) e uma biblioteca que continua fluida quando passa de 1000 jogos.

O objetivo não é “encher de recursos”. É fechar as três lacunas que mais
aparecem no uso diário, sem quebrar a regra de nunca perder dados e sem
transformar o Deck em outra coisa.

## Objetivos

- Tema **claro “papel quente”** e escuro, com troca em Ajustes → Deck,
  persistida e aplicada antes da primeira pintura útil.
- **Sons de navegação opcionais** (foco, confirmar, voltar, erro), desligados
  por padrão, com botão de teste e funcionando em sessão só de controle.
- **Performance medida**, não presumida: benchmark com 1000/5000 jogos e
  correções no gargalo real (boot, Home, cache de capas, decode).
- **Migração dos ajustes** `v1` → `v2` preservando mapeamento do controle e
  comportamento, inclusive no demo/localStorage.
- Rodapé/HintBar e docs atualizados para “Marco 5”.

## Não objetivos

- Flatpak (decidido fora deste marco; AppImage/DEB/RPM continuam).
- Filtro por gênero: a API de lista do Lutris não devolve gênero e o endpoint de
  detalhe exige uma requisição por jogo; fica para um enriquecimento em cache
  depois.
- i18n, tema “sistema” automático, playtime no `pga.db`, login manager, Guide no
  Wayland e validação com controles físicos.
- Trocar a identidade visual: o claro é a mesma sala com luz do dia, não um
  tema genérico de dashboard.
- Fazer o frame inicial da janela GTK acompanhar o tema (fica documentado como
  limite; a página em si não pisca).

## Restrições

- Linux/Tauri/React atuais; sem novas dependências de runtime além do que já
  existe (`magick` continua opcional para imagens).
- Nenhuma escrita no `pga.db`; ajustes do Deck continuam em
  `~/.config/lutris-deck/settings.json` (`0600`).
- `settings.json` inválido nunca é descartado: o save atual já cria `.bak`
  antes de substituir. A migração de `v1` é em memória.
- Todo controle novo é `data-focusable` e navegável por controle; modais e
  foco seguem o padrão atual.
- Sons não podem tocar quando desligados, nem quebrar o app se o áudio falhar.
- O tema claro precisa cobrir **todas** as telas e estados: Home, Biblioteca,
  Jogo, Ajustes, Adicionar, Runners, Sistema, busca, teclado virtual, modais,
  toasts, estados de erro e foco. A exceção documentada é a **arte de fallback**
  (gradientes/monogramas de capa ausente), que continua escura como um pôster.
- O benchmark e as decisões de perf ficam documentados; nada de “otimizar no
  escuro”.

## Abordagens consideradas

### Tema

1. **Tokens semânticos + canais RGB + `[data-theme]` (escolhida).** Canais
   (`--bg-rgb`, `--text-rgb`, `--accent-rgb`…) permitem todos os alfas sem
   inventar dezenas de tokens; tokens compostos cobrem scrims, sombras e
   gradientes. As variáveis antigas viram aliases.
2. **Só sobrescrever as variáveis atuais.** Rápido, mas backdrop, modais,
   sombras e badges continuam escuros; fica remendado.
3. **CSS claro separado.** Isola, mas duplica regras e desatualiza na primeira
   mudança.

### Sons

1. **WAVs curtos versionados + Web Audio (escolhida).** Quatro arquivos PCM
   gerados por um script, tocados com baixa latência via `decodeAudioData`.
   WebKitGTK/Tauri normalmente permite autoplay; o fallback é um comando Rust
   de áudio se o spike provar o contrário.
2. **Síntese em runtime.** Zero arquivos, mas o som fica mais “de brinquedo”.
3. **Sem som.** Não cumpre o item.

### Performance

1. **Medir primeiro e corrigir o gargalo (escolhida).** Benchmark no preview
   (DOM/layout) e no nativo (capas/IPC/decode). Depois: boot desacoplado,
   Home limitada, LRU por bytes e, **só se a medição apontar decode**,
   miniaturas em disco.
2. **Já fazer miniaturas e virtualizar tudo.** Entrega mais, mas pode otimizar o
   lugar errado e aumenta o risco.
3. **Só medir.** Documenta, mas não melhora a experiência.

### Ajustes do Deck

1. **Schema `v2` com migração do `v1` (escolhida).** Preserva controle e
   comportamento; testável.
2. **Manter `v1` e usar `#[serde(default)]`.** Mais simples, mas o número da
   versão deixa de refletir o schema e a migração fica implícita.

## Desenho

### 1. Ajustes `v2` e migração

`src-tauri/src/deck_settings.rs`:

```rust
pub enum Theme { Dark, Light }          // #[serde(rename_all = "lowercase")]
pub struct SoundSettings { pub enabled: bool }

pub struct DeckSettings {
    pub version: u32,                   // 2
    pub controller: ControllerMap,
    pub behavior: BehaviorSettings,
    #[serde(default)] pub theme: Theme,
    #[serde(default)] pub sounds: SoundSettings,
}
```

- `SETTINGS_VERSION = 2`; `Theme::default() = Dark`; `SoundSettings` default
  `enabled: false`.
- `load_from` lê o JSON como `serde_json::Value`:
  - `version == 1` → desserializa um `DeckSettingsV1` (só `controller` +
    `behavior`), monta v2 com defaults e **só então** valida;
  - `version == 2` → desserializa direto;
  - desconhecido/inválido → defaults, sem sobrescrever o arquivo. O próximo
    save bem-sucedido faz `.bak` do original e grava v2 (comportamento atual).
- `save_to` grava sempre v2; `0600`, backup e fsync continuam.
- Testes: v1 com mapa não-default preserva o mapa; v2 round-trip; v3 →
  defaults; arquivo inválido continua no disco até o próximo save e o `.bak`
  guarda o original.

Frontend (`src/lib/types.ts`, `demo.ts`, `DeckPane`):
- `Theme = "dark" | "light"`, `SoundSettings`, `DeckSettings` v2.
- Criar `DEFAULT_DECK_SETTINGS` (hoje só existe `demoDeckSettings`).
- `demoDeckSettings` vira v2; `isDeckSettings` aceita/migra v1 do
  `localStorage` do demo; nunca ler `settings.sounds.enabled` sem fallback.
- O payload de `save_deck_settings` passa a exigir os campos novos: frontend e
  backend são atualizados juntos.

### 2. Tema: tokens, paleta clara e aplicação

**Estratégia:** canais RGB + tokens compostos, todos em `tokens.css` (não criar
um `themes.css` que brigue de especificidade com `:root`).

```css
:root {
  --bg-rgb: 7, 8, 11;
  --text-rgb: 245, 241, 232;
  --accent-rgb: 255, 122, 61;
  --ok-rgb: 116, 224, 164;
  --warn-rgb: 242, 196, 92;
  --danger-rgb: 255, 100, 100;
  --shadow-rgb: 0, 0, 0;
}
:root[data-theme="light"] {
  --bg-rgb: 244, 239, 228;
  --text-rgb: 27, 26, 23;
  --accent-rgb: 168, 67, 26;
  /* ... */
}
```

- `rgba(7,8,11,.5)` vira `rgba(var(--bg-rgb), .5)`; assim os 115 `rgba` e 24
  hex do CSS têm canal, sem token por alfa.
- Tokens compostos para o que não é cor pura: `--shadow-lift` (duas camadas +
  inset) por tema, `--hero-scrim`, `--backdrop-scrim`, `--backdrop-veil`,
  `--dim` (modal), `--glow-warm`, `--glow-cool`.
- Aliases obrigatórios: `--ink-950/900/850/800/700/600`, `--paper`,
  `--paper-dim`, `--paper-mute`, `--ember`, `--ember-soft`, `--ember-deep`.
  `--ink-600/700/800` mapeiam para `--control`, `--surface-3`, `--surface-4`.
- Tokens que faltavam: `--on-accent`, `--info`, `--info-soft`, `--ok-soft`,
  `--warn-soft`, `--danger-soft`.
- `#180a05` (texto do botão primário/aba ativa) vira `var(--on-accent)`.

**Paleta clara corrigida para AA** (ponto de partida; ajustável no design
visual):

| Token | Dark | Light | Contraste |
|---|---|---|---|
| `--bg` | `#07080b` | `#f4efe4` | — |
| `--surface` | `#10131a` | `#fffdf7` | — |
| `--text` | `#f5f1e8` | `#1b1a17` | 15:1 |
| `--text-dim` | `#c9c3b6` | `#4f4a41` | 7:1 |
| `--text-mute` | `#8f8a7e` | `#6f695d` | 4.75 no bg / 5.36 no surface |
| `--accent` | `#ff7a3d` | `#a8431a` | 5.26 no bg |
| `--on-accent` | `#180a05` | `#fffaf0` | ~6:1 sobre o accent |
| `--ok` | `#74e0a4` | `#17663f` | ~5.9 no bg |
| `--warn` | `#f2c45c` | `#8a5a00` | ~5.0 no bg |
| `--danger` | `#ff6464` | `#b3261e` | ~5.9 no bg |
| `--dim` | `rgba(0,0,0,.55)` | `rgba(27,26,23,.45)` | modal |
| `--backdrop-veil` | `rgba(7,8,11,.7)` | `rgba(244,239,228,.55)` | mantém a arte |
| `--backdrop-brightness` | `0.5` | `1.1` | — |

O scrim de papel **não** serve para modal: modal/busca usam `--dim` (escurece);
o papel fica para hero/backdrop. O acento claro é ember escuro, não o laranja
vivo; o `--on-accent` garante o texto do botão.

**Auditoria obrigatória** (não só `app.css`):
- `src/styles/app.css` (115 `rgba`, 24 hex), `tokens.css`, `base.css`;
- `src/lib/visual.ts` (12 hex de gradiente);
- `index.html` (`theme-color`), `tauri.conf.json` (`backgroundColor`);
- `src/App.css` é boilerplate não importado; remover para não confundir.

**Aplicação e boot:**
- `index.html` ganha script inline mínimo que lê
  `localStorage["lutris-deck.theme"]` e seta `document.documentElement.dataset.theme`
  antes do primeiro paint.
- `App` carrega `api.deckSettings()` **junto** de `environment`/`home`, aplica o
  tema antes de `boot = ready` e grava o espelho em `localStorage` no mesmo
  efeito. Hoje o settings carrega **depois** do ready; isso muda.
- `base.css` define `color-scheme` por tema; `meta[name=theme-color]` é
  atualizado junto.
- Limite documentado: o **frame inicial da janela GTK** continua `#08090c`; a
  página não pisca, mas o primeiro frame da janela é escuro. Fazer o frame
  seguir o tema exigiria criar a janela em Rust com
  `initialization_script`/`background_color`; fica para outro marco.

**Arte de fallback:** os gradientes de `visual.ts` (capa ausente, hero, quick
panel) continuam **escuros nos dois temas**, como pôster. A regra “nenhum resto
escuro” vale para o chrome (cartões, texto, bordas, modais). O backdrop/hero
usa `--backdrop-veil` e `--brightness-*` para não lavar a arte no claro.

### 3. Sons opcionais

**Assets:** `public/sounds/focus.wav`, `confirm.wav`, `back.wav`, `error.wav`,
gerados por `scripts/generate_sounds.py` (stdlib `wave` + math): tons curtos,
envelope suave, ganho baixo, 44.1 kHz mono. O script fica no repo; o build do
Vite copia os WAVs para `dist/sounds`.

**Módulo `src/lib/sounds.ts`:**

```ts
type Sound = "focus" | "confirm" | "back" | "error";
configure({ enabled }: { enabled: boolean }): void;
unlock(): Promise<void>;   // preview: pointerdown/keydown
play(sound: Sound): void;  // tenta resume(); no-op se desligado/sem suporte
test(): void;              // toca confirm
```

- Web Audio com `AudioContext` + `decodeAudioData`; buffers no primeiro unlock.
- No nativo, wry normalmente tem autoplay ligado e
  `media-playback-requires-user-gesture` desligado, então `play()` tenta
  `resume()` sozinho. No preview, `unlock()` em `pointerdown`/`keydown`.
- `configure(false)` suspende/fecha o contexto. Tudo em `try/catch`, sem
  `console.error`.
- Dedupe de `focus` em ~40 ms (o repeat do gamepad é ~110 ms; inofensivo).

**Ganchos centralizados no App**, não só em `focus.ts`:
- `CoverGrid.move()`/`confirm()` → tocar `focus`/`confirm` só quando a ação
  mudar algo (mudar assinatura para devolver `boolean` ou callbacks).
- `activateActive()`/`moveFocus()` (modais e navegação) → mesmos sons.
- Todos os “voltar” (`closePanel`, `closeSearch`, `handleBackFrom*`, cancelar
  modais) → `back`.
- `pushToast` com `tone === "danger"` → `error`.

**Ajustes:** Ajustes → Deck, seção “Aparência e som”: segmented “Escuro/Claro”,
switch “Sons de navegação” (padrão off) e “Testar som”. Ligar toca `confirm`.

### 4. Performance com 1000+ jogos

**Benchmark (antes de otimizar):**

- Preview (`?bench=1000`): mede **DOM/layout, filtro e rolagem**, sem capas
  (no demo `readImage` lança e `art()` devolve `null`). Isso fica explícito.
- Nativo com fixture: `scripts/bench_fixture.py` cria
  `LUTRIS_DECK_DATA_DIR=<tmp>/data/lutris` e
  `LUTRIS_DECK_CONFIG_DIR=<tmp>/config/lutris` (as variáveis já existem em
  `paths.rs`), mais `XDG_CACHE_HOME` e `HOME` temporários. A fixture precisa de
  `pga.db` com o schema lido por `db.rs`, `coverart/`/`banners/` com JPEGs
  reais, `categories`/`games_categories` para favoritos e `games/*.yml`.
- Medir separadamente: `get_home`/`list_games`, cada `read_image`, `img.decode()`
  e RSS do WebKit via `/proc`/`ps` (WebKit não expõe `performance.memory`).
- Metas: Home/Biblioteca prontos < 1,5 s; filtro < 100 ms; rolagem ≥ 50 fps.

**Correções (nesta ordem):**

1. **Boot desacoplado:** hoje `App.load` faz
   `Promise.all([environment, home, games])` e só então `ready`; com 5000 jogos
   a Home espera a lista inteira. Passar a esperar só `environment` + `home`
   (+ `deckSettings`) e carregar `games` em segundo plano/ao abrir a Biblioteca.
   `get_home` e `list_games` leem o SQLite inteiro duas vezes; medir antes de
   otimizar o SQL.
2. **Home limitada com totais:** `HomeData` ganha `counts`
   (`continuePlaying`, `recent`, `installed`, `favorites`) calculados **antes**
   do truncate. `installed`/`favorites` capam em **24**; `continue_playing` e
   `recent` continuam em 12. `Row` recebe `total` e mostra “24 de N”; “Ver
   todos” usa um `libraryIntent` one-shot (`"installed" | "favorites"`) que a
   `Library` aplica uma vez, sem persistir no `localStorage`.
3. **Capas com LRU por bytes:** trocar o `Map` sem limite de `Cover.tsx` por
   LRU com **orçamento de 48 MB + limite de 240 entradas**. `touch` no `get` do
   inicializador **e** do efeito; chave com variante (`full:path#version` ou
   `thumb:path#version`); não limpar `src` já carregado em re-render. Medir
   `dataUrl.length`.
4. **Miniaturas em disco (condicional):** só se o benchmark mostrar
   IPC/base64/decode de capa como gargalo. `read_thumb(path, version)` com
   allowlist própria em `~/.cache/lutris-deck/thumbs`, 320×427 JPEG q82,
   gerado sob demanda com `magick` (fallback para a capa cheia), nome por hash
   do caminho + mtime em **nanos** (segundos colidem), temp + rename, limite de
   tamanho/limpeza. Hero/pôster usam cheia; grade e backdrop podem usar thumb.
5. **Fileiras da Home virtualizadas** se o cap de 24 ainda não bastar.

A ordem importa: medir, aplicar 1–3, medir de novo; só então decidir 4/5.

### 5. UI e docs

- `DeckPane`: seção “Aparência e som”; atualizar o texto que hoje diz “Tema
  claro, i18n e sons chegam no Marco 5”.
- `HintBar`: “Marco 5”.
- `README.md`: tema/sons/perf, como ativar, como rodar o benchmark, os números
  medidos e os limites honestos (sem Flatpak, sem gênero, frame inicial escuro,
  arte de fallback escura).
- `docs/PLAN.md`: marcar o que entrou e o que ficou.

## Testes

- Rust: migração v1 → v2 preservando mapa/comportamento; v2 round-trip; v3 →
  defaults; arquivo inválido preservado no `.bak`; `HomeData.counts` antes do
  truncate; LRU por bytes (se no core) e `read_thumb` (se implementado).
- Frontend: `pnpm build`; migração do demo/localStorage v1 → v2; `isDeckSettings`
  rejeita/migra sem quebrar `sounds.enabled`.
- Tema: checklist visual em todas as telas no preview (demo) e no nativo,
  incluindo modais, busca, teclado virtual, toasts, foco e contraste AA.
- Sons: toggle off não toca; on toca em grade, modais, voltar e erro; “Testar
  som”; sem console error quando o áudio falha; sessão só de controle (spike).
- Perf: fixture 1000/5000 no nativo + preview; registrar antes/depois; cap de
  24, LRU e boot desacoplado verificados.
- Gate: `cargo test --manifest-path crates/lutris-core/Cargo.toml`,
  `cargo test --manifest-path src-tauri/Cargo.toml`,
  `cargo build --manifest-path src-tauri/Cargo.toml`, `pnpm build`.

## Rollout

- Versão **0.4.0**, tag e release com AppImage/DEB/RPM.
- Atualizar docs e o texto do Marco 5; CI Ubuntu/Fedora e assets conferidos.
- O benchmark fica reproduzível pelo script; os números medidos vão para o
  README.

## Riscos e mitigação

| Risco | Mitigação |
|---|---|
| Tokens não cobrirem todos os rgba/hex | Canais RGB + tokens compostos + auditoria de `app.css`, `visual.ts`, `tokens.css`, `base.css`, `index.html`, `tauri.conf.json`. |
| Contraste ruim no claro | Paleta AA corrigida (`#a8431a`, `#6f695d`, `--on-accent`, `--dim`); checklist de contraste. |
| Áudio bloqueado em controle-only | Spike no início; no nativo `resume()` no `play`; fallback comando Rust de áudio (ALSA no CI) se o WebKit bloquear. |
| Migração v1 → v2 perder o mapa | `DeckSettingsV1` + validação pós-migração; testes com mapa não-default; `.bak` já existe. |
| Demo/localStorage v1 quebrar | `DEFAULT_DECK_SETTINGS`, migração do demo e `isDeckSettings` tolerante. |
| Otimizar o lugar errado | Preview = layout; nativo = capas/decode; metas e medições registradas. |
| LRU por entradas não limitar memória | Orçamento de 48 MB + 240 entradas + `touch` + chave com variante. |
| Home limitada parecer perda | `counts` antes do truncate, “24 de N” e “Ver todos” com intent one-shot. |
| Miniaturas crescerem sem limite | Cache em `~/.cache/lutris-deck/thumbs` com hash+mtime nanos, limite e limpeza; só se o benchmark pedir. |
| Flash de tema no boot | Script inline + `deckSettings` no boot; frame GTK escuro documentado como limite. |
| `read_image` rejeitar thumbs | `read_thumb` com allowlist própria e fallback para a capa cheia. |

## Decisões tomadas (chamadas minhas)

1. Tema claro **papel quente**, com canais RGB, `--on-accent` e `--dim`; o
   acento claro é `#a8431a` para passar AA.
2. **Arte de fallback continua escura** nos dois temas (pôster); o chrome segue
   o tema.
3. **Frame inicial da janela GTK continua escuro**; a página não pisca. Fazer o
   frame seguir o tema é outro marco.
4. Sons **desligados por padrão**, WAVs versionados, ganchos centralizados no
   App/grid/voltar, com spike de áudio controller-only e fallback Rust.
5. Home com **24** em instalados/favoritos e `counts` antes do truncate;
   “Ver todos” com intent one-shot.
6. Cache de capas **LRU por bytes (48 MB) + 240 entradas**.
7. Miniaturas em disco **condicionais** ao benchmark.
8. Schema **v2 com migração em memória**; `.bak` preserva qualquer arquivo
   inválido/desconhecido.
9. Boot passa a carregar `deckSettings` junto de `environment`/`home` e a não
   esperar `api.games()` para a Home.
10. Flatpak, gênero, i18n, playtime e Wayland ficam fora deste marco.
