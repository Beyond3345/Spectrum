// What 2.8.1's vector mode writes, for studios/maths/tests.rs to write again byte for byte:
//   SPECTRUM_NODE_MODULES=<repo>/node_modules node build.mjs vectors
// vectors.json: drawings and styles with the TikZ 2.8 writes for them and where it puts each point.
// vectors-edits.json: group edits (move, turn, mirror, restyle, a line's equation, remove, copy, a marquee)
// with the model before and after.
import { writeFileSync } from 'node:fs';
import { vectorCode } from '../../../../../../apps/frontend/src/diagram/modes/vectors/code';
import * as M from '../../../../../../apps/frontend/src/diagram/modes/vectors/model';
import type { Item, Link, VPoint, VectorModel } from '../../../../../../apps/frontend/src/diagram/modes/vectors/model';

const out = process.argv[2];
type Style = Record<string, unknown>;
const cases: unknown[] = [];
const add = (name: string, model: VectorModel, style: Style = {}) => {
  // through JSON first, as a file keeps it: no undefined, no NaN
  const kept = JSON.parse(JSON.stringify(model)) as VectorModel;
  let code;
  try {
    code = vectorCode(kept, style);
  } catch (e) {
    // 2.8 itself can't write it (a label beside a vector of no length): not a case
    console.log('skipped:', name, String(e));
    return;
  }
  const places = Object.fromEntries([...M.resolve(M.asVectors(kept))].map(([id, p]) => [id, { x: Number.isFinite(p.x) ? p.x : null, y: Number.isFinite(p.y) ? p.y : null }]));
  cases.push({ name, model: kept, style, ...code, places });
};

// ─── the starters, in every Style ───

const STARTERS: Record<string, () => VectorModel> = {
  lineThroughPoints: M.lineThroughPoints,
  dividingSegment: M.dividingSegment,
  triangleMidpoints: M.triangleMidpoints,
  projections: M.projections,
  freeBody: M.freeBody,
  triangleLaw: M.triangleLaw,
  parallelogramLaw: M.parallelogramLaw,
  forcePolygon: M.forcePolygon,
  positionVectors: M.positionVectors,
  cevians: M.cevians,
  angleBetween: M.angleBetween,
  lineFromEquation: M.lineFromEquation,
  scalarMultiples: M.scalarMultiples
};
const STYLES: [string, Style][] = [
  ['plain', {}],
  ['new', { vectorWidth: 'very thick' }],
  ['scale 1.1', { scale: 1.1 }],
  ['small', { scale: 0.5, grid: 0.25 }],
  ['large', { scale: 2.5, tips: 'latex' }],
  ['vec', { vectorWidth: 'very thick', notation: 'vec' }],
  ['arrow', { notation: 'arrow' }],
  ['vv', { notation: 'vv', scale: 1.4 }],
  ['styled', { tips: 'triangle', tipSize: 2, width: 'thick', vectorWidth: 1.4, colour: 'teal', pointSize: 3 }],
  ['to', { tips: 'to', tipSize: 1.5, pointSize: 1 }],
  ['picked', { colour: '#336699', width: 0.6 }],
  ['normal', { vectorWidth: null, width: 'thin' }],
  ['odd', { scale: 9, grid: 3, tips: 'none', tipSize: 0, width: 'huge', vectorWidth: 25, colour: ' ', pointSize: 0, notation: 'hat' }]
];
for (const [name, starter] of Object.entries(STARTERS)) for (const [styleName, style] of STYLES) add(`${name}, ${styleName}`, starter(), style);

// ─── one item at a time, every look ───

