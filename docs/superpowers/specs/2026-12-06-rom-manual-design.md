# ROM manual: fallback de checksum e ampliação do “Adicionar local”

**Data:** 2026-12-06
**Status:** aprovado e implementado em 2026-12-06
**Marco:** pós-0.4.0 / Marco 6

## Problema

O fluxo **Adicionar jogos → Importar ROMs** identifica cada arquivo pelo MD5 e
consulta TOSEC/No-Intro/Redump. Quando o hash não está no catálogo, o helper
`rom_import.py` devolve erro e a ROM não entra na biblioteca. Hoje não há
nenhuma rota para cadastrar essa ROM depois:

- o importador exige hash reconhecido;
- o formulário **Adicionar jogo instalado localmente** só aceita runner `wine`
  ou `linux` e exige um executável;
- jogos de emulador precisam de um runner como `libretro`, `pcsx2` ou `dolphin`
  e de um arquivo de ROM no campo `main_file`/`rom`.

O resultado é que ROMs sem hash conhecido (hacks, traduções, homebrew, plataformas
menos comuns) ficam permanentemente de fora. O usuário pediu três melhorias
relacionadas:

1. cadastro manual quando o checksum falhar;
2. ampliar o “Adicionar local” para jogos de emulador;
3. sugerir a plataforma automaticamente pela extensão do arquivo.

## Revisão contra o Lutris real (2026-12-06)

Conferi o Lutris 0.5.22 instalado e o helper atual:

- `DEFAULT_INSTALLERS` tem **44** plataformas. Quase todas usam
  `game.main_file = "rom"`, mas **`atari-st` usa `game["disk-a"] = "rom"`**.
  O helper precisa substituir **todo** valor `"rom"` dentro de `installer["game"]`,
  não só `main_file`/`rom` (é o que o importador atual faz).
- `add_game` é `lutris.database.games.add_game(**data)` e o importador atual já
  passa `directory=""`, `installed=1`, `installer_slug="<slug>-<runner>"` e
  `configpath`. Para o cadastro manual, usamos `directory=dirname(file)` de
  propósito: o botão “Abrir pasta” da Biblioteca passa a funcionar para a ROM
  cadastrada. O importador por hash continua com `""` (comportamento atual).
- `write_game_config` já grava o YAML em `games/<slug>-<timestamp>.yml`;
  `download_lutris_media` **não** será chamado (sem rede).
- O `ChoiceModal` atual recebe uma lista plana e rola; 44 opções cabem, mas
  precisam ser ordenadas por família/rótulo para não virar uma parede.
- `.rvz` é ambíguo (GameCube **ou** Wii) e não deve sugerir plataforma; `.gdi`
  é Dreamcast e pode ser sugerido.

## Objetivo

Permitir que qualquer ROM seja cadastrada no Lutris pelo Deck, mesmo sem hash
reconhecido, usando os instaladores padrão do próprio Lutris. A sugestão de
plataforma é um atalho; o usuário sempre pode corrigi-la.

## Não-objetivos

- Não calcular nem validar checksum no cadastro manual.
- Não extrair arquivos `.zip`/`.7z`/`.rar`; o caminho do arquivo é referenciado
  como está, igual ao importador atual.
- Não baixar capas automaticamente (`download_lutris_media`) neste fluxo.
- Não alterar a importação por hash que já funciona.
- Não criar uma tela nova de gerenciamento de ROMs. O fallback vive nos fluxos
  existentes.
- Não prometer suporte a plataformas fora de `DEFAULT_INSTALLERS`.

## Abordagens consideradas

### 1. Funil único de “ROM manual” (escolhida)

Criar um único caminho de escrita `add_rom_game`, usado por:

- botão **Adicionar manualmente** nas linhas que falharam na importação;
- modo **ROM/Emulador** dentro do formulário “Adicionar local”.

A lista de plataformas é um snapshot do que o Lutris 0.5.22 suporta, e a
sugestão vem da extensão do arquivo.

**Prós:** um único caminho de backup/rollback, UI consistente, atende os três
pedidos. **Contras:** mexe em core, helper Python, Tauri e React.

### 2. Fallback apenas na importação

Botão manual só nas linhas com erro.

