/*
 * Pure layout helpers for the hand-drawn SVG charts (ADR-0006). They place server numbers on screen;
 * they never compute pay.
 */

/** Smallest "nice" axis maximum >= value: 1, 2, 2.5 or 5 times a power of ten (0 stays 0). */
export function niceMax(value: number): number {
  if (!(value > 0)) {
    return 0;
  }
  const power = 10 ** Math.floor(Math.log10(value));
  for (const step of [1, 2, 2.5, 5, 10]) {
    const candidate = step * power;
    if (candidate >= value) {
      return candidate;
    }
  }
  return 10 * power;
}

/** Evenly spaced tick values from 0 to max inclusive (`count` intervals); [0] when max is 0. */
export function ticks(max: number, count: number): number[] {
  if (max <= 0 || count < 1) {
    return [0];
  }
  return Array.from({ length: count + 1 }, (_, i) => (max * i) / count);
}

/** Maps a value in [0, max] to a length in [0, size]; 0 when max is 0. Clamped. */
export function scaleLinear(value: number, max: number, size: number): number {
  if (max <= 0) {
    return 0;
  }
  return Math.min(size, Math.max(0, (value / max) * size));
}

export interface Band {
  readonly start: number;
  readonly width: number;
}

/**
 * Splits `size` into `count` equal bands with `gap` (0..1 of a band) left empty, split on both sides.
 * Band 0 is at coordinate 0: callers draw time axes oldest first, left to right, even in RTL.
 */
export function bands(count: number, size: number, gap: number): Band[] {
  if (count <= 0) {
    return [];
  }
  const step = size / count;
  const width = step * (1 - gap);
  return Array.from({ length: count }, (_, i) => ({ start: i * step + (step - width) / 2, width }));
}

/** Share of `value` in `max` as a CSS percentage in 0..100 (bar lengths); 0 when max is 0. */
export function percentOf(value: number, max: number): number {
  return max > 0 ? Math.min(100, Math.max(0, (value / max) * 100)) : 0;
}
