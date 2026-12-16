// @ts-check
/**
 * Generates the PWA icons in public/icons/ with Node built-ins only (no image library,
 * no external assets). Run with `pnpm icons`; outputs are committed.
 *
 * Design: a blue tile with white concentric open arcs (a simple fingerprint-like mark).
 * It contains no direction, so it is not mirrored for RTL.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deflateSync } from 'node:zlib';

const BG = [0x0b, 0x5c, 0xad];
const FG = [0xff, 0xff, 0xff];
const SUPERSAMPLE = 4;
/** Ring radii and stroke as fractions of the tile size; gap is the open part at the bottom. */
const RINGS = [0.08, 0.15, 0.22, 0.29];
const STROKE = 0.04;
const GAP_RADIANS = 0.9;

/** CRC-32 for PNG chunks. */
const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

/** @param {Buffer} buf */
function crc32(buf) {
  let c = 0xffffffff;
  for (const byte of buf) c = (CRC_TABLE[(c ^ byte) & 0xff] ?? 0) ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** @param {string} type @param {Buffer} data */
function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

/**
 * Coverage of the foreground mark at a point, in tile units (0..1).
 * @param {number} x @param {number} y @param {number} scale  mark scale (1 = normal, <1 for maskable safe zone)
 */
function isMark(x, y, scale) {
  const dx = x - 0.5;
  const dy = y - 0.5;
  const r = Math.hypot(dx, dy) / scale;
  // Angle measured from straight down; the gap is centred at the bottom.
  const angleFromDown = Math.abs(Math.atan2(dx, dy));
  for (const [i, ring] of RINGS.entries()) {
    if (Math.abs(r - ring) <= STROKE / 2) {
      const gap = i === 0 ? 0 : GAP_RADIANS;
      return angleFromDown > gap / 2;
    }
  }
  return false;
}

/**
 * @param {number} size @param {{ rounded: boolean, markScale: number }} opts
 * @returns {Buffer} PNG bytes (RGBA)
 */
function renderPng(size, opts) {
  const radius = opts.rounded ? 0.2 : 0;
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let py = 0; py < size; py += 1) {
    raw[py * (size * 4 + 1)] = 0; // filter: none
    for (let px = 0; px < size; px += 1) {
      let fg = 0;
      let inside = 0;
      for (let sy = 0; sy < SUPERSAMPLE; sy += 1) {
        for (let sx = 0; sx < SUPERSAMPLE; sx += 1) {
          const x = (px + (sx + 0.5) / SUPERSAMPLE) / size;
          const y = (py + (sy + 0.5) / SUPERSAMPLE) / size;
          const cx = Math.min(Math.max(x, radius), 1 - radius);
          const cy = Math.min(Math.max(y, radius), 1 - radius);
          if (radius === 0 || Math.hypot(x - cx, y - cy) <= radius) {
            inside += 1;
            if (isMark(x, y, opts.markScale)) fg += 1;
          }
        }
      }
      const samples = SUPERSAMPLE * SUPERSAMPLE;
      const alpha = inside / samples;
      const mix = inside === 0 ? 0 : fg / inside;
      const offset = py * (size * 4 + 1) + 1 + px * 4;
      for (let c = 0; c < 3; c += 1) {
        raw[offset + c] = Math.round((BG[c] ?? 0) * (1 - mix) + (FG[c] ?? 0) * mix);
      }
      raw[offset + 3] = Math.round(alpha * 255);
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header.writeUInt8(8, 8); // bit depth
  header.writeUInt8(6, 9); // colour type RGBA
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function renderSvg() {
  const arcs = RINGS.map((ring, i) => {
    const r = ring * 512;
    if (i === 0) return `<circle cx="256" cy="256" r="${r.toFixed(2)}"/>`;
    const half = GAP_RADIANS / 2;
    // Start just right of the bottom gap, sweep the long way round to just left of it.
    const x1 = 256 + r * Math.sin(half);
    const y1 = 256 + r * Math.cos(half);
    const x2 = 256 - r * Math.sin(half);
    return `<path d="M${x1.toFixed(2)} ${y1.toFixed(2)}A${r.toFixed(2)} ${r.toFixed(2)} 0 1 0 ${x2.toFixed(2)} ${y1.toFixed(2)}"/>`;
  }).join('');
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><rect width="512" height="512" rx="102" fill="#2a2475"/><g fill="none" stroke="#fff" stroke-width="${(STROKE * 512).toFixed(2)}">${arcs}</g></svg>\n`;
}

const outDir = fileURLToPath(new URL('../public/icons/', import.meta.url));
mkdirSync(outDir, { recursive: true });
writeFileSync(join(outDir, 'icon-192.png'), renderPng(192, { rounded: true, markScale: 1 }));
writeFileSync(join(outDir, 'icon-512.png'), renderPng(512, { rounded: true, markScale: 1 }));
// Maskable: full-bleed background, mark inside the central 80% safe zone.
writeFileSync(join(outDir, 'icon-maskable-512.png'), renderPng(512, { rounded: false, markScale: 0.8 }));
writeFileSync(join(outDir, 'icon.svg'), renderSvg());
console.log(`Icons written to ${outDir}`);