const pt = (id: string, x: number, y: number, more: Partial<VPoint> = {}): VPoint => ({ id, name: id, x, y, panel: 'g1', ...more });
const drawing = (points: VPoint[], items: Item[], panels: VectorModel['panels'] = [{ id: 'g1', shift: 0 }]): VectorModel => ({ panels, points, items });
const AB = [pt('A', 0, 0), pt('B', 2, 1)];
const ABC = [...AB, pt('C', 0, 2)];
const link = (patch: Partial<Link> = {}): Link => ({ id: 'l', kind: 'vector', a: 'A', b: 'B', ...patch });
const STYLED: Style = { tips: 'triangle', tipSize: 2, width: 'thick', vectorWidth: 1.4, colour: 'teal', pointSize: 3 };
const LINKS: [string, Partial<Link>][] = [
  ['plain', {}],
  ['semithick', { width: 'semithick' }],
  ['0.7pt', { width: 0.7 }],
  ['dotted segment', { kind: 'segment', dash: 'dotted' }],
  ['dash dot', { kind: 'segment', dash: 'dash dot' }],
  ['custom dash', { kind: 'segment', dash: [4, 1.5] }],
  ['dashed then solid', { kind: 'segment', dashed: true, dash: 'solid' }],
  ['2.0 dashed', { kind: 'segment', dashed: true, width: 'ultra thick' }],
  ['opacity and a mix', { kind: 'segment', opacity: 0.4, colour: 'green!60!black' }],
  ['opacity 1', { opacity: 1 }],
  ['picked colour', { kind: 'segment', colour: '#ff8000' }],
  ['black', { colour: 'black', width: 'thin' }],
  ['latex', { end: 'latex' }],
  ['bar to open triangle', { start: 'bar', end: 'open triangle', tipSize: 1.5 }],
  ['double-headed', { start: 'stealth' }],
  ['no tip', { end: 'none' }],
  ['start none', { start: 'none' }],
  ['tip size alone', { tipSize: 0.5 }],
  ['segment with a tip', { kind: 'segment', end: 'to' }],
  ['middle arrow', { kind: 'segment', middle: true }],
  ['middle arrow, own tip', { middle: true, end: 'triangle', tipSize: 1.2 }],
  ['one tick', { kind: 'segment', ticks: 1 }],
  ['two ticks on a vector', { ticks: 2 }],
  ['three ticks and a middle arrow', { kind: 'segment', ticks: 3, middle: true }],
  ['seven ticks', { kind: 'segment', ticks: 7 }],
  ['line', { kind: 'line' }],
  ['line with a label', { kind: 'line', label: { text: '$l$', pos: 0.96, side: 'above' }, colour: 'red', dash: 'dashed' }],
  ['line, label where clear', { kind: 'line', label: { text: '$\\ell$' } }],
  ['highlight', { kind: 'highlight' }],
  ['highlight of its own', { kind: 'highlight', width: 4, colour: 'orange', opacity: 0.5, dash: 'dashed' }],
  ['highlight, dashed ignored', { kind: 'highlight', dashed: true, colour: '', label: { text: 'not written' } }],
  ['label with a look', { label: { text: '$\\mathbf{a}$', side: 'above', size: 'footnotesize', colour: 'red' } }],
  ['label where clear', { label: { text: '$\\mathbf{a}$' } }],
  ['label beside', { label: { text: '$\\mathbf{a}+\\mathbf {b}$', side: 'beside', pos: 0.3 } }],
  ['label, normalsize and black', { label: { text: 'a 50\\% load', side: 'below left', size: 'normalsize', colour: 'black' } }],
  ['empty label', { label: { text: '  ', side: 'above' } }],
  ['siunitx in a label', { label: { text: '\\qty{5}{\\newton}', side: 'above' } }],
  ['amssymb in a label', { label: { text: '$\\mathbb{R}^2$', side: 'right' } }]
];
for (const [name, patch] of LINKS) {
  add(`link: ${name}`, drawing(AB, [link(patch)]));
  add(`link: ${name}, styled`, drawing(AB, [link(patch)]), STYLED);
}
// a vector takes the line thickness while the Style has none for vectors
add('link: vector, line thickness only', drawing(AB, [link()]), { width: 'thick' });
add('link: upright', drawing([pt('A', 0, 0), pt('B', 0, 3)], [link({ label: { text: '$\\mathbf{a}$' } })]));
add('link: flat', drawing([pt('A', 0, 0), pt('B', 3, 0)], [link({ label: { text: '$\\mathbf{a}$' } })]));
add('link: no length', drawing([pt('A', 1, 1), pt('B', 1, 1)], [link({ kind: 'line' }), link({ id: 'v', label: { text: '$a$' } })]));

