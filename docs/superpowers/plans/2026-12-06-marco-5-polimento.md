# Marco 5 — Polimento Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Entregar tema claro/escuro, sons de navegação opcionais e performance com 1000+ jogos, com migração segura dos ajustes do Deck para `v2`, na versão 0.4.0.

**Architecture:** Tokens CSS com canais RGB + `[data-theme]`; sons em WAVs curtos via Web Audio; performance medida por benchmark e corrigida no boot/Home/LRU. O schema `v2` migra `v1` em memória e o frontend acompanha.

**Tech Stack:** Rust 2024, Tauri 2, React 19, TypeScript 6, Vite 8, Web Audio, Python stdlib (`wave`), `magick` opcional.

**Spec:** `docs/superpowers/specs/2026-12-05-marco-5-polimento-design.md`

## Global Constraints

- Linux/Tauri/React atuais; sem Flatpak, gênero, i18n, playtime no `pga.db`, login manager ou Guide no Wayland.
- Nenhuma escrita no `pga.db`; ajustes só em `~/.config/lutris-deck/settings.json` (`0600`), com `.bak`.
- `SETTINGS_VERSION = 2`; `v1` migra em memória; inválido/desconhecido → defaults, sem sobrescrever até o próximo save.
- Paleta clara AA: `--accent #a8431a`, `--text-mute #6f695d`, `--on-accent`, `--dim`; o scrim de papel não serve para modal.
- Tokens por canal RGB: `--bg-rgb`, `--text-rgb`, `--accent-rgb`, etc.; `rgba(var(--*-rgb), alpha)`.
- Arte de fallback (`visual.ts`) continua escura nos dois temas; chrome segue o tema.
- Sons: 4 WAVs, padrão **desligado**, ganchos no App + `focus.ts` + `CoverGrid`; falha de áudio é silenciosa.
- Home: `counts` calculada antes do truncate; instalados/favoritos capam em **24**; continue/recent em 12; “Ver todos” com intent one-shot.
- Capas: LRU por **48 MB + 240 entradas**, chave com variante, `touch` no get.
- Miniaturas em disco só se o benchmark apontar decode como gargalo; nunca no preview.
- Boot: Home pronta com `environment` + `home` + `deckSettings`; `games` carrega em segundo plano.
- Frame inicial da janela GTK continua escuro; a página não pisca (script inline + settings no boot).
- Gate: `cargo test --manifest-path crates/lutris-core/Cargo.toml`,
  `cargo test --manifest-path src-tauri/Cargo.toml`,
  `cargo build --manifest-path src-tauri/Cargo.toml`, `pnpm build`.
- Agentes em paralelo não rodam `git`; o integrador commita.

## Review Focus

1. **Tema claro em todas as telas:** nenhum resto escuro no chrome (modais, busca, toasts, scrollbar, foco) e contraste AA.
2. **Migração v1 → v2 com mapa não-default:** o controle e o comportamento não podem voltar aos defaults.
3. **Sessão só de controle:** sons funcionam sem gesto DOM; se o WebKit bloquear, o fallback Rust entra.
4. **1000+ jogos:** Home não espera `api.games()` inteiro; counts e cap de 24 corretos.
5. **LRU por bytes:** 48 MB/240 entradas, sem flicker ao voltar e chave com variante.

---

## Task 0: Fundação dos ajustes v2 e contrato de tipos (integrador, antes do paralelo)

**Files:**
- Modify: `src-tauri/src/deck_settings.rs`
- Modify: `src/lib/types.ts`, `src/lib/demo.ts`, `src/lib/api.ts`
- Modify: `crates/lutris-core/src/model.rs`
- Test: `src-tauri/src/deck_settings.rs` (`#[cfg(test)]`)

**Interfaces:**
- Produces: `Theme`, `SoundSettings`, `DeckSettings` v2, `DEFAULT_DECK_SETTINGS`, `HomeCounts`, `HomeData.counts`, `LibraryIntent = "installed" | "favorites"`.

- [ ] **Step 1: Teste de migração v1 → v2**

