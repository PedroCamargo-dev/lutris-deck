/**
 * Arte de fallback intencionalmente escura nos dois temas: sem capa, o
 * gradiente e o monograma funcionam como um pôster, não como chrome. Por isso
 * estas cores não seguem os tokens de tema (exceção documentada na auditoria).
 */
const palettes: Array<[string, string]> = [
  ["#2b1a12", "#7c3d20"],
  ["#0f2027", "#2c5364"],
  ["#1d2a1a", "#4d6b3a"],
  ["#2a1f14", "#6b4a2a"],
  ["#101a2a", "#2f4b6e"],
  ["#2a1414", "#6e2f2f"],
];

export function gradientFor(seed: string): string {
  let hash = 0;
  for (const character of seed) {
    hash = (hash * 31 + character.charCodeAt(0)) >>> 0;
  }
  const [from, to] = palettes[hash % palettes.length];
  return `linear-gradient(150deg, ${from} 0%, ${to} 100%)`;
}

export function initials(name: string): string {
  const words = name
    .replace(/[^\p{L}\p{N} ]/gu, "")
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 0) return "?";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return `${words[0][0]}${words[1][0]}`.toUpperCase();
}

/**
 * Um banner de verdade é largo (460x215 no Lutris). Quando não existe, o
 * backend devolve a capa retrato no campo do banner; nesse caso ela não pode
 * ser usada como fundo panorâmico, só como arte desfocada + card nítido.
 */
export function hasWideBanner(game: {
  bannerPath: string | null;
  coverPath: string | null;
}): boolean {
  return Boolean(game.bannerPath && game.bannerPath !== game.coverPath);
}