const ITEMS: [string, Item, VPoint[]?][] = [
  ['polygon', { id: 'p', kind: 'polygon', points: ['A', 'B', 'C'] }],
  ['polygon, filled', { id: 'p', kind: 'polygon', points: ['A', 'B', 'C'], fill: 'blue!10', fillOpacity: 0.5, colour: 'blue', width: 'thick', opacity: 0.8 }],
  ['polygon, picked fill', { id: 'p', kind: 'polygon', points: ['A', 'B', 'C'], fill: '#000080', dash: 'dotted' }],
  ['polygon, black fill', { id: 'p', kind: 'polygon', points: ['A', 'B', 'C'], fill: 'black', fillOpacity: 1 }],
  ['drop', { id: 'd', kind: 'drop', from: 'B', axis: 'x' }],
  ['drop to y', { id: 'd', kind: 'drop', from: 'B', axis: 'y', width: 0.3 }],
  ['drop to both', { id: 'd', kind: 'drop', from: 'B', axis: 'both', dash: 'dotted', colour: 'gray' }],
  ['drop, solid', { id: 'd', kind: 'drop', from: 'B', axis: 'x', dash: 'solid', opacity: 0.5 }],
  ['right', { id: 'r', kind: 'right', at: 'A', toward: 'B' }],
  ['right, flipped', { id: 'r', kind: 'right', at: 'A', toward: 'B', flip: true, width: 'thick', colour: 'red' }],
  ['right, on itself', { id: 'r', kind: 'right', at: 'A', toward: 'A' }],
  ['note', { id: 't', kind: 'text', panel: 'g1', x: 1, y: 1, text: 'Hi' }],
  ['note with a look', { id: 't', kind: 'text', panel: 'g1', x: 1.2345, y: -1, text: '$\\mathbf{F}=m\\mathbf{a}$', size: 'Large', colour: '#00ff00' }],
  ['angle', { id: 'n', kind: 'angle', at: 'A', from: 'B', to: 'C' }],
  ['angle, labelled', { id: 'n', kind: 'angle', at: 'A', from: 'B', to: 'C', label: { text: '$\\theta$' } }],
  ['angle, double', { id: 'n', kind: 'angle', at: 'A', from: 'B', to: 'C', radius: 0.8, double: true, colour: 'red', label: { text: '$\\theta$', size: 'small' } }],
  ['angle, arrow', { id: 'n', kind: 'angle', at: 'A', from: 'C', to: 'B', radius: 1.2, arrow: true, dash: 'dashed', width: 'thick', opacity: 0.6, label: { text: '$45^\\circ$', colour: 'blue', size: 'tiny' } }],
  ['angle, empty label with a look', { id: 'n', kind: 'angle', at: 'A', from: 'B', to: 'C', label: { text: '', size: 'small' } }],
  ['angle at its own side', { id: 'n', kind: 'angle', at: 'A', from: 'A', to: 'C' }],
  ['circle', { id: 'c', kind: 'circle', centre: 'A', through: 'B' }],
  ['circle, filled', { id: 'c', kind: 'circle', centre: 'A', through: 'B', fill: 'yellow!30', fillOpacity: 0.4, colour: 'orange', width: 1.2, dash: 'dash dot' }],
  ['circle of no radius', { id: 'c', kind: 'circle', centre: 'A', through: 'A' }],
  ['arc', { id: 'c', kind: 'circle', centre: 'A', through: 'B', to: 'C' }],
  ['arc the other way', { id: 'c', kind: 'circle', centre: 'A', through: 'C', to: 'B', fill: 'black' }],
  ['arc all the way', { id: 'c', kind: 'circle', centre: 'A', through: 'B', to: 'B' }],
  ['eqline', { id: 'e', kind: 'eqline', panel: 'g1', a: 1, b: 2, c: -4, label: { text: '$x+2y-4=0$' } }],
  ['eqline, upright', { id: 'e', kind: 'eqline', panel: 'g1', a: 1, b: 0, c: -1, colour: 'red', label: { text: '$x=1$', side: 'beside' } }],
  ['eqline, flat', { id: 'e', kind: 'eqline', panel: 'g1', a: 0, b: -2, c: 1, dash: 'dashed', label: { text: '$y=\\frac{1}{2}$', pos: 0.8, side: 'above', size: 'small' } }],
  ['eqline, outside', { id: 'e', kind: 'eqline', panel: 'g1', a: 1, b: 0, c: -50 }],
  ['eqline, no line', { id: 'e', kind: 'eqline', panel: 'g1', a: 0, b: 0, c: 3, label: { text: 'none' } }],
  ['axes', { id: 'ax', kind: 'axes', panel: 'g1', x: [-1.5, 4.5], y: [-1, 3.5], ticks: true }],
  ['axes with O', { id: 'ax', kind: 'axes', panel: 'g1', x: [-1, 3], y: [-1, 3], origin: true }],
  ['axes of their own', { id: 'ax', kind: 'axes', panel: 'g1', x: [-1, 2], y: [-1, 1.5], ticks: true, colour: 'gray', width: 'thick', tip: 'latex', tick: 0.1, step: 0.5, numbers: 'tiny', grid: true, gridColour: 'blue!20', gridWidth: 0.2 }],
  ['axes, no tips, a grid', { id: 'ax', kind: 'axes', panel: 'g1', x: [-1, 2], y: [-1, 1], tip: 'none', grid: true }],
  ['axes, named', { id: 'ax', kind: 'axes', panel: 'g1', x: [0, 5], y: [0, 4], names: ['$t$ (\\unit{\\second})', '$\\mathbf{v}$'], ticks: true, step: 2, numbers: 'normalsize' }],
  ['axes, a long way', { id: 'ax', kind: 'axes', panel: 'g1', x: [-40, 40], y: [-0.4, 0.4], ticks: true, step: 0.1, tick: 0.02 }],
  ['axes, backwards', { id: 'ax', kind: 'axes', panel: 'g1', x: [3, -2], y: [2, -1], ticks: true, grid: true, step: 1.5 }]
];
for (const [name, item, extra] of ITEMS) {
  add(`item: ${name}`, drawing([...ABC, ...(extra ?? [])], [item]));
  add(`item: ${name}, styled`, drawing([...ABC, ...(extra ?? [])], [item]), { ...STYLED, scale: 1.5 });
}