```rust
#[test]
fn migrates_v1_preserving_custom_map_and_behavior() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let v1 = DeckSettingsV1 {
        version: 1,
        controller: ControllerMap {
            confirm: PhysicalButton::East,
            ..default_settings().controller
        },
        behavior: BehaviorSettings {
            confirm_destructive: false,
            reduce_motion: true,
        },
    };
    std::fs::write(&path, serde_json::to_vec(&v1).unwrap()).unwrap();
    let settings = load_from(&path);
    assert_eq!(settings.version, 2);
    assert_eq!(settings.controller.confirm, PhysicalButton::East);
    assert!(settings.behavior.reduce_motion);
    assert_eq!(settings.theme, Theme::Dark);
    assert!(!settings.sounds.enabled);
}
```

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path src-tauri/Cargo.toml migrates_v1`
Expected: FAIL (campos/função inexistentes).

- [ ] **Step 3: Implementar `Theme`, `SoundSettings`, v2 e a migração**

`Theme` com `#[serde(rename_all = "lowercase")]` e `Default = Dark`; `SoundSettings` default `enabled: false`; `DeckSettingsV1` com só `controller`/`behavior`; `load_from` lê `serde_json::Value`, ramifica por versão, migra e **depois** valida; `save_to` grava v2.

- [ ] **Step 4: Testes v2 / v3 / inválido**

v2 round-trip; v3 → defaults; arquivo inválido não é sobrescrito por `load_from`; `.bak` preservado no próximo save.

- [ ] **Step 5: Tipos TS e demo**

`Theme`, `SoundSettings`, `DeckSettings` v2, `DEFAULT_DECK_SETTINGS`; `demoDeckSettings` v2; `isDeckSettings` migra v1 do demo; `HomeCounts` e `HomeData.counts`; `LibraryIntent`.

- [ ] **Step 6: Modelo Rust do Home**

`HomeCounts { continue_playing, recent, installed, favorites }` e `HomeData.counts`; `serde(rename_all = "camelCase")`.

- [ ] **Step 7: Verificar**

Run: `cargo test --manifest-path src-tauri/Cargo.toml` e
`cargo test --manifest-path crates/lutris-core/Cargo.toml`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add src-tauri/src/deck_settings.rs src/lib/types.ts src/lib/demo.ts \
  src/lib/api.ts crates/lutris-core/src/model.rs
git commit -m "feat: add deck settings v2 and home counts contract"
```

---

## Task 1: Tokens, paleta clara e auditoria de cores (Agente A)

**Files:**
- Modify: `src/styles/tokens.css`, `src/styles/base.css`, `src/styles/app.css`
- Modify: `index.html`, `src-tauri/tauri.conf.json`, `src/lib/visual.ts` (comentário)
- Delete: `src/App.css` (boilerplate não importado)

**Interfaces:**
- Consumes: nada da Task 0 (CSS puro).
- Produces: `[data-theme="dark"|"light"]` com canais RGB, aliases e tokens compostos; página aplicável por `document.documentElement.dataset.theme`.

- [ ] **Step 1: Definir canais e tokens em `tokens.css`**

Canais: `--bg-rgb`, `--text-rgb`, `--accent-rgb`, `--ok-rgb`, `--warn-rgb`, `--danger-rgb`, `--shadow-rgb`. Tokens semânticos: `--bg`, `--bg-elevated`, `--surface`, `--surface-2`, `--surface-3`, `--surface-4`, `--control`, `--text`, `--text-dim`, `--text-mute`, `--line`, `--line-strong`, `--accent`, `--accent-soft`, `--accent-deep`, `--on-accent`, `--ok`, `--ok-soft`, `--warn`, `--warn-soft`, `--danger`, `--danger-soft`, `--info`, `--info-soft`, `--dim`, `--backdrop-veil`, `--brightness-backdrop`, `--brightness-hero`, `--brightness-panel`, `--shadow-lift`, `--hero-scrim`, `--backdrop-scrim`. Aliases: `--ink-950/900/850/800/700/600`, `--paper*`, `--ember*`.

- [ ] **Step 2: Aplicar a paleta clara AA**

`--bg #f4efe4`, `--surface #fffdf7`, `--surface-2 #ece5d7`, `--surface-3 #e4dccd`, `--surface-4 #d8cfbf`, `--control #c9bfae`, `--text #1b1a17`, `--text-dim #4f4a41`, `--text-mute #6f695d`, `--accent #a8431a`, `--on-accent #fffaf0`, `--ok #17663f`, `--warn #8a5a00`, `--danger #b3261e`, `--dim rgba(27,26,23,.45)`, `--backdrop-veil rgba(244,239,228,.55)`, `--backdrop-scrim rgba(244,239,228,.62)`, `--hero-scrim rgba(244,239,228,.72)`, `--shadow-lift 0 18px 40px -20px rgba(60,45,25,.35), 0 1px 0 rgba(255,255,255,.6) inset`, `--brightness-backdrop 1.1`. Dark: valores atuais; `--surface-3 #1e232e`, `--surface-4 #151922`, `--control #2a3140`, `--on-accent #180a05`, `--dim rgba(0,0,0,.55)`, `--backdrop-veil rgba(7,8,11,.7)`, `--backdrop-scrim rgba(7,8,11,.55)`, `--hero-scrim rgba(7,8,11,.85)`, `--shadow-lift 0 18px 40px -18px rgba(0,0,0,.92), 0 2px 0 rgba(255,255,255,.04) inset`, `--brightness-backdrop .5`.

