#!/usr/bin/env python3
"""Gera os avisos sonoros curtos de navegação do Deck (somente stdlib).

Os arquivos são PCM 16-bit, mono, 44.1 kHz, com envelope suave e ganho baixo.
Rode ``python3 scripts/generate_sounds.py`` para recriá-los em
``public/sounds``.
"""

from __future__ import annotations

import math
import struct
import wave
from dataclasses import dataclass
from pathlib import Path

RATE = 44_100
OUT_DIR = Path(__file__).resolve().parent.parent / "public" / "sounds"
TWO_PI = 2.0 * math.pi


@dataclass
class Voice:
    """Um seno com deslize linear de frequência e fase acumulada."""

    start_hz: float
    end_hz: float
    gain: float
    phase: float = 0.0

    def sample(self, progress: float) -> float:
        frequency = self.start_hz + (self.end_hz - self.start_hz) * progress
        self.phase += TWO_PI * frequency / RATE
        return self.gain * math.sin(self.phase)


def envelope(index: int, total: int, attack: float, release: float) -> float:
    """Ataque/queda em meia-cosseno para não estalar no início e no fim."""
    t = index / RATE
    duration = total / RATE
    if attack > 0.0 and t < attack:
        return 0.5 - 0.5 * math.cos(math.pi * (t / attack))
    remaining = duration - t
    if release > 0.0 and remaining < release:
        return 0.5 - 0.5 * math.cos(math.pi * (max(0.0, remaining) / release))
    return 1.0


def render(
    duration: float,
    voices: list[Voice],
    peak: float,
    attack: float,
    release: float,
) -> bytes:
    total = max(1, round(duration * RATE))
    span = max(1, total - 1)
    frames = bytearray()
    for index in range(total):
        value = sum(voice.sample(index / span) for voice in voices)
        value *= envelope(index, total, attack, release) * peak
        value = max(-1.0, min(1.0, value))
        frames += struct.pack("<h", round(value * 32767))
    return bytes(frames)


def build(
    name: str,
    duration: float,
    voices: list[Voice],
    peak: float,
    attack: float,
    release: float,
) -> None:
    path = OUT_DIR / f"{name}.wav"
    data = render(duration, voices, peak, attack, release)
    with wave.open(str(path), "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(RATE)
        wav.writeframes(data)
    print(f"{path.relative_to(OUT_DIR.parent.parent)}: {duration * 1000:.0f} ms")


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    # Foco: tick curto e agudo, quase um clique.
    build(
        "focus",
        0.045,
        [Voice(900.0, 980.0, 0.75), Voice(1800.0, 1960.0, 0.15)],
        peak=0.16,
        attack=0.003,
        release=0.014,
    )

    # Confirmar: quinta ascendente, curta e limpa.
    build(
        "confirm",
        0.090,
        [Voice(523.25, 783.99, 0.70), Voice(1046.50, 1567.98, 0.18)],
        peak=0.17,
        attack=0.004,
        release=0.030,
    )

    # Voltar: a mesma quinta, descendo.
    build(
        "back",
        0.075,
        [Voice(783.99, 523.25, 0.72), Voice(1567.98, 1046.50, 0.16)],
        peak=0.15,
        attack=0.004,
        release=0.025,
    )

    # Erro: batida grave e levemente áspera, sem agredir.
    build(
        "error",
        0.120,
        [
            Voice(220.0, 200.0, 0.55),
            Voice(233.08, 212.0, 0.30),
            Voice(110.0, 100.0, 0.20),
        ],
        peak=0.16,
        attack=0.005,
        release=0.040,
    )


if __name__ == "__main__":
    main()
