import type { ControllerMap, PhysicalButton } from "./types";

export const PHYSICAL_LABELS: Record<PhysicalButton, string> = {
  south: "Sul (A/✕)",
  east: "Leste (B/○)",
  north: "Norte (X/△)",
  west: "Oeste (Y/□)",
  start: "Start",
  select: "Select/View",
  lb: "LB/L1",
  rb: "RB/R1",
  lt: "LT/L2",
  rt: "RT/R2",
};

export const ACTION_LABELS: Record<keyof ControllerMap, string> = {
  confirm: "Confirmar",
  back: "Voltar",
  context: "Contexto",
  secondary: "Secundário",
  menu: "Menu",
  view: "Visualizar",
  lb: "Seção anterior (LB)",
  rb: "Próxima seção (RB)",
  lt: "Página acima (LT)",
  rt: "Página abaixo (RT)",
};

export function physicalForAction(
  controller: ControllerMap | null | undefined,
  action: keyof ControllerMap,
): PhysicalButton | undefined {
  return controller?.[action];
}