- [ ] **Step 3: Migrar os `rgba`/hex do `app.css`**

Substituir cada `rgba(7,8,11,...)`/hex por `rgba(var(--*-rgb), alpha)` ou token composto. Mapear `#180a05` → `var(--on-accent)`, `#ff8e8e` → `var(--danger-soft)`, `#8fe0a4` → `var(--ok-soft)`, `#a9c7ff/#9fc7ff` → `var(--info)`/`var(--info-soft)`, `#f7dda0` → `var(--warn-soft)`. `--ink-600/700/800` viram `--control`/`--surface-3`/`--surface-4` (aliases).

- [ ] **Step 4: Base, scrollbar e seleção**

`base.css`: `color-scheme` por `[data-theme]`, `background`/`color` por tokens, selection com `--on-accent`, scrollbar com `--control`/`--bg`. Nenhum literal escuro.

- [ ] **Step 5: Backdrop/hero/arte**

`app.css`: usar `--backdrop-veil`, `--backdrop-scrim`, `--hero-scrim`, `--brightness-*`; `visual.ts` mantém os 6 gradientes escuros e ganha comentário dizendo que são arte de fallback intencional nos dois temas.

- [ ] **Step 6: `index.html` e `tauri.conf.json`**

Script inline com `try/catch` lendo `localStorage["lutris-deck.theme"]` e validando `"light"|"dark"`; `meta[name=theme-color]` continua; `backgroundColor` vira `#07080b` (token dark).

- [ ] **Step 7: Auditoria**

Run: `grep -nE 'rgba\([0-9]|#[0-9a-fA-F]{3,8}' src/styles/app.css src/styles/base.css`
Expected: nenhum literal de cor (fora de `tokens.css`). `src/lib/visual.ts` é a exceção documentada.

- [ ] **Step 8: Build**

