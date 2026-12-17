import { describe, expect, it } from 'vitest';
import { bands, niceMax, percentOf, scaleLinear, ticks } from './scale';

describe('chart scale helpers', () => {
  it('rounds the axis maximum up to a nice value', () => {
    expect(niceMax(0)).toBe(0);
    expect(niceMax(-5)).toBe(0);
    expect(niceMax(1)).toBe(1);
    expect(niceMax(1.3)).toBe(2);
    expect(niceMax(2_100)).toBe(2_500);
    expect(niceMax(812_345)).toBe(1_000_000);
    expect(niceMax(450_000)).toBe(500_000);
  });

  it('spaces ticks evenly from zero', () => {
    expect(ticks(500_000, 4)).toEqual([0, 125_000, 250_000, 375_000, 500_000]);
    expect(ticks(0, 4)).toEqual([0]);
  });

  it('scales and clamps', () => {
    expect(scaleLinear(50, 100, 200)).toBe(100);
    expect(scaleLinear(150, 100, 200)).toBe(200);
    expect(scaleLinear(-1, 100, 200)).toBe(0);
    expect(scaleLinear(5, 0, 200)).toBe(0);
  });

  it('places band 0 first (time axis left to right) with the gap split on both sides', () => {
    const b = bands(4, 400, 0.5);
    expect(b).toHaveLength(4);
    expect(b[0]).toEqual({ start: 25, width: 50 });
    expect(b[3]).toEqual({ start: 325, width: 50 });
    expect(bands(0, 400, 0.2)).toEqual([]);
  });

  it('gives bar lengths as percentages', () => {
    expect(percentOf(30, 120)).toBe(25);
    expect(percentOf(5, 0)).toBe(0);
    expect(percentOf(200, 100)).toBe(100);
  });
});