const P = (patch: Partial<VPoint>): VPoint => pt('P', 1, 1, { dot: true, label: { text: '$P$', side: 'above' }, ...patch });
const POINTS: [string, VPoint][] = [
  ['dot', P({})],
  ['open', P({ size: 1.5, shape: 'open', colour: 'red' })],
  ['open, black', P({ shape: 'open' })],
  ['cross', P({ shape: 'cross', label: { text: '$P$', side: 'above', size: 'small', colour: 'teal' } })],
  ['cross, no label', P({ shape: 'cross', label: undefined, size: 3.5, colour: '#aa0000' })],
  ['coloured', P({ colour: 'blue', label: { text: '$P$', side: 'below right', dist: 2 } })],
  ['label alone', P({ dot: undefined, label: { text: '$P(1,1)$', side: 'left', dist: 0.5, size: 'large' } })],
  ['label where clear', P({ label: { text: '$P$' } })],
  ['bare', P({ dot: undefined, label: undefined })],
  ['odd name', pt('P', 1, 1, { name: "P'_1", dot: true, label: { text: "$P'_1$" } })],
  ['no name', pt('P', 1, 1, { name: '', dot: true })]
];
for (const [name, point] of POINTS) {
  add(`point: ${name}`, drawing([point], []));
  add(`point: ${name}, styled`, drawing([point], []), { pointSize: 3, colour: 'blue' });
}
add('point: two of a name', drawing([pt('A', 0, 0), pt('A2', 1, 0, { name: 'A' }), pt('A3', 2, 0, { name: 'A' }), pt('B', 0, 1, { panel: 'g2', name: 'A' })], [], [{ id: 'g1', shift: 0 }, { id: 'g2', shift: 4 }]));
add('point: in no panel', drawing([pt('A', 0, 0), pt('Z', 1, 1, { panel: 'gone' })], [{ id: 'v', kind: 'vector', a: 'A', b: 'Z' }]));
add('empty', M.emptyVectors());
add('not a drawing', { nothing: true } as unknown as VectorModel);
add('no panels', { points: AB, items: [link()] } as unknown as VectorModel);

// ─── constructions ───