Run: `pnpm build`
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add src/styles index.html src-tauri/tauri.conf.json src/lib/visual.ts
git rm src/App.css
git commit -m "feat: add semantic theme tokens and light palette"
```

---

## Task 2: Sons de navegação (Agente B)

**Files:**
- Create: `scripts/generate_sounds.py`, `public/sounds/focus.wav`, `confirm.wav`, `back.wav`, `error.wav`
- Create: `src/lib/sounds.ts`
- Modify: `src/lib/focus.ts`, `src/components/CoverGrid.tsx`

**Interfaces:**
- Produces: `configure({enabled})`, `unlock()`, `play("focus"|"confirm"|"back"|"error")`, `test()`; `GridHandle.move/page/confirm/context` devolvem `boolean`.

- [ ] **Step 1: Gerar os WAVs**

`python3 scripts/generate_sounds.py` cria 4 PCM 44.1 kHz mono, 20–120 ms, ganho baixo. Verificar: `file public/sounds/*.wav` → WAVE audio.

- [ ] **Step 2: Implementar `sounds.ts`**

`AudioContext` lazy, `decodeAudioData` dos 4 arquivos, `configure` liga/desliga (fecha contexto ao desligar), `play` tenta `resume()` e ignora erros, dedupe de `focus` em 40 ms, `unlock()` em `pointerdown`/`keydown`.

- [ ] **Step 3: Ganchos em `focus.ts` e `CoverGrid.tsx`**

`moveFocus`/`activateActive` tocam `focus`/`confirm` quando devolvem `true`; `GridHandle.move/page/confirm/context` passam a devolver `boolean` e tocam só em mudança/ativação. Não tocar em `context` sem painel.

- [ ] **Step 4: Verificar build**

Run: `pnpm build`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add scripts/generate_sounds.py public/sounds src/lib/sounds.ts \
  src/lib/focus.ts src/components/CoverGrid.tsx
git commit -m "feat: add optional navigation sounds"
```

---

## Task 3: Performance de Home, boot e capas (Agente C)

**Files:**
- Create: `scripts/bench_fixture.py`
- Modify: `src-tauri/src/lib.rs` (`get_home`), `src/components/Home.tsx`, `src/screens/Library.tsx`, `src/components/Cover.tsx`, `src/lib/demo.ts`, `src/lib/api.ts`

**Interfaces:**
- Consumes: `HomeCounts`/`HomeData.counts` (Task 0).
- Produces: `get_home` com counts antes do truncate e cap 24; `Row` com `total`/`onOpenLibrary`; `Library` com `intent?: LibraryIntent` e `onIntentConsumed`; LRU de capas; `?bench=1000` no demo.

- [ ] **Step 1: Fixture de benchmark**

`scripts/bench_fixture.py` cria `data/lutris/{pga.db,coverart,banners,games}` e `config/lutris`, schema lido por `db.rs`, 1000/5000 jogos, favoritos em `categories`/`games_categories`, capas reaproveitadas de JPEGs reais. Rodar com `LUTRIS_DECK_DATA_DIR`, `LUTRIS_DECK_CONFIG_DIR`, `XDG_CACHE_HOME`, `HOME` temporários.

No demo, `?bench=1000` (ou `bench=5000`) expande `demoGames`/as listas para N jogos sintéticos **sem capas**; o preview mede só layout/filtro/rolagem.

- [ ] **Step 2: Medir o baseline antes de mudar o código**

Com a fixture de 1000 e 5000, medir Boot, filtro e frame médio (preview e nativo) e anotar os números. Sem baseline, “antes/depois” não existe.

- [ ] **Step 3: Teste de `home_from_games` com counts**

Extrair a montagem pura de `get_home` para
`fn home_from_games(games: Vec<Game>) -> HomeData` em `src-tauri/src/lib.rs` e testar no `#[cfg(test)]` do mesmo arquivo: 30 instalados e 30 favoritos → `installed.len() == 24`, `favorites.len() == 24`, `counts.installed == 30`, `counts.favorites == 30`, `counts.continue_playing <= 12`.

- [ ] **Step 4: Implementar counts/cap no `get_home`**

`get_home` chama `home_from_games`; calcular totais antes de truncar; `installed_count` continua o total real; `HomeData.counts` preenchido.

- [ ] **Step 5: Home com “24 de N” e “Ver todos”**

`Row` recebe `total` e `onOpenLibrary`; mostra `24 de 30` e botão “Ver todos” quando `total > games.length`. A Home passa `counts.installed`/`counts.favorites` e `onOpenLibrary("installed"|"favorites")`.

- [ ] **Step 6: `Library` com intent one-shot**

Prop `intent?: LibraryIntent` e `onIntentConsumed: () => void`; um efeito aplica o filtro uma vez, **sem** gravar no `localStorage`, chama `onIntentConsumed()` e não reaplica no próximo render.

- [ ] **Step 7: LRU por bytes em `Cover.tsx`**

Substituir o `Map` por LRU com orçamento de 48 MB + 240 entradas, chave `full:path#version`, `touch` no get do `useState` e do `useEffect`, sem limpar `src` já carregado. Expor `__coverCacheStats()` em dev (bytes/entradas) para o benchmark conferir o limite.

- [ ] **Step 8: Verificar**

Run: `cargo test --manifest-path crates/lutris-core/Cargo.toml`,
`cargo test --manifest-path src-tauri/Cargo.toml`, `pnpm build`.
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add scripts/bench_fixture.py src-tauri/src/lib.rs src/components/Home.tsx \
  src/screens/Library.tsx src/components/Cover.tsx
git commit -m "perf: cap home rows and bound cover cache"
```

---

## Task 4: Integração no App e DeckPane (integrador, depois de 0–3)

**Files:**
- Modify: `src/App.tsx`, `src/components/settings/DeckPane.tsx`, `src/components/HintBar.tsx`

**Interfaces:**
- Consumes: Tasks 0–3.
- Produces: boot com `deckSettings`, tema aplicado, sons configurados/engatilhados, `libraryIntent`, controles de Aparência/Som.

- [ ] **Step 1: Boot com settings e tema**

`App.load` passa a esperar `environment` + `home` + `deckSettings`; aplica `documentElement.dataset.theme`, atualiza `meta[name=theme-color]`, grava `localStorage["lutris-deck.theme"]` e configura `sounds` antes de `boot = ready`. `games` carrega em segundo plano; adicionar `gamesLoading` e passar para a `Library`, que mostra estado de carregamento em vez de “biblioteca vazia”. O `onSaved` do `DeckPane` reaplica o tema e reconfigura os sons.

- [ ] **Step 2: Spike de áudio controller-only**

Com `sounds.enabled`, chamar `play("confirm")` sem gesto e verificar `AudioContext.state`. Se ficar `suspended` mesmo após `resume()`, implementar o fallback: `src-tauri/src/audio.rs` com `rodio` (cpal) e um comando `play_sound(kind)`, `sounds.ts` chamando `invoke("play_sound")` quando o Web Audio falhar, e `libasound2-dev` (Ubuntu) / `alsa-lib-devel` (Fedora) no CI. Manter a API pública de `sounds.ts`.

- [ ] **Step 3: Ganchos de som no App**

`back` em todos os handlers de voltar/modal; `error` em `pushToast({tone:"danger"})`; `confirm`/`focus` não duplicam os ganchos de `focus.ts`/`CoverGrid`.

- [ ] **Step 4: `libraryIntent`**

App guarda o intent one-shot, passa `intent` + `onIntentConsumed` para `Library`, limpa após aplicar; “Ver todos” da Home chama `onOpenLibrary("installed"|"favorites")` e navega.

- [ ] **Step 5: DeckPane “Aparência e som”**

Segmented Escuro/Claro, switch “Sons de navegação” (padrão off) e “Testar som”. Atualizar o texto que promete tema/sons no Marco 5.

- [ ] **Step 6: HintBar e textos**

“Marco 5” no rodapé.

- [ ] **Step 7: Verificar**

Run: `pnpm build`, `cargo build --manifest-path src-tauri/Cargo.toml`.
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add src/App.tsx src/components/settings/DeckPane.tsx src/components/HintBar.tsx
git commit -m "feat: wire theme, sounds and library intent into the app"
```

---

## Task 5: Benchmark, docs e release 0.4.0 (integrador)

**Files:**
- Modify: `README.md`, `docs/PLAN.md`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.lock`
- Conditional: `src-tauri/src/lib.rs`, `src/components/Cover.tsx`, `crates/lutris-core/src/thumbs.rs` (se miniaturas)

- [ ] **Step 1: Rodar o benchmark**

Preview `?bench=1000` (layout) e nativo com fixture 1000/5000 (capas/decode/RSS). Registrar antes/depois: Boot, filtro, frame médio, memória.

- [ ] **Step 2: Miniaturas se o gate pedir**

Se o decode/IPC dominar: `read_thumb` com allowlist própria em `~/.cache/lutris-deck/thumbs`, 320×427 q82 via `magick`, hash+mtime nanos, temp+rename, fallback para capa cheia, chave `thumb:path#version`, limite/limpeza. Caso contrário, documentar que não foi necessário.

- [ ] **Step 3: Revisão visual do tema**

Preview e nativo em todas as telas: Home, Biblioteca, Jogo, Ajustes, Adicionar, Runners, Sistema, busca, teclado, modais, toasts, foco e contraste AA. Corrigir o que aparecer.

- [ ] **Step 4: Verificação de sons**

Toggle off não toca; on toca em grade, modais, voltar e erro; “Testar som”; sem console error; sessão só de controle (ou fallback Rust ativo).

- [ ] **Step 5: Docs**

README: tema/sons/perf, como ativar, benchmark reproduzível, números medidos, limites (sem Flatpak/gênero, frame GTK escuro, arte de fallback escura). PLAN: marcar o que entrou/ficou.

- [ ] **Step 6: Versão e gate**

`0.4.0` em `package.json`, `src-tauri/Cargo.toml`, `tauri.conf.json`; gate completo.

- [ ] **Step 7: Commit, tag e release**

Commit único do marco, `git push origin main`, `git tag v0.4.0`, push, CI/Release verdes e assets (AppImage/DEB/RPM) conferidos.

- [ ] **Step 8: Limpeza**

Remover fixtures/temporários de benchmark, garantir `git status` limpo.
