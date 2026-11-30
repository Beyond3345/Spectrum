import { CATEGORIES, MODE_FACTS, STANDARD, STARTERS } from '../../../apps/frontend/src/diagram/starters';
import { SETS } from '../../../apps/frontend/src/diagram/sets';
import { StarterThumb, thumbFor } from '../../../apps/frontend/src/diagram/thumbs';
import { FIXTURES } from '../../../apps/frontend/src/diagram/compat.fixtures';
import { modeFor } from '../../../apps/frontend/src/diagram/modes';
import { diagramFileText } from '../../../apps/frontend/src/diagram/fileFormat';
import { DIAGRAM_LOOKS } from '../../../apps/frontend/src/diagram/modes/structures/looks';
import { renderToStaticMarkup } from 'react-dom/server';
import { createElement } from 'react';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';

const [, , out, src] = process.argv;
mkdirSync(out + '/starters', { recursive: true });
const defaults = { moments: 'tension', mohrShear: 'down', vectorNotation: 'bold', siUnits: true, diagrams: DIAGRAM_LOOKS };
const text = readFileSync(src + '/starters.ts', 'utf8');
const from = text.indexOf('const FLOW_SHAPES');
const flow = text.slice(text.indexOf('= [', from) + 2, text.indexOf('];', from) + 1);
const flowShapes = new Function('return ' + flow)();
const fletcher = /FLETCHER_SHAPES: Shape\[\] = (\[[^\]]*\])/.exec(readFileSync(src + '/modes/tikz/code.ts', 'utf8'))![1];
const thumbs: Record<string, string> = {};
const starters = [];
for (const s of STARTERS) {
  const kind = thumbFor(s);
  thumbs[kind] ??= renderToStaticMarkup(createElement(StarterThumb, { starter: s }));
  const m = modeFor(s.mode)!;
  const model = s.model?.() ?? m.emptyModel();
  const diagram: any = { language: m.language, ...(m.language === 'tikz' && { pkg: m.id }), style: m.newStyle?.(defaults as any, model) ?? {}, model, ...(s.sets?.length && { sets: s.sets }), version: 1 };
  const file = await diagramFileText(diagram, m.toCode(diagram.model, diagram.style, { typstVersion: '' }));
  writeFileSync(out + '/starters/' + s.id + '.json', JSON.stringify({ diagram, text: file }));
  const { model: _m, ...meta } = s as any;
  starters.push({ ...meta, thumb: kind });
}
writeFileSync(
  out + '/catalogue.json',
  JSON.stringify({ categories: CATEGORIES, modes: MODE_FACTS, standard: STANDARD, starters, flowShapes, fletcherShapes: new Function('return ' + fletcher)(), sets: SETS }, null, 1)
);
writeFileSync(out + '/thumbs.json', JSON.stringify(thumbs, null, 1));
writeFileSync(out + '/compat.json', JSON.stringify(FIXTURES, null, 1));
console.log(starters.length, 'starters', Object.keys(thumbs).length, 'thumbs');

