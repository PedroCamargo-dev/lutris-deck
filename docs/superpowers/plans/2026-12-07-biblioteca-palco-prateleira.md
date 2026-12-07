# Biblioteca — palco + prateleira Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans. Steps use checkbox (`- [x]`) syntax.

**Goal:** Transformar somente a Biblioteca em palco full-bleed com prateleira horizontal, play direto e painel IGDB, preservando filtros, busca, estados e o resto do app.

**Architecture:** `Library` passa a compor `LibraryToolbar`, `LibraryShelf` (horizontal virtualizada, handle de navegação), `LibraryStage` (arte/fundo, ações) e `IgdbDetailsPanel`. O `App` guarda a seleção, desliga o `Backdrop` só em `library` e passa `onPlay`. O core ganha `igdb::details` (resumo/nota/imagens por jogo, cache de metadados); imagens IGDB são remotas HTTPS na v1.

**Tech Stack:** Rust 2024, Tauri 2, React 19, TypeScript 6, Lucide 1.8.

**Spec:** `docs/superpowers/specs/2026-12-07-biblioteca-palco-prateleira-design.md`

## Global Constraints

- Só a Biblioteca muda; `App` só ganha a seleção, a condição do `Backdrop` e `onPlay`.
- Tela fixa, sem scroll vertical; validar **1280×800** e **1920×1080**.
- Palco usa `bannerPath ?? coverPath` local; sem download automático de arte IGDB. Sem arte: gradiente + monograma.
- A/Enter joga se instalado; não instalado abre Detalhes. X/Context abre Detalhes. Nenhuma ação nova no controle.
- IGDB: estados `found/not_found/unavailable`; match exige ano igual (quando conhecido) e similaridade de nome ≥0,6; cache de metadados com TTL (30 dias; negativo 7).
- Painel IGDB é informativo; imagens não clicáveis, fora do grafo de foco.
- Banner de gêneros vira seção do painel **Filtros**; toolbar mostra indicador discreto.
- Sem “updates”/amigos falsos; sem escrita no `pga.db`.
- Gate: `cargo test` core/Tauri + `pnpm build` + `pnpm check:i18n`.
- Versão **0.13.0**.

## Review Focus

1. **1280×800:** topbar + toolbar + prateleira + palco + hint bar cabem sem scroll vertical; painel não cobre ações.
2. **Seleção:** abrir Detalhes do 20º jogo e voltar mantém o jogo; filtro que remove o selecionado cai no primeiro.
3. **Play:** A em instalado lança; A em não instalado abre Detalhes; hint muda.
4. **Fundo:** `Backdrop` global não aparece na Biblioteca; palco não duplica imagem.
5. **IGDB:** sem credencial/erro não quebra a Biblioteca; match errado não mostra resumo de outro jogo.
6. **Prateleira:** 1000 jogos, foco/scroll e setas; sem renderizar 1000 capas.

---

## Task 0: IGDB details no core + comando

**Files:**
- Modify: `crates/lutris-core/src/igdb.rs`, `src-tauri/src/lib.rs`
- Test: `crates/lutris-core/src/igdb.rs` (unit) ou `tests/igdb.rs`

**Interfaces:**
```rust
pub struct IgdbDetails {
  pub state: IgdbDetailsState, // found | not_found | unavailable
  pub igdb_id: Option<i64>,
  pub summary: Option<String>,
  pub rating: Option<f64>,
  pub aggregated_rating: Option<f64>,
  pub release_year: Option<i64>,
  pub artwork: Option<String>,
  pub screenshots: Vec<String>,
}
pub fn details(name: &str, year: Option<i64>, slug: &str, cache_dir: &Path)
    -> Result<IgdbDetails>;
```

- [x] **Step 1: Testes puros** de normalização de nome, similaridade ≥0,6, ano exato, `not_found` e cache/versionamento.
- [x] **Step 2: Implementar** query `search "name"; fields name,summary,rating,aggregated_rating,first_release_date,artworks.url,screenshots.url; limit 10;` com a mesma tolerância de token do `find_cover` (melhorada para similaridade) e cache JSON `0600` em `deck_cache_dir()/igdb/details/<slug>.json` (30d/7d).
- [x] **Step 3: Tauri** `get_igdb_details(game_id)` resolve o jogo no `Library` (leitura) e chama o core; registra.
- [x] **Step 4: Rodar** testes do core/Tauri.
- [x] **Step 5: Commit** `feat: add igdb details metadata`.

---

## Task 1: Tipos, API e demo

**Files:** `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/demo.ts` (se necessário).

- [x] Tipos `IgdbDetailsState`, `IgdbDetails`; `api.igdbDetails(gameId)`; demo devolve `unavailable` ou um detalhe sintético sem rede.
- [x] `pnpm build`; commit `feat: expose igdb details to the ui`.

---

## Task 2: `LibraryShelf` horizontal virtualizada

**Files:** Create `src/components/LibraryShelf.tsx`, `src/components/LibraryShelf.css`? (usar `app.css`), modify `src/lib/types.ts`? Handle type.
- Interface igual ao `GridHandle`: `move/page/confirm/context/focusFirst/focusCurrent/blur/focusedGame`.
- Props: games, selectedId, resetKey, onSelect, onPlay, onDetails.
- Janela de itens (visíveis + 4 de cada lado); scroll horizontal suave; capa 3:4; anel de foco; clique seleciona, duplo clique/Play inicia.
- [x] Implementar; [ ] preview com `?bench=1000`; [ ] commit.

---

## Task 3: Biblioteca — toolbar, palco, painel e App

**Files:** `src/screens/Library.tsx`, `src/App.tsx`, `src/components/HintBar.tsx`, `src/components/GamePage.tsx`? (não), `src/lib/types.ts`.
- `Library` props ganham `selectedId`, `onSelect`, `onPlay`; remove CoverGrid; mantém prefs/filtros/busca/gêneros.
- `LibraryToolbar`: Biblioteca, contagem, Buscar, Adicionar, Filtros (modal com os controles atuais + gêneros). Filtros no modal; chips instalados/favoritos na toolbar.
- `LibraryStage`: fundo full-bleed (Cover), título/meta/chips, Jogar/Detalhes/Abrir no Lutris; painel IGDB (Sobre/nota/screenshots remotas) com fallback local.
- `App`: `librarySelection`, esconder `<Backdrop>` em `route === "library"`, passar `onPlay`/`onSelect`, hint bar com “Jogar/Detalhes”, restaurar seleção ao voltar.
- [x] Implementar; [ ] build; [ ] preview 1280×800 e 1920×1080; [ ] commit.

---

## Task 4: Polimento e estados

- [x] Vazio, filtro sem resultado, IGDB loading/not_found/unavailable, jogo não instalado, reduced motion.
- [x] Foco/scroll da prateleira; nenhum overflow vertical; painel não cobre hint bar.
- [x] Gate `cargo test`, `pnpm build`, `pnpm check:i18n`.
- [x] Commit `polish: finish library stage`.

---

## Task 5: Docs, versão e release 0.13.0

- [x] README/PLAN/DESIGN atualizados; versão 0.13.0.
- [x] Smoke real: abrir Biblioteca, navegar, jogar, voltar, filtros, IGDB, `pga.db` intacto.
- [x] Commit, push, tag `v0.13.0`, CI/Release verdes, assets.