**Prós:** menor esforço. **Contras:** não amplia o “Adicionar local” e obriga a
escanear uma pasta antes de cadastrar uma ROM avulsa.

### 3. Scanner RetroArch automático

Importar pela extensão usando a lógica do Lutris.

**Prós:** zero escolha de plataforma. **Contras:** cobre só os cinco cores de
`RECOMMENDED_CORES`, não atende plataformas obscuras e não deixa corrigir nome.
Serve apenas como inspiração para a sugestão.

## Desenho

### 1. Contratos no core (`crates/lutris-core/src/acquisition.rs`)

Novos tipos serializáveis em `camelCase`:

```rust
pub struct RomPlatform {
    pub id: String,      // chave de DEFAULT_INSTALLERS: "snes", "ps1"...
    pub label: String,   // rótulo pt-BR exibido na UI
    pub runner: String,  // "libretro", "pcsx2", "dolphin"...
}

pub struct RomInspection {
    pub name: String,              // nome sugerido a partir do arquivo
    pub platform: Option<String>,  // sugestão pela extensão
}

pub struct RomManualInput {
    pub file: String,
    pub name: String,
    pub platform: String,
}
```

O helper Python também recebe `platform_label`, derivado de `rom_platforms()` pelo
Rust. Esse rótulo é gravado em `games.platform` para que a Biblioteca e a página
do jogo mostrem “Super Nintendo (SNES)” em vez de “—”. O importador por hash
continua sem gravar `platform`, preservando o comportamento atual. **Limite:**
o Lutris pode recalcular `games.platform` a partir do runner ao salvar a
configuração do jogo; nesse caso o rótulo pt-BR é substituído pela string
canônica do Lutris. A UI mostra o valor que estiver no banco.

`RomImportResult` ganha dois campos opcionais, preenchidos pelo Rust depois do
helper (o Python atual continua devolvendo o mesmo JSON):

```rust
#[serde(default)]
pub suggested_name: Option<String>,
#[serde(default)]
pub suggested_platform: Option<String>,
```

Funções públicas:

- `rom_platforms() -> &'static [RomPlatform]` — tabela estática com as 44
  plataformas de `DEFAULT_INSTALLERS` do Lutris 0.5.22, agrupadas por família e
  com rótulos pt-BR. É a mesma convenção de versão já usada pelo projeto. A
  tabela é um snapshot para a UI; o `DEFAULT_INSTALLERS` do Lutris instalado
  continua sendo a autoridade final na escrita, e uma divergência vira erro
  claro do helper.
- `inspect_rom(path: &Path) -> RomInspection` — nome sugerido + plataforma
  sugerida pela extensão. Sem I/O de rede e sem exigir que o arquivo exista
  (a validação de existência fica no cadastro).
- `add_rom_game(paths, input) -> Result<Game>` — valida, faz backup do `pga.db`,
  chama o helper Python e devolve o jogo recarregado pela `Library`.
- `add_rom_game_with(...)` — parte testável com helper injetado, no mesmo
  padrão de `add_local_game_with`.

A validação em Rust recusa:

- Lutris aberto (`LutrisRunningConfig`);
- arquivo inexistente ou que não seja arquivo comum;
- nome vazio ou que resulte em slug vazio;
- plataforma fora de `DEFAULT_INSTALLERS` (comparada contra `rom_platforms()`).

### 2. Helper Python (`crates/lutris-core/src/rom_add.py`)

Novo script embutido com `include_str!`, separado do importador por hash para
não misturar responsabilidades. Recebe um JSON na linha de comando:

```json
{ "file": "/roms/foo.sfc", "name": "Foo", "platform": "snes", "platform_label": "Super Nintendo (SNES)" }
```

Passos:

1. validar arquivo, nome, slug único e plataforma;
2. `deepcopy(DEFAULT_INSTALLERS[platform])`;
3. percorrer `installer["game"]` e substituir **todo** valor `"rom"` pelo
   caminho do arquivo — cobre `main_file` e o `disk-a` do `atari-st`;
4. `write_game_config(slug, installer)`;
5. `add_game(name, runner=installer["runner"], slug=slug, platform=platform_label,
   directory=os.path.dirname(path), installed=1,
   installer_slug="<slug>-<runner>", configpath)`;
