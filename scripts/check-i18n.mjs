#!/usr/bin/env node
// Gate de i18n: impede texto de UI em português fora do dicionário.
// Não tenta ser um parser completo; cobre os dois casos que importam:
// texto JSX e atributos visíveis.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const ROOT = new URL("..", import.meta.url).pathname;
const SRC = join(ROOT, "src");
const I18N = join(SRC, "lib/i18n.ts");

const PORTUGUESE =
  /[áàâãéêíóôõúüçÁÀÂÃÉÊÍÓÔÕÚÜÇ]|\b(Não|Sim|Voltar|Abrir|Fechar|Salvar|Cancelar|Adicionar|Remover|Instalar|Baixar|Tentar|Verificar|Recarregar|Atividade|Biblioteca|Sistema|Ajustes|Jogo|Jogos|Nenhum|Nenhuma|Todas|Todos|Cliente|Versão|Instalad[oa]|Configurad[oa]|Indisponível|Escolha|Preencha|Informe|Abra|Feche|Selecione|Copie|Cole|Execute|Crie|Defina|Confirme|Remova|Apague|Limpe|Mova|Baixe|Encerre|Volte)\b/;
const TEXT_NODE = />\s*([^<>{}]*[A-Za-zÀ-ú][^<>{}]*?)\s*</g;
const ATTRS =
  /\b(aria-label|title|placeholder|message|confirmLabel|cancelLabel|label|detail|subtitle|pathNote)="([^"]*)"/g;

function files(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory()
      ? files(path)
      : path.endsWith(".tsx")
        ? [path]
        : [];
  });
}

const problems = [];
for (const file of files(SRC)) {
  if (file === I18N) continue;
  const source = readFileSync(file, "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/^\s*\/\/.*$/gm, "");
  const text = source;
  for (const match of text.matchAll(TEXT_NODE)) {
    const value = match[1].replace(/\s+/g, " ").trim();
    if (PORTUGUESE.test(value)) {
      problems.push(`${relative(ROOT, file)}: texto JSX "${value}"`);
    }
  }
  for (const match of text.matchAll(ATTRS)) {
    if (PORTUGUESE.test(match[2])) {
      problems.push(`${relative(ROOT, file)}: atributo ${match[1]}="${match[2]}"`);
    }
  }
}

if (problems.length > 0) {
  console.error("Texto de UI fora do dicionário i18n:\n");
  for (const problem of [...new Set(problems)]) console.error(`- ${problem}`);
  process.exit(1);
}
console.log("i18n ok: nenhum texto de UI em português fora do dicionário.");
