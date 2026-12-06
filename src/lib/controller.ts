import { t } from "./i18n";
import type { ControllerMap, PhysicalButton } from "./types";

const PHYSICAL_KEYS: Record<PhysicalButton, Parameters<typeof t>[0]> = {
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

const ACTION_KEYS: Record<keyof ControllerMap, Parameters<typeof t>[0]> = {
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

export function physicalLabel(button: PhysicalButton): string {
  return t(PHYSICAL_KEYS[button]);
}

export function actionLabel(action: keyof ControllerMap): string {
  return t(ACTION_KEYS[action]);
}

export function physicalForAction(
  controller: ControllerMap | null | undefined,
  action: keyof ControllerMap,
): PhysicalButton | undefined {
  return controller?.[action];
}
