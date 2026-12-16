/**
 * Fingerprint pattern drawn as concentric broken arcs (decoration only, never mirrored).
 * Pure SVG, no image file, so it is self-hosted by construction.
 */
const RINGS = 9;

function arc(cx: number, cy: number, rx: number, ry: number, fromDeg: number, toDeg: number): string {
  const rad = (deg: number): number => (deg * Math.PI) / 180;
  const x1 = cx + rx * Math.cos(rad(fromDeg));
  const y1 = cy + ry * Math.sin(rad(fromDeg));
  const x2 = cx + rx * Math.cos(rad(toDeg));
  const y2 = cy + ry * Math.sin(rad(toDeg));
  const large = toDeg - fromDeg > 180 ? 1 : 0;
  return `M${x1.toFixed(1)} ${y1.toFixed(1)}A${rx} ${ry} 0 ${large} 1 ${x2.toFixed(1)} ${y2.toFixed(1)}`;
}

/** Each ring is split into two arcs with a gap that wanders, like ridges in a print. */
const PATHS: string[] = Array.from({ length: RINGS }, (_, i) => {
  const rx = 6 + i * 4.2;
  const ry = 8 + i * 5;
  const gapAt = 60 + ((i * 47) % 140);
  const gap = 18 + (i % 3) * 8;
  const start = i < 2 ? 0 : 160 + (i % 2) * 15;
  const end = i < 2 ? 359 : 380 + (i % 3) * 10;
  return [arc(50, 54, rx, ry, start, start + gapAt), arc(50, 54, rx, ry, start + gapAt + gap, end)].join('');
});

export function Fingerprint() {
  return (
    <svg className="fingerprint" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
      {PATHS.map((d) => (
        <path key={d} d={d} fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
      ))}
    </svg>
  );
}