const O = pt('O', 0, 0);
const FOUR = [O, pt('A', 3.8, 2.9), pt('B', 5.3, 0), pt('C', 1, 3)];
const built = (name: string, of: M.Construction, points: VPoint[] = FOUR, more: Partial<VPoint> = {}) =>
  add(`construction: ${name}`, drawing([...points, pt('X', 0, 0, { of, dot: true, label: { text: '$X$' }, ...more })], [{ id: 'v', kind: 'vector', a: 'O', b: 'X' }]));
built('mid', { kind: 'mid', a: 'A', b: 'B' });
built('ratio 1:2', { kind: 'ratio', a: 'A', b: 'B', m: 1, n: 2 });
built('ratio 3:1 marked', { kind: 'ratio', a: 'A', b: 'B', m: 3, n: 1, marks: 'above right' });
built('ratio 2.5:1.5', { kind: 'ratio', a: 'A', b: 'B', m: 2.5, n: 1.5, marks: 'below' });
built('ratio 1:-1', { kind: 'ratio', a: 'A', b: 'B', m: 1, n: -1 });
built('foot', { kind: 'foot', p: 'C', a: 'O', b: 'B' });
built('foot on a point', { kind: 'foot', p: 'C', a: 'B', b: 'B' });
built('sum', { kind: 'sum', u: 'A', v: 'C' });
built('sum from B', { kind: 'sum', u: 'A', v: 'C', o: 'B' });
built('diff', { kind: 'diff', u: 'A', v: 'C' });
built('diff from B', { kind: 'diff', u: 'A', v: 'C', o: 'B' });
built('meet', { kind: 'meet', a: 'O', b: 'A', c: 'B', d: 'C' });
built('meet, parallel', { kind: 'meet', a: 'O', b: 'A', c: 'B', d: 'C' }, [O, pt('A', 3.8, 2.9), pt('B', 5.3, 0), pt('C', 9.1, 2.9)]);
built('scale 2', { kind: 'scale', a: 'O', b: 'A', k: 2 });
built('scale -0.5', { kind: 'scale', a: 'A', b: 'C', k: -0.5 });
built('reflect', { kind: 'reflect', p: 'C', a: 'O', b: 'B' });
built('perp', { kind: 'perp', p: 'C', a: 'O', b: 'B' });
built('perp, bare', { kind: 'perp', p: 'C', a: 'O', b: 'B' }, FOUR, { dot: undefined, label: undefined });
built('parent gone', { kind: 'mid', a: 'A', b: 'nowhere' }, FOUR, { x: 2, y: 2 });
built('a loop', { kind: 'mid', a: 'A', b: 'X' }, FOUR, { x: 1, y: -1 });
add(
  'construction: a chain, written after its parents',
  drawing(
    [pt('G', 0, 0, { of: { kind: 'meet', a: 'A', b: 'D', c: 'B', d: 'E' }, dot: true }), pt('D', 0, 0, { of: { kind: 'mid', a: 'B', b: 'C' } }), pt('E', 0, 0, { of: { kind: 'mid', a: 'C', b: 'A' } }), pt('A', 0, 0), pt('B', 6, 0), pt('C', 2, 4)],
    [{ id: 'p', kind: 'polygon', points: ['A', 'B', 'C'] }]
  )
);
{
  const line: Item = { id: 'e', kind: 'eqline', panel: 'g1', a: 4, b: 1, c: -9, label: { text: '$4x+y-9=0$' } };
  const cut = (id: string, axis: 'x' | 'y') => pt(id, 0, 0, { of: { kind: 'intercept', line: 'e', axis }, dot: true, shape: 'cross', label: { text: `$${id}$` } });
  add('construction: intercepts', drawing([cut('X', 'x'), cut('Y', 'y')], [line]));
  add('construction: a flat line has no x intercept', drawing([cut('X', 'x'), cut('Y', 'y')], [{ ...line, a: 0 }]));
  add('construction: an intercept whose line is gone', drawing([{ ...cut('X', 'x'), x: 2, y: 0 }], []));
}

// ─── the tools, each used once and its drawing written ───

