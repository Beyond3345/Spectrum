// Writes ../form.json: what 2.8.1's Form presets write for many sets of values, which the Rust port must write byte for
// byte (crates/spectrum-diagram/src/studios/form/tests.rs). Run from this folder: node build.mjs form
import { writeFileSync } from 'node:fs';
import { formCode, presetFor } from '../../../../../../apps/frontend/src/diagram/modes/form/presets';
import type { FormField, FormValues } from '../../../../../../apps/frontend/src/diagram/modes/form/presets';

type Style = Record<string, unknown>;
type Case = { preset: string; values: FormValues; style: Style; body: string; packages: string[]; libraries: string[] };

/** a small seeded generator (mulberry32), so the file is the same each time it's written */
function random(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** where a number field's random values fall, when not its whole range cut to ±8 */
const RANGES: Record<string, [number, number]> = {
  theta: [-180, 180],
  turn: [-360, 360],
  'tank.angle': [-90, 90],
  'tank.a': [-12, 12],
  patm: [0, 120],
  g: [1.6, 25],
  'gate.top': [-4, 6],
  kg: [0, 3]
};
const TEXTS = ['', 'Q_1', "P'", '50% $x$', 'kN/m$^2$'];
const STYLES: Style[] = [{}, { siUnits: true }, { siUnits: true, physics: true }, { siUnits: false }];
const SHEAR = ['down', 'clockwise-above', 'up', 'sideways'];

/** sets of values worth a case of their own: the course's examples, the degenerate cases, values a field refuses */
const NAMED: Record<string, FormValues[]> = {
  mohr: [
    { sigmaX: 80, sigmaY: -40, tauXY: 5 },
    { sigmaX: 0, sigmaY: 0, tauXY: 50 },
    { sigmaX: 10, sigmaY: 10, tauXY: 0, elements: 'all' },
    { sigmaX: 0, sigmaY: 0, tauXY: 0, elements: 'all', theta: 20 },
    { theta: 30, elements: 'all' },
    { theta: 30, elements: 'rotated', xName: 'A', yName: '' },
    { threeD: true, sigmaZ: 0 },
    { threeD: true, sigmaZ: 100, elements: 'all', theta: -45 },
    { threeD: true, sigmaZ: -80 },
    { sigmaX: -20, sigmaY: 60, tauXY: -30 },
    { sigmaX: 1e6, sigmaY: 2.5e5, tauXY: -3.3e5, unit: 'Pa' },
    { sigmaX: 0.004, sigmaY: 0.001, tauXY: 0.002, unit: '' },
    { unit: '%', cName: 'O' },
    { sigmaX: 2e9, theta: 500, elements: 'some', threeD: 'yes', unit: 7 }
  ],
  gate: [
    { length: 5, top: -1 },
    { length: 5, top: -1.5, other: true, depth2: 2.5, fluid2RD: 1.035 },
    { other: true },
    { other: true, depth2: 0 },
    { other: true, depth2: 6, fluid2: 'oil', hinge: 'bottom' },
    { length: 2, width: 1.5, top: 1.6, hinge: 'none', other: true, fluid2: 'oil', fluid2RD: 0.88, depth2: 2.6 },
    { angle: 50, top: 1.5 },
    { angle: 30, top: 0, shape: 'circle', hinge: 'bottom' },
    { top: -5 },
    { top: -3 },
    { top: 0 },
    { shape: 'circle', length: 2, top: 3, hinge: 'none' },
    { fluid: 'mercury', look: 'exam' },
    { fluid: 'oil', look: 'exam', other: true, fluid2: 'glycerin', depth2: 2 },
    { fluid: 'air' },
    { hingeName: 'H', stopName: "S'" },
    { hingeName: '', stopName: '', results: false },
    { length: -5, shape: 'hexagon', results: 'yes', angle: 5, g: 0 }
  ],
  manometer: [
    { startName: '$M$', fluid1: 'water', fluid1RD: 0, h1: 9.5, dir1: 'up', fluid2: 'oil', fluid2RD: 0.83, h2: 3.5, dir2: 'down', fluid3: 'water', fluid3RD: 0, h3: 18, dir3: 'down', endName: '$N$' },
    { unit: 'm', startName: '$1$', fluid1: 'water', fluid1RD: 0, h1: 0.1, dir1: 'down', fluid2: 'oil', fluid2RD: 0, h2: 0.2, dir2: 'down', fluid3: 'mercury', fluid3RD: 0, h3: 0.35, dir3: 'up', endEnd: 'open', patm: 85.6 },
    { fluid2: 'none' },
    { fluid3: 'none' },
    { fluid4: 'glycerin', h4: 12, dir4: 'down' },
    { fluid4: 'water', dir4: 'up', startEnd: 'open' },
    { startEnd: 'open', endEnd: 'open' },
    { h1: 0, h2: 0, h3: 0 },
    { h2: 0 },
    { dir1: 'up', dir2: 'down', dir3: 'up', fluid4: 'air', dir4: 'down' },
    { fluid1: 'air', fluid2: 'water', fluid3: 'air' },
    { endName: '50% $A$', startName: '' },
    { look: 'exam', fluid2: 'seawater' },
    { unit: 'mm', h1: 130, h2: 80, h3: 310, patm: 101.3, endEnd: 'open' },
    { unit: 'furlong', fluid1: 'none', h1: -3 }
  ],
  tank: [
    { length: 4, a: -2, angle: 0 },
    { length: 4, height: 3, depth: 0.3, a: 6, angle: 0 },
    { length: 4, height: 1, depth: 0.8, a: 5, angle: 0 },
    { length: 4, height: 1, depth: 0.5, a: 20, angle: -90 },
    { a: 0 },
    { depth: 0 },
    { angle: 90 },
    { angle: -40, a: -3 },
    { depth: 5 },
    { a: 0.05, angle: 0 },
    { length: 2, height: 0.8, depth: 0.545, a: 2.5, angle: 0, fluid: 'oil' },
    { look: 'exam', fluid: 'mercury', results: false },
    { length: 0, fluid: 'treacle', a: 5000 }
  ],
  floating: [
    { bodyRD: 7.6 },
    { shape: 'cylinder', width: 0.5, height: 2, bodyRD: 0.7, fluid: 'water' },
    { width: 6, height: 1.5, bodyRD: 0.4, fluid: 'water', uniform: false, kg: 1.2 },
    { uniform: false, kg: 50 },
    { gName: 'G_1', bName: 'B_0', mName: '' },
    { gName: '', bName: '', mName: '', results: false },
    { fluid: 'mercury', bodyRD: 7.6, look: 'exam' },
    { fluid: 'mercury', bodyRD: 21, look: 'exam' },
    { fluid: 'air' },
    { fluid: 'water', bodyRD: 1 },
    { width: 1, height: 1, bodyRD: 0.5, fluid: 'water' },
    { width: 0.3, height: 2.4, bodyRD: 0.6, fluid: 'glycerin', uniform: false, kg: 0.2 },
    { bodyRD: 0, width: 'wide' }
  ],
  conic: [
    { A: 1, B: 0, C: 1, D: -4, E: 6, F: -3 },
    { A: 9, B: 0, C: 4, D: 0, E: 0, F: -36 },
    { A: 1, B: 0, C: -1, D: 0, E: 0, F: -1 },
    { A: 0, B: 1, C: 0, D: 0, E: 0, F: -1 },
    { A: 0, B: 0, C: 1, D: -8, E: 0, F: 0 },
    { A: 1, B: -2, C: 1, D: -8, E: -8, F: 0 },
    { A: 1, B: -2, C: 1, D: -8, E: -8, F: 0, vertex: 'U', focus: 'V' },
    { A: 1, B: 0, C: 1, D: 0, E: 0, F: 0 },
    { A: 1, B: 0, C: 1, D: 0, E: 0, F: 4 },
    { A: 1, B: 0, C: -1, D: 0, E: 0, F: 0 },
    { A: 1, B: 2, C: 1, D: 0, E: 0, F: -4 },
    { A: 1, B: 2, C: 1, D: 2, E: 2, F: 1 },
    { A: 1, B: 2, C: 1, D: 0, E: 0, F: 4 },
    { A: 0, B: 0, C: 0, D: 2, E: -1, F: 3 },
    { A: 0, B: 0, C: 0, D: 0, E: 0, F: 3 },
    { A: 3, B: -10, C: 3, D: 14, E: -2, F: 3 },
    { A: 5, B: 4, C: 5, D: 20, E: 8, F: -1, axisNames: 'uv', coordinates: true },
    { axisNames: 'own', axisU: "X'", axisV: '' },
    { input: 'standard' },
    { input: 'standard', kind: 'hyperbola', axis: 'y', h: 1, k: -2, turn: 30 },
    { input: 'standard', kind: 'hyperbola', a: 2, b: 1, asymptotes: false },
    { input: 'standard', kind: 'parabola', opens: 'up', a: 0.5 },
    { input: 'standard', kind: 'parabola', opens: 'left', h: 2, k: 1, turn: 45 },
    { input: 'standard', kind: 'parabola', opens: 'down', turn: -20, directrix: false },
    { input: 'standard', a: 2, b: 2, h: 3, k: 3 },
    { input: 'standard', a: 1, b: 4, turn: 60, title: '(a) ellipse, 50% turned' },
    { input: 'standard', a: 40, b: 25, h: 100, k: -60 },
    { centre: '', vertex1: 'A', vertex2: "A'", focus1: '', focus2: 'S' },
    { foci: false, vertices: false, axes: false, ticks: false, results: false },
    { A: 1e7, kind: 'cone', a: 0, opens: 'out' }
  ],
  transformation: [
    { a11: 2, a12: 0, a21: 0, a22: 2 },
    { a11: 1, a12: 0, a21: 0, a22: 1 },
    { a11: 0, a12: -1, a21: 1, a22: 0 },
    { a11: 1, a12: 1, a21: 0, a22: 1 },
    { a11: 1, a12: 2, a21: 2, a22: 4 },
    { a11: 0, a12: 0, a21: 0, a22: 0 },
    { a11: 2, a12: 1, a21: 1, a22: 2 },
    { a11: 0, a12: 1, a21: 1, a22: 0 },
    { a11: -1, a12: 0, a21: 0, a22: 1, show: 'grid' },
    { a11: 3, a12: 1, a21: 1, a22: 3, basis: false },
    { a11: 0.6, a12: -0.8, a21: 0.8, a22: 0.6, show: 'grid', eigen: false },
    { a11: 4, a12: -2, a21: 1, a22: 1, name: 'H_x', basisName: '\\hat{e}', eigenName: 'u' },
    { basisName: '', eigenName: '', name: '' },
    { a11: 1, a12: 1, a21: -1, a22: 1, ticks: false, results: false },
    { a11: 500, a12: 0, a21: 0, a22: 0.002 },
    { a11: 5000, show: 'cube', name: 3 }
  ]
};

const round = (v: number, places: number) => Math.round(v * 10 ** places) / 10 ** places;

function rangeOf(preset: string, field: Extract<FormField, { kind: 'number' }>): [number, number] {
  const own = RANGES[`${preset}.${field.key}`] ?? RANGES[field.key];
  if (own) return own;
  const [lo, hi] = [Math.max(field.min ?? -8, -8), Math.min(field.max ?? 8, 8)];
  return hi > lo ? [lo, hi] : [field.min ?? -8, field.max ?? 8];
}

const cases: Case[] = [];
for (const id of Object.keys(NAMED)) {
  const preset = presetFor(id)!;
  const next = random(id.length * 7919 + 17);
  const add = (more: FormValues, style: Style) => {
    const values = { ...preset.values, ...more };
    const code = formCode({ preset: id, values }, style);
    cases.push({ preset: id, values, style, ...code });
  };
  // its own values in every style, and each shear convention
  for (const style of STYLES) add({}, style);
  if (id === 'mohr') for (const mohrShear of SHEAR) for (const more of [{}, { theta: 25, elements: 'all' }, { threeD: true, sigmaZ: 30 }]) add(more, { mohrShear, siUnits: mohrShear === 'up' });
  NAMED[id].forEach((more, i) => add(more, STYLES[i % STYLES.length]));
  // each field by itself: every choice, each switch the other way, a few numbers and texts
  for (const [at, field] of preset.fields.entries()) {
    const own = preset.values[field.key];
    if (field.kind === 'choice') for (const [option] of field.options) if (option !== own) add({ [field.key]: option }, {});
    if (field.kind === 'switch') add({ [field.key]: !own }, { siUnits: true });
    if (field.kind === 'text') for (const text of TEXTS.slice(0, 3)) add({ [field.key]: text }, {});
    if (field.kind === 'number') {
      const [lo, hi] = rangeOf(id, field);
      add({ [field.key]: round(lo + (hi - lo) * (at % 2 ? 0.93 : 0.07), 3) }, {});
    }
  }
  // and many at once
  for (let n = 0; n < 22; n += 1) {
    const more: FormValues = {};
    for (const field of preset.fields) {
      if (next() < 0.35) continue;
      if (field.kind === 'choice') more[field.key] = field.options[Math.floor(next() * field.options.length)][0];
      else if (field.kind === 'switch') more[field.key] = next() < 0.5;
      else if (field.kind === 'text') more[field.key] = next() < 0.6 ? String(preset.values[field.key]) : TEXTS[Math.floor(next() * TEXTS.length)];
      else {
        const [lo, hi] = rangeOf(id, field);
        const v = lo + (hi - lo) * next();
        more[field.key] = next() < 0.4 ? Math.round(v) : round(v, next() < 0.5 ? 1 : 3);
      }
    }
    const style: Style = { ...STYLES[Math.floor(next() * STYLES.length)], ...(id === 'mohr' && { mohrShear: SHEAR[Math.floor(next() * 3)] }) };
    add(more, style);
  }
}

const out = `${process.argv[2]}/form.json`;
writeFileSync(out, `[\n${cases.map((c) => JSON.stringify(c)).join(',\n')}\n]\n`);
console.log(cases.length, 'cases', out);