// ─── session 9c: the Circuits studio's data and 2.8's own code for its tests ───
{
  const { CATALOGUE, emptyCircuit, findJunctions, placeholderShape } = await import('../../../apps/frontend/src/diagram/modes/circuitikz/model');
  const { circuitCode } = await import('../../../apps/frontend/src/diagram/modes/circuitikz/code');
  const annotate = await import('../../../apps/frontend/src/diagram/modes/circuitikz/annotate');
  const labels = await import('../../../apps/frontend/src/diagram/modes/circuitikz/labels');
  const sym = await import('../../../apps/backend/src/data/symbolSets.js');
  const { UNIVERSITY_STYLES } = await import('../../../apps/frontend/src/diagram/universityStyles');
  const outlines = JSON.parse(readFileSync(src + '/modes/circuitikz/outlines.fixture.json', 'utf8'));
  const setsText = readFileSync(src + '/../../../backend/src/data/symbolSets.js', 'utf8');
  const shapesAt = setsText.indexOf('const CIRCUIT_SHAPES = {');
  const shapeKeys = [...setsText.slice(shapesAt, setsText.indexOf('\n};', shapesAt)).matchAll(/^  '?([a-z][a-z ]*)'?: \{/gm)].map((m) => m[1]);
  const shapes = Object.fromEntries(shapeKeys.map((key) => {
    const lines = sym.shapeDefinitions([key]).slice(1, -1);
    return [key, { ...(lines.length > 1 && { needs: lines[0] }), tex: lines[lines.length - 1] }];
  }));
  writeFileSync(out + '/circuit.json', JSON.stringify({
    parts: CATALOGUE,
    styles: UNIVERSITY_STYLES,
    outlines,
    sets: sym.SYMBOL_SETS,
    fluidKeys: sym.FLUID_KEYS,
    fluidLevels: sym.FLUID_LEVELS,
    fluidTints: sym.FLUID_TINTS,
    keyedPics: sym.KEYED_PICS,
    shapes,
    materials: annotate.MATERIALS,
    patterns: annotate.PATTERNS,
    presets: annotate.PRESETS,
    annotateSets: (annotate as any).ANNOTATE_SETS ?? null,
    colours: annotate.ANNOTATION_COLOURS
  }));

  // 2.8's code for drawings that between them use everything the writer can write
  const cases: { name: string; style: any; model: any; code: any }[] = [];
  const add = (name: string, elements: any[], style: any = {}) => {
    const model = { elements, junctions: [] as any[] };
    model.junctions = findJunctions(model as any, placeholderShape);
    cases.push({ name, style, model, code: circuitCode(model as any, style) });
  };
  // every part alone, then with each of its options and choices
  for (const part of CATALOGUE) {
    const variants: string[][] = [[], ...(part.options ?? []).map((o) => [o.name]), ...(part.enumOptions ?? []).flatMap((e) => e.values.map((v) => [v.name]))];
    variants.forEach((options, i) => {
      const base = { id: 'e1', type: part.id, ...(options.length && { options }), ...(part.text && { text: 'A' }) };
      add(`part ${part.id}${i ? ' ' + options.join(',') : ''}`, [part.kind === 'path' ? { ...base, kind: 'path', a: { x: 0, y: 0 }, b: { x: 8, y: 0 } } : { ...base, kind: 'node', at: { x: 4, y: 4 } }]);
    });
  }
  // marks on a part lying each way, in each style that moves them
  const styles = [{}, { preset: 'european' }, { voltages: 'raised' }, { voltages: 'straight', voltageDir: 'RP' }, { preset: 'european', voltages: 'american', voltageDir: 'EF' }, { siUnits: true }, { siUnits: true, physics: true }, { siunitx: true }, { labels: 'rotate', diodes: 'full', length: 1.2, inductors: 'cute', resistors: 'european' }, { logic: 'ieee' }, { preset: 'european', notSymbol: 'circle' }, { logic: 'european', notSymbol: 'circle' }];
  const sides = [undefined, '^', '_'];
  const dirs = [undefined, '>', '<'];
  const ends = [[{ x: 0, y: 0 }, { x: 8, y: 0 }], [{ x: 0, y: 0 }, { x: 0, y: 8 }], [{ x: 8, y: 8 }, { x: 0, y: 0 }], [{ x: 0, y: 8 }, { x: 0, y: 0 }]];
  let n = 0;
  for (const style of styles) for (const [a, b] of ends) for (const side of sides) for (const dir of dirs) {
    n += 1;
    const mark = (text: string, s = side, d = dir) => ({ text, ...(s && { side: s }), ...(d && { dir: d }) });
    const pick = (k: number) => (n >> k) & 1;
    add(`marks ${n}`, [{
      id: 'e1', kind: 'path', type: ['resistor', 'voltage-source', 'capacitor', 'battery'][n % 4], a, b,
      ...(pick(0) && { label: mark('R_1', sides[n % 3], undefined) }),
      ...(pick(1) && { value: ['10 kΩ', '4.7<\\kilo\\ohm>', '\\qty{5}{\\volt}', 'x'][(n >> 2) % 4] }),
      ...(pick(2) && { voltage: mark('v_1') }),
      ...(pick(3) && { current: mark('i_1', sides[(n + 1) % 3], dirs[(n + 2) % 3]) }),
      ...(pick(4) && { flow: mark('q', sides[(n + 2) % 3], dirs[(n + 1) % 3]) }),
      ...(n % 5 === 0 && { mirror: true }), ...(n % 7 === 0 && { invert: true }), ...(n % 4 === 1 && { poles: [['*', 'o'], ['', '*'], ['o', '']][n % 3] }),
      ...(n % 6 === 2 && { size: 1.5 }), ...(n % 9 === 3 && { name: 'R 1!' })
    }], style);
  }
  // nodes turned, flipped, named and with their pins lettered; text; wires on pins; junctions
  add('nodes', [
    { id: 'e1', kind: 'node', type: 'nmos', at: { x: 4, y: 4 }, rotate: 90, flipX: true, pinLabels: true, name: 'M1', options: ['bodydiode'] },
    { id: 'e2', kind: 'node', type: 'npn', at: { x: 12, y: 4 }, flipY: true, pinLabels: true, rotate: 45 },
    { id: 'e3', kind: 'node', type: 'op-amp', at: { x: 20, y: 4 }, rotate: -90, name: 'M1' },
    { id: 'e4', kind: 'node', type: 'text', at: { x: 0, y: 12 }, text: 'Hello $x$', colour: 'blue', bold: true, italic: true, font: 'large' },
    { id: 'e5', kind: 'node', type: 'text', at: { x: 0, y: 14 }, text: 'plain', rotate: 90 },
    { id: 'e6', kind: 'node', type: 'ground', at: { x: 4, y: 0 } },
    { id: 'e7', kind: 'wire', points: [{ part: 'e1', pin: 'S' }, { x: 4, y: 2 }, { part: 'e6', pin: 'center' }], routes: ['-|', '--'] },
    { id: 'e8', kind: 'wire', points: [{ part: 'e1', pin: 'D' }, { part: 'e2', pin: 'B' }], routes: ['|-'], arrows: '->' },
    { id: 'e9', kind: 'wire', points: [{ x: 4, y: 2 }, { x: 8, y: 2 }, { x: 8, y: 8 }], routes: ['--', '--'], arrows: '<->', currents: [{ text: 'i_a', dir: '<' }, null], flows: [null, { text: 'q', side: '_' }] },
    { id: 'e10', kind: 'wire', points: [{ x: 0, y: 0 }, { x: 6, y: 6 }], routes: ['-|'], arrows: '<-', currents: [{ text: 'i_b', side: '_' }] },
    { id: 'e11', kind: 'path', type: 'resistor', a: { part: 'e3', pin: 'out' }, b: { x: 30, y: 4 }, label: { text: 'R_L' } },
    { id: 'e12', kind: 'wire', points: [{ part: 'e11', pin: 'b' }, { x: 30, y: 0 }], routes: ['--'] },
    { id: 'e13', kind: 'path', type: 'open', a: { x: 30, y: 4 }, b: { x: 30, y: 0 }, voltage: { text: 'v_o' } }
  ]);
  const picParts = CATALOGUE.filter((p) => p.set);
  add('pics', picParts.map((p, i) => ({ id: `e${i + 1}`, kind: 'node', type: p.id, at: { x: (i % 10) * 12, y: Math.floor(i / 10) * 12 }, ...(i % 3 === 0 && { rotate: 90 }), ...(i % 4 === 0 && { flipX: true }), ...(i % 5 === 0 && { name: `P${i}` }), ...(p.text && { text: 'Go' }) })));
  for (const [pic, facts] of Object.entries(sym.FLUID_LEVELS) as any) {
    const part = CATALOGUE.find((p) => p.tikz === pic);
    if (part) add(`keyed ${part.id}`, [
      { id: 'e1', kind: 'node', type: part.id, at: { x: 0, y: 0 }, options: ['spx/fluid/liquid=water', `${pic}/${facts.levels[0][0]}=0.3`] },
      { id: 'e2', kind: 'node', type: part.id, at: { x: 12, y: 0 } }
    ]);
  }
  add('mu', CATALOGUE.filter((p) => p.style === 'mu').map((p, i) => (p.kind === 'path'
    ? { id: `e${i + 1}`, kind: 'path', type: p.id, a: { x: 0, y: i * 6 }, b: { x: 8, y: i * 6 }, options: (p.options ?? []).map((o) => o.name) }
    : { id: `e${i + 1}`, kind: 'node', type: p.id, at: { x: 16, y: i * 6 }, options: (p.options ?? []).map((o) => o.name) })));
  // every annotation, plain and with each of its looks
  const P = [{ x: 0, y: 0 }, { x: 8, y: 4 }, { x: 4, y: 8 }, { x: 0, y: 6 }];
  const looks: any[] = [{}, { colour: 'blue' }, { colour: '#b0392c', dash: 'dashed', width: 'thick' }, { dash: 'dotted', width: 'semithick' }, { dash: 'dash dot', width: 'very thick', colour: 'green!50!black' }];
  const an: any[] = [];
  const push = (a: any) => an.push({ id: `e${an.length + 1}`, kind: 'annotation', ...a });
  for (const look of looks) {
    for (const arrows of [undefined, '->', '<-', '<->']) for (const head of [undefined, 'stealth', 'triangle', 'to']) push({ shape: 'line', points: P.slice(0, 2), ...look, ...(arrows && { arrows }), ...(head && { head }), ...(an.length % 3 === 1 && { headSize: 'small' }), ...(an.length % 3 === 2 && { headSize: 'large' }), ...(an.length % 4 === 1 && { bend: 30 }), ...(an.length % 4 === 2 && { bend: -45 }) });
    push({ shape: 'line', points: P, ...look, arrows: '->' });
    for (const shape of ['rect', 'ellipse']) for (const extra of [{}, { rounded: true }, { fill: 'yellow' }, { loop: 'cw' }, { loop: 'ccw', fill: 'red' }, { material: 'water' }, { material: 'concrete', pattern: 'stipple' }, { material: 'oil', pattern: 'hatch', noOutline: true }, { noOutline: true, fill: 'blue' }]) push({ shape, points: [P[0], P[1]], ...look, ...extra });
    push({ shape: 'cross', points: [P[1]], ...look });
    push({ shape: 'cross', points: [P[1]], size: 1.5, ...look });
    for (const material of ['water', 'seawater', 'oil', 'mercury', 'air', 'concrete']) for (const pattern of [undefined, 'dashes', 'dots', 'hatch', 'crosshatch', 'stipple']) push({ shape: 'polygon', points: P, material, ...(pattern && { pattern }), ...look });
    push({ shape: 'polygon', points: P, ...look });
    push({ shape: 'polygon', points: P, fill: 'gray', noOutline: true, ...look });
    push({ shape: 'boundary', points: P.slice(0, 3), ...look });
    push({ shape: 'boundary', points: P.slice(0, 2), hatch: 'left', ...look });
    for (const along of [undefined, 'x', 'y']) for (const textAt of [undefined, 'gap']) push({ shape: 'dimension', points: P.slice(0, 3), text: 'L', ...(along && { along }), ...(textAt && { textAt }), ...look });
    push({ shape: 'dimension', points: P.slice(0, 2), text: '2 m', ...look });
    push({ shape: 'surface', points: [P[2]], ...look });
    for (const place of [undefined, 'left', 'above', 'below']) for (const cross of [false, true]) push({ shape: 'mark', points: [P[1]], text: 'G', ...(place && { place }), ...(cross && { cross }), ...look });
    push({ shape: 'mark', points: [P[1]], ...look });
    push({ shape: 'leader', points: [P[2], P[0]], text: 'free surface', ...look });
    push({ shape: 'leader', points: [P[0], P[1], P[2]], text: 'x', ...look });
  }
  an.forEach((a, i) => add(`annotation ${i + 1} ${a.shape}`, [a]));
  add('annotations together', an);
  const presets = Object.fromEntries(annotate.PRESETS.map(([id]: any) => [id, annotate.presetElements(emptyCircuit(), id, { x: 10, y: 10 })]));
  // where the labels go (labels.ts)
  const layouts = cases.filter((c) => c.name.startsWith('marks')).map((c) => ({ name: c.name, layout: labels.markLayout(c.model.elements[0], { preset: 'american', ...c.style }) }));
  const spots = ['nmos', 'pmos', 'npn', 'pnp'].flatMap((type) => [0, 90, 180, 45].flatMap((rotate) => [false, true].map((flipX) => ({ type, rotate, flipX, spots: labels.pinLabelSpots({ type, rotate, flipX } as any).map((s) => ({ ...s, anchor: labels.anchorFor(s.dir) })) }))));
  writeFileSync(out + '/circuits-fixture.json', JSON.stringify({ cases, presets, layouts, spots }));
  console.log(cases.length, 'circuit cases');
}