{
  const base = (): VectorModel => drawing([O, pt('A', 3.8, 2.9, { colour: 'red' }), pt('B', 5.3, 0), pt('C', 1, 3)], [{ id: 'v', kind: 'vector', a: 'O', b: 'A', label: { text: '$\\mathbf{v}$' } }]);
  const TOOLS: [string, string[]][] = [
    ['vector', ['O', 'B']], ['segment', ['A', 'B']], ['line', ['A', 'C']], ['highlight', ['O', 'B']], ['drop', ['A']], ['dropBoth', ['A']], ['right', ['B', 'O']],
    ['polygon', ['O', 'B', 'A', 'C']], ['mid', ['A', 'B']], ['ratio', ['A', 'B']], ['foot', ['C', 'O', 'B']], ['sum', ['A', 'C']], ['diff', ['A', 'C']],
    ['ticks', ['O', 'A']], ['ticks', ['A', 'B']], ['circle', ['O', 'C']], ['arc', ['O', 'B', 'C']], ['angle', ['O', 'B', 'A']], ['angle', ['O', 'A', 'B']],
    ['meet', ['O', 'A', 'B', 'C']], ['reflect', ['C', 'O', 'B']], ['scale', ['O', 'A']], ['scale', ['B', 'C']], ['place', ['O', 'A', 'C']], ['parallel', ['O', 'B', 'C']], ['perp', ['O', 'B', 'C']]
  ];
  for (const [tool, picks] of TOOLS)
    for (const styled of [true, false]) {
      const made = M.applyTool(base(), tool, picks, styled);
      if (made) add(`tool: ${tool} ${picks.join('')}${styled ? '' : ', an old Style'}`, made.model, styled ? { vectorWidth: 'very thick' } : {});
    }
  add('tool: axes', M.newAxes(base(), 'g1').model);
  add('tool: axes on an empty panel', M.newAxes(M.emptyVectors(), 'g1').model);
  add('tool: eqline', M.newEqLine(base(), 'g1').model);
  let e = M.newEqLine(M.newAxes(M.emptyVectors(), 'g1').model, 'g1');
  add('tool: eqline on axes', e.model);
  add('tool: eqline, changed', M.setEquation(M.setEquation(e.model, e.id, { a: -3 }), e.id, { c: 2.5 }));
  let panels = M.addPanel(M.addPanel(M.dividingSegment()));
  panels = M.addPoint(panels, panels.panels[1].id, { x: 0, y: 0 }).model;
  panels = M.addPoint(panels, panels.panels[1].id, { x: 2, y: 1 }).model;
  panels = M.addPoint(panels, panels.panels[2].id, { x: 1, y: 1 }, true).model;
  add('tool: panels and points', panels);
  add('tool: panels, scaled', panels, { scale: 0.8, notation: 'vec' });
  const pasted = M.pasteInto(M.dividingSegment(), M.copyIds(M.dividingSegment(), ['m', 'AB']), 'g1', { x: 0.5, y: -0.5 });
  add('tool: pasted', pasted.model);
}
add('panels: a caption on one', drawing(AB, [link()], [{ id: 'g1', shift: 0, caption: 'Figure' }]));
add('panels: a caption under axes', drawing(AB, [link(), { id: 'ax', kind: 'axes', panel: 'g1', x: [-1, 3], y: [-1, 2] }], [{ id: 'g1', shift: 0, caption: '(a) $\\mathbf{a}$' }]), { notation: 'vv' });
add('panels: shifted alone', drawing(AB, [link()], [{ id: 'g1', shift: 2.5 }]));
add('panels: blank caption', drawing(AB, [link()], [{ id: 'g1', shift: 0, caption: '  ' }]));

// ─── labels kept clear: drawings from a seed, every label left to the spacing ───

