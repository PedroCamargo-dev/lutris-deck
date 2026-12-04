import type { GlyphButton, GlyphFamily, PhysicalButton } from "../lib/types";

const letters: Partial<Record<GlyphButton, string>> = {
  confirm: "A",
  back: "B",
  context: "X",
  secondary: "Y",
};

const keyboard: Record<GlyphButton, string> = {
  confirm: "Enter",
  back: "Esc",
  context: "X",
  secondary: "Y",
  menu: "F10",
  view: "Tab",
  lb: "Q",
  rb: "E",
  lt: "1",
  rt: "3",
};

const shoulders: Record<GlyphFamily, Partial<Record<GlyphButton, string>>> = {
  xbox: { lb: "LB", rb: "RB", lt: "LT", rt: "RT", menu: "START", view: "VIEW" },
  playstation: { lb: "L1", rb: "R1", lt: "L2", rt: "R2", menu: "OPTIONS", view: "SHARE" },
  switch: { lb: "L", rb: "R", lt: "ZL", rt: "ZR", menu: "+", view: "−" },
  generic: { lb: "LB", rb: "RB", lt: "LT", rt: "RT", menu: "START", view: "VIEW" },
  keyboard: { lb: "Q", rb: "E", lt: "1", rt: "3", menu: "F10", view: "Tab" },
};

const physicalAction: Record<PhysicalButton, GlyphButton> = {
  south: "confirm",
  east: "back",
  north: "context",
  west: "secondary",
  start: "menu",
  select: "view",
  lb: "lb",
  rb: "rb",
  lt: "lt",
  rt: "rt",
};

export function Glyph({
  button,
  family,
  size = "md",
  physical,
}: {
  button: GlyphButton;
  family: GlyphFamily;
  size?: "sm" | "md";
  physical?: PhysicalButton;
}) {
  const base = `glyph glyph--${size}`;
  const effective =
    family === "keyboard" ? button : physical ? physicalAction[physical] : button;

  if (effective === "lb" || effective === "rb" || effective === "lt" || effective === "rt" || effective === "menu" || effective === "view") {
    return <span className={`${base} glyph--wide`}>{shoulders[family][effective] ?? effective.toUpperCase()}</span>;
  }

  if (family === "keyboard") {
    return <kbd className={`${base} glyph--key`}>{keyboard[effective]}</kbd>;
  }

  if (family === "playstation") {
    return (
      <span className={`${base} glyph--ps`} aria-hidden="true">
        <PlayStationShape button={effective} />
      </span>
    );
  }

  const letter = letters[effective] ?? "?";
  const tone =
    effective === "confirm"
      ? "a"
      : effective === "back"
        ? "b"
        : effective === "context"
          ? "x"
          : "y";

  return (
    <span className={`${base} glyph--pad glyph--${family} glyph--tone-${tone}`} aria-hidden="true">
      {letter}
    </span>
  );
}

function PlayStationShape({ button }: { button: GlyphButton }) {
  return (
    <svg viewBox="0 0 20 20" className="glyph__svg">
      {button === "confirm" && <path d="M5 5l10 10M15 5L5 15" />}
      {button === "back" && <circle cx="10" cy="10" r="6" />}
      {button === "context" && <rect x="4.5" y="4.5" width="11" height="11" rx="1.4" />}
      {button === "secondary" && <path d="M10 4.2 16 16.4H4z" />}
    </svg>
  );
}
