import { play } from "./sounds";
import type { Dir } from "./types";

const FOCUSABLE = "[data-focusable]";

function isVisible(element: HTMLElement): boolean {
  if (element.hasAttribute("disabled")) return false;
  if (element.getAttribute("aria-hidden") === "true") return false;
  if (element.closest("[inert]")) return false;
  if (element.closest("[data-focus-scope='off']")) return false;
  const rects = element.getClientRects();
  if (rects.length === 0) return false;
  const style = window.getComputedStyle(element);
  return style.visibility !== "hidden" && style.display !== "none";
}

export function focusableElements(root: ParentNode = document): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(isVisible);
}

export function prefersReducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function focusElement(element: HTMLElement): void {
  element.focus({ preventScroll: true });
  element.scrollIntoView({
    block: "nearest",
    inline: "nearest",
    behavior: prefersReducedMotion() ? "auto" : "smooth",
  });
}

export function focusFirst(selector = FOCUSABLE): boolean {
  const first = Array.from(document.querySelectorAll<HTMLElement>(selector)).find(isVisible);
  if (!first) return false;
  focusElement(first);
  return true;
}

/**
 * Navegação espacial por DOM: acha o melhor candidato na direção pedida.
 * Usada pelo topo, hero, fileiras e painéis. O grid tem navegação própria
 * (virtualizada por índice), mas cai aqui quando o foco sai dele.
 */
export function moveFocus(direction: Dir, root: ParentNode = document): boolean {
  const nodes = focusableElements(root);
  if (nodes.length === 0) return false;

  const active = document.activeElement as HTMLElement | null;
  if (!active || !nodes.includes(active)) {
    focusElement(nodes[0]);
    play("focus");
    return true;
  }

  const current = active.getBoundingClientRect();
  const cx = current.left + current.width / 2;
  const cy = current.top + current.height / 2;

  let best: HTMLElement | null = null;
  let bestScore = Number.POSITIVE_INFINITY;

  for (const node of nodes) {
    if (node === active) continue;
    const rect = node.getBoundingClientRect();
    const x = rect.left + rect.width / 2;
    const y = rect.top + rect.height / 2;
    const dx = x - cx;
    const dy = y - cy;

    let primary: number;
    let cross: number;
    switch (direction) {
      case "right":
        if (dx < 8) continue;
        primary = dx;
        cross = Math.abs(dy);
        break;
      case "left":
        if (dx > -8) continue;
        primary = -dx;
        cross = Math.abs(dy);
        break;
      case "down":
        if (dy < 8) continue;
        primary = dy;
        cross = Math.abs(dx);
        break;
      case "up":
        if (dy > -8) continue;
        primary = -dy;
        cross = Math.abs(dx);
        break;
    }

    // Prefere alinhamento: 1px fora do eixo pesa ~2.4px no eixo principal.
    const score = primary + cross * 2.4;
    if (score < bestScore) {
      bestScore = score;
      best = node;
    }
  }

  if (!best) return false;
  focusElement(best);
  play("focus");
  return true;
}

export function activeFocusable(): HTMLElement | null {
  const active = document.activeElement;
  if (
    active instanceof HTMLElement &&
    active.matches(FOCUSABLE) &&
    !active.closest("[inert]")
  ) {
    return active;
  }
  return null;
}

export function activateActive(): boolean {
  const active = activeFocusable();
  if (!active) return false;
  active.click();
  play("confirm");
  return true;
}

export function scrollPage(direction: "up" | "down"): void {
  const scroller = document.querySelector<HTMLElement>("[data-scroll-root]");
  if (!scroller) return;
  scroller.scrollBy({
    top: direction === "down" ? scroller.clientHeight * 0.82 : -scroller.clientHeight * 0.82,
    behavior: prefersReducedMotion() ? "auto" : "smooth",
  });
}