{
  let seed = 20261130;
  const rnd = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) | 0;
    return (seed >>> 8) / 0x1000000;
  };
  const half = (lo: number, hi: number) => Math.round((lo + rnd() * (hi - lo)) * 2) / 2;
  const pick = <T,>(list: T[]) => list[Math.floor(rnd() * list.length)];
  for (let n = 0; n < 70; n += 1) {
    const count = 3 + Math.floor(rnd() * 5);
    const points: VPoint[] = Array.from({ length: count }, (_, i) => {
      const id = 'ABCDEFGH'[i];
      const text = pick([`$${id}$`, `$${id}(${half(-3, 3)},${half(-3, 3)})$`, `$${id}_1$`, '']);
      return pt(id, half(-3, 5), half(-3, 4), { ...(rnd() < 0.7 && { dot: true }), ...(text && { label: { text, ...(rnd() < 0.2 && { side: pick(M.SIDES) }) } }) });
    });
    const items: Item[] = [];
    for (let i = 0; i < count; i += 1) {
      const [a, b] = [points[i].id, points[(i + 1 + Math.floor(rnd() * (count - 1))) % count].id];
      if (a === b) continue;
      const text = pick(['$\\mathbf{a}$', '$\\mathbf{F}_1$', '$\\mathbf{a}+\\mathbf{b}$', '$2\\mathbf{v}$', '$l$', '']);
      const side = pick([undefined, undefined, 'beside', 'beside', pick(M.SIDES)]);
      items.push({ id: `l${i}`, kind: pick(['vector', 'vector', 'segment', 'line']), a, b, ...(text && { label: { text, ...(side && { side }), ...(rnd() < 0.3 && { pos: half(0, 2) / 2 }) } }) });
    }
    if (rnd() < 0.4) items.push({ id: 'ax', kind: 'axes', panel: 'g1', x: [-3.5, 5.5], y: [-3.5, 4.5], ...(rnd() < 0.7 && { ticks: true }), ...(rnd() < 0.3 && { origin: true }) });
    if (rnd() < 0.3) items.push({ id: 'ang', kind: 'angle', at: points[0].id, from: points[1].id, to: points[2].id, label: { text: '$\\theta$' } });
    if (rnd() < 0.3) items.push({ id: 'cir', kind: 'circle', centre: points[0].id, through: points[1].id, ...(rnd() < 0.5 && { to: points[2].id }) });
    if (rnd() < 0.3) items.push({ id: 'pol', kind: 'polygon', points: points.slice(0, 3).map((p) => p.id), ...(rnd() < 0.5 && { fill: 'gray!20' }) });
    if (rnd() < 0.3) items.push({ id: 'note', kind: 'text', panel: 'g1', x: half(-3, 5), y: half(-3, 4), text: 'Note' });
    if (rnd() < 0.3) items.push({ id: 'eq', kind: 'eqline', panel: 'g1', a: half(-2, 2), b: half(-2, 2), c: half(-3, 3), label: { text: '$l_2$', ...(rnd() < 0.5 && { side: 'beside' as const }) } });
    if (rnd() < 0.2) items.push({ id: 'dr', kind: 'drop', from: points[1].id, axis: pick(['x', 'y', 'both']) });
    if (rnd() < 0.2) items.push({ id: 'rt', kind: 'right', at: points[0].id, toward: points[1].id });
    add(`clear ${n}`, drawing(points, items), pick([{}, {}, { scale: 1.5 }, { scale: 0.6, pointSize: 4 }, { notation: 'arrow' }]));
  }
}

writeFileSync(`${out}/vectors.json`, JSON.stringify(cases, null, 0).replace(/\},\{"name"/g, '},\n{"name"') + '\n');

// ─── group edits: the model before and after ───