6. imprimir `{ id, slug, name, platform, runner, configpath }` em JSON.

Erros viram `{"error": "..."}` e código de saída 1, como nos helpers atuais.
O script nunca apaga nem move o arquivo da ROM.

### 3. Importação com fallback

`import_roms` continua idêntico para arquivos reconhecidos. Depois de parsear o
JSON do helper, o Rust percorre os resultados e, para cada item com `error`,
preenche `suggested_name` e `suggested_platform` via `inspect_rom`. Isso não
altera o contrato do Python e mantém o lote independente por arquivo.

### 4. Comandos Tauri (`src-tauri/src/lib.rs`)

Três comandos novos, registrados no `invoke_handler`:

- `list_rom_platforms() -> Vec<RomPlatform>`
- `inspect_rom(path: String) -> RomInspection`
- `add_rom_game(state, input: RomManualInput) -> Result<Game>` (spawn_blocking,
  como `add_local_game`).

### 5. Frontend

**Tipos (`src/lib/types.ts`)** e **API (`src/lib/api.ts`)** ganham os contratos
acima, com stubs no modo demo:

- `listRomPlatforms()`
- `inspectRom(path)`
- `addRomGame(input)`

**Novo componente `src/components/addgames/RomManualForm.tsx`** (ou dentro de
`AddGames.tsx`, seguindo o tamanho atual do arquivo):

- botão **Arquivo da ROM** (`api.pickPath(false)`);
- ao escolher, chama `inspectRom` e preenche nome e plataforma sugeridos;
- botão **Nome** com `TextPrompt`;
- botão **Plataforma: <rótulo>** abre `ChoiceModal` com as 44 opções no formato
  `Rótulo · runner`, na mesma ordem do catálogo (`ROM_PLATFORMS`): famílias de
  console (Nintendo, Sony, Sega, Atari, Commodore/Amiga, outros). O modal já
  rola; não há busca nesta versão.
- botão **Adicionar à biblioteca** chama `addRomGame`;
- estados de sucesso/erro usam `onToast` + `onLog`, como os outros formulários.

**Contrato de prefill:** o estado vive no próprio `RomImport` (a lista não é
desmontada). Ao clicar em **Adicionar manualmente**, ele guarda
`manual = { file, name: suggestedName ?? name ?? "", platform: suggestedPlatform ?? platform ?? "" }`
e renderiza o `RomManualForm` em painel/modal com `initial={manual}`. O
`onDone(file, game)` atualiza **aquela linha** para “Importado”, chama
`onLibraryChanged` e limpa `manual`. O modo ROM/Emulador do `LocalGameForm`
renderiza o mesmo componente sem `initial`.

**`LocalGameForm`** ganha um seletor de modo no topo:

- **Jogo instalado** — formulário atual (wine/linux);
- **ROM/Emulador** — renderiza o `RomManualForm`.

O título da linha no hub passa a deixar claro o novo alcance, por exemplo
“Adicionar jogo local ou ROM de emulador”.

**`RomImport`**:

- cada item com `error` ganha o botão **Adicionar manualmente**;
- o clique abre o `RomManualForm` em um painel/modal **sobre a própria lista**,
  já com arquivo, nome e plataforma sugeridos, sem desmontar `RomImport`;
- ao concluir, a linha daquele arquivo é atualizada para “Importado” e o usuário
  pode corrigir a próxima falha sem reescanear a pasta;
- o toast de “nenhuma ROM importada” passa a dizer que é possível cadastrar
  manualmente;
- a lista mostra a sugestão de plataforma quando existir.

### 6. Sugestão de plataforma

Mapa estático extensão → plataforma, apenas para extensões inequívocas:

| Extensões | Plataforma |
|---|---|
| `.nes`, `.fds`, `.unf`, `.unif` | `nes` |
| `.sfc`, `.smc`, `.swc`, `.fig`, `.bs` | `snes` |
| `.gb`, `.gbc`, `.dmg` | `gb` |
| `.gba` | `gba` |
| `.n64`, `.z64`, `.v64` | `n64` |
| `.nds` | `ds` |
| `.md`, `.gen`, `.smd` | `md` |
| `.sms` | `sms` |
| `.gg` | `gg` |
| `.a26` | `atari2600` |
| `.atr`, `.xex` | `atari800` |
| `.lnx` | `lynx` |
| `.j64`, `.jag` | `jaguar` |
| `.adf`, `.adz`, `.dms` | `amiga` |
| `.msa`, `.stx` | `atari-st` |
| `.ws` | `wonderswan` |
| `.wsc` | `wonderswancolor` |
| `.cpr` | `gx4000` |
| `.tap`, `.tzx` | `spectrumcass` |
| `.prg` | `c64prg` |
| `.g64` | `c64g64` |
| `.col` | `colecovision` |
| `.gcm` | `gamecube` |
| `.wbfs` | `wii` |
| `.gdi` | `dc` |
| `.nsp`, `.xci` | `switch` |
| `.3do` | `3do` |
| `.cso` | `psp` |

Extensões ambíguas (`.iso`, `.bin`, `.cue`, `.chd`, `.rvz`, `.zip`, `.7z`,
`.rar`, `.dsk`, `.st`) não geram sugestão; o usuário escolhe na lista. O nome
sugerido é o nome do arquivo sem extensão, sem o trecho entre parênteses/colchetes
final e com `_`/`.` convertidos em espaço. É só um rascunho: o campo é editável.

### 7. Segurança e limites

- Toda escrita continua restrita a `add_rom_game`, com Lutris fechado, backup
  `0600` do `pga.db`, fsync e rollback em erro, exatamente como
  `add_local_game`/`import_roms`.
- O helper usa apenas módulos do Lutris (`DEFAULT_INSTALLERS`,
  `write_game_config`, `add_game`); o Deck não reimplementa o schema.
- O caminho da ROM é apenas referenciado; nunca é movido, renomeado ou apagado.
- Nenhum download ou acesso à rede no cadastro manual.
- Slug duplicado devolve erro claro e não altera o banco.

## Critérios de aceite

1. Uma pasta com ROMs reconhecidas e não reconhecidas importa as reconhecidas
   como hoje; as demais aparecem com erro e com o botão **Adicionar
   manualmente**.
2. Cadastrar manualmente uma ROM sem hash cria o jogo, o YAML e o registro no
   `pga.db`, e ele aparece na Biblioteca com a plataforma legível (ex.: “Super
   Nintendo (SNES)”).
3. O modo **ROM/Emulador** do “Adicionar local” permite cadastrar uma ROM sem
   passar pela importação.
4. Depois de cadastrar uma ROM que falhou, a lista de resultados da importação
   continua disponível para corrigir as demais falhas sem reescanear a pasta.
5. A plataforma é sugerida pela extensão quando inequívoca e pode ser trocada
   na lista das 44 plataformas.
6. Nome vazio, arquivo inexistente, plataforma inválida e slug duplicado são
   recusados com mensagem clara.
7. Lutris aberto bloqueia o cadastro e o `pga.db` não é tocado.
8. `pnpm build`, testes do `lutris-core`, testes do `src-tauri` e checagem de
   formatação passam.

## Estratégia de testes

- **Rust (unitários):** sugestão por extensão (casos inequívocos e ambíguos,
  incluindo `.rvz` sem sugestão e `.gdi` → `dc`), limpeza do nome sugerido,
  lista de plataformas sem duplicatas (44) e presença de `atari-st`, validação
  de entrada e rollback com helper falso (mesmo padrão de `add_local_game_with`).
- **Python:** validar o contrato do helper com uma chamada real apenas em smoke
  manual, com Lutris fechado e XDG temporário; incluir um caso `atari-st` para
  conferir que o helper troca `disk-a` (não só `main_file`) e grava
  `directory=dirname(rom)`. O CI cobre o contrato pelo lado Rust com helper
  injetado.
- **Frontend:** `pnpm build` (tsc + vite). Verificação manual no preview: fluxo
  de importação com falha → cadastro manual; modo ROM/Emulador; troca de
  plataforma; estados de erro; prefill preservado ao corrigir várias ROMs.
- **Smoke real:** com Lutris fechado, cadastrar uma ROM pequena (idealmente uma
  que use `main_file` e outra `atari-st`/`disk-a`) e conferir a entrada em
  `pga.db`, o YAML em `games/` e a abertura pela Biblioteca.
