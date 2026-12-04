import type { GlyphButton, GlyphFamily } from "../lib/types";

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

export function Glyph({
  button,
  family,
  size = "md",
}: {
  button: GlyphButton;
  family: GlyphFamily;
  size?: "sm" | "md";
}) {
  const base = `glyph glyph--${size}`;

  if (button === "lb" || button === "rb" || button === "lt" || button === "rt" || button === "menu" || button === "view") {
    return <span className={`${base} glyph--wide`}>{shoulders[family][button] ?? button.toUpperCase()}</span>;
  }

  if (family === "keyboard") {
    return <kbd className={`${base} glyph--key`}>{keyboard[button]}</kbd>;
  }

  if (family === "playstation") {
    return (
      <span className={`${base} glyph--ps`} aria-hidden="true">
        <PlayStationShape button={button} />
      </span>
    );
  }

  const letter = letters[button] ?? "?";
  const tone =
    button === "confirm"
      ? "a"
      : button === "back"
        ? "b"
        : button === "context"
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