const edits: unknown[] = [];
const edit = (name: string, op: string, args: unknown[], before: VectorModel, after: unknown) => edits.push({ name, op, args, before: JSON.parse(JSON.stringify(before)), after: JSON.parse(JSON.stringify(after)) });
{
  const m: VectorModel = drawing(
    [O, pt('A', 2, 0), pt('B', 0, 1), pt('M', 0, 0, { of: { kind: 'mid', a: 'O', b: 'A' }, label: { text: '$M$', side: 'above left' } }), pt('R', 1, 0, { of: { kind: 'ratio', a: 'O', b: 'A', m: 1, n: 1, marks: 'above right' } })],
    [
      { id: 'v', kind: 'vector', a: 'O', b: 'A', label: { text: '$a$', side: 'below right' } },
      { id: 'w', kind: 'segment', a: 'A', b: 'B', label: { text: '$b$', side: 'beside' } },
      { id: 'n', kind: 'angle', at: 'O', from: 'A', to: 'B' },
      { id: 'c', kind: 'circle', centre: 'O', through: 'A', to: 'B' },
      { id: 'r', kind: 'right', at: 'O', toward: 'A' },
      { id: 'e', kind: 'eqline', panel: 'g1', a: 1, b: 1, c: -2, label: { text: '$x+y-2=0$', side: 'above' } },
      { id: 't', kind: 'text', panel: 'g1', x: 1, y: 1, text: 'T' },
      { id: 'p', kind: 'polygon', points: ['O', 'A', 'B'] }
    ]
  );
  const all = ['v', 'w', 'n', 'c', 'r', 'e', 't', 'p'];
  const SELECTIONS: [string, string[]][] = [['all', all], ['a vector', ['v']], ['a point', ['A']], ['a line and a note', ['e', 't']], ['a constructed point', ['M']], ['nothing', []], ['the angle', ['n']], ['everything', ['O', 'A', 'B', 'M', 'R', ...all]]];
  for (const [what, ids] of SELECTIONS) {
    edit(`move ${what}`, 'move', [ids, { x: 1, y: 2 }], m, M.moveIds(m, ids, { x: 1, y: 2 }));
    edit(`move ${what} a tenth`, 'move', [ids, { x: -0.05, y: 0.1 }], m, M.moveIds(m, ids, { x: -0.05, y: 0.1 }));
    for (const degrees of [90, 45, 15, -30]) edit(`turn ${what} ${degrees}`, 'turn', [ids, degrees], m, M.turnIds(m, ids, degrees));
    for (const axis of ['x', 'y'] as const) {
      edit(`mirror ${what} ${axis}`, 'mirror', [ids, axis], m, M.mirrorIds(m, ids, axis));
      edit(`mirror ${what} ${axis} twice`, 'mirror', [ids, axis], M.mirrorIds(m, ids, axis), M.mirrorIds(M.mirrorIds(m, ids, axis), ids, axis));
    }
    edit(`colour ${what}`, 'restyle', [ids, 'colour', 'red'], m, M.restyleIds(m, ids, { colour: 'red' }));
    edit(`width ${what}`, 'restyle', [ids, 'width', 1.5], m, M.restyleIds(m, ids, { width: 1.5 }));
    edit(`no colour ${what}`, 'restyle', [ids, 'colour', null], M.restyleIds(m, ids, { colour: 'red', width: 'thick' }), M.restyleIds(M.restyleIds(m, ids, { colour: 'red', width: 'thick' }), ids, { colour: undefined }));
    edit(`remove ${what}`, 'remove', [ids], m, M.removeIds(m, ids));
    edit(`copy ${what}`, 'copy', [ids], m, M.copyIds(m, ids));
  }
  for (const box of [{ minX: -0.5, maxX: 2.5, minY: -0.5, maxY: 0.5 }, { minX: -5, maxX: 5, minY: -5, maxY: 5 }, { minX: 0.5, maxX: 1.5, minY: 0.5, maxY: 1.5 }])
    edit('a marquee', 'inside', ['g1', box], m, M.idsInside(m, 'g1', box));
  for (const [key, value] of [['a', 4], ['b', 0], ['c', -9], ['a', 0]] as const) edit(`equation ${key} = ${value}`, 'equation', ['e', key, value], m, M.setEquation(m, 'e', { [key]: value }));
  const e = M.newEqLine(M.emptyVectors(), 'g1');
  for (const [key, value] of [['a', 4], ['b', 1], ['c', -8], ['a', 0], ['b', 0]] as const) edit(`a new line's ${key} = ${value}`, 'equation', [e.id, key, value], e.model, M.setEquation(e.model, e.id, { [key]: value }));
  const three = M.projections();
  edit('remove a panel', 'remove', [['b']], three, M.removeIds(three, ['b']));
  edit('remove every panel', 'remove', [['a', 'b', 'c']], three, M.removeIds(three, ['a', 'b', 'c']));
  edit('a marquee in the third panel', 'inside', ['c', { minX: -3, maxX: 1, minY: -1, maxY: 3 }], three, M.idsInside(three, 'c', { minX: -3, maxX: 1, minY: -1, maxY: 3 }));
}
writeFileSync(`${out}/vectors-edits.json`, JSON.stringify(edits, null, 0).replace(/\},\{"name"/g, '},\n{"name"') + '\n');
console.log(cases.length, 'cases', edits.length, 'edits');
