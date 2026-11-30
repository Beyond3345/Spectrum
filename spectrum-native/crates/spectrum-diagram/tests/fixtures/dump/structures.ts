// What 2.8.1's Structures mode solves and writes, for studios/structures/tests.rs to do again:
//   SPECTRUM_NODE_MODULES=<repo>/node_modules node build.mjs structures
// structures.json: drawings and styles with the TikZ 2.8 writes for them, its status, reactions and member forces.
// structures-edits.json: the model's edits (tools, group edits, units) with the model before and after.
import { writeFileSync } from 'node:fs';
import { structureCode } from '../../../../../../apps/frontend/src/diagram/modes/structures/code';
import { buildScene, readStyle } from '../../../../../../apps/frontend/src/diagram/modes/structures/draw';
import * as M from '../../../../../../apps/frontend/src/diagram/modes/structures/model';
import type { Part, SNode, StructureModel, SupportType } from '../../../../../../apps/frontend/src/diagram/modes/structures/model';
import { displacementAt, forcesAt, solve } from '../../../../../../apps/frontend/src/diagram/modes/structures/solve';
import * as T from '../../../../../../apps/frontend/src/diagram/modes/structures/templates';

const out = process.argv[2];
type Style = Record<string, unknown>;
const cases: unknown[] = [];
const kept = <V>(v: V): V => JSON.parse(JSON.stringify(v)) as V;
const n = (v: number) => (Number.isFinite(v) ? v : null);

const add = (name: string, raw: StructureModel, style: Style = {}) => {
  const model = kept(raw);
  const code = structureCode(model, style);
  const s = solve(M.asStructure(model));
  const all = M.members(model);
  const forces = Object.fromEntries(
    all.map((m) => {
      const L = M.frameOf(model, m).length;
      const at = [0, L / 3, L / 2, L].map((x) => ({ ...forcesAt(s, m.id, x), ...displacementAt(s, m.id, x) }));
      return [m.id, at.map((f) => [n(f.N), n(f.V), n(f.M), n(f.u), n(f.v)])];
    })
  );
  // the canvas's own scene: how many items each block has
  const canvas = buildScene(M.asStructure(model), s, readStyle(style), true).blocks.map((b) => [b.title, b.items.length]);
  cases.push({ name, model, style, ...code, status: s.status, notes: s.notes, reactions: s.reactions, tiny: s.tiny, forces, canvas });
};

// ─── the starters, in every view and Style ───

const STARTERS: Record<string, () => StructureModel> = {
  sampleBeam: M.sampleBeam,
  cantilever: T.cantilever,
  overhangingBeam: T.overhangingBeam,
  proppedCantilever: T.proppedCantilever,
  twoSpanBeam: T.twoSpanBeam,
  hingedBeam: T.hingedBeam,
  triangularLoad: T.triangularLoad,
  prattTruss: T.prattTruss,
  howeTruss: T.howeTruss,
  warrenTruss: T.warrenTruss,
  portalFrame: T.portalFrame,
  threeHingedFrame: T.threeHingedFrame,
  inclinedMember: T.inclinedMember
};
const VIEWS = ['loading', 'fbd', 'diagrams', 'forces', 'joint', 'section'];
const STYLES: [string, Style][] = [
  ['plain', {}],
  ['new', { moments: 'tension', siUnits: true }],
  ['positive', { moments: 'positive', siUnits: true, figures: 4 }],
  ['physics', { siUnits: true, physics: true, figures: 2 }],
  ['wide', { width: 14, names: false }],
  ['small', { width: 3, figures: 5 }],
  ['fit', { deflection: 'fit', positions: true, siUnits: true }],
  ['times', { deflection: 50, positions: true }],
  ['looks', { diagrams: { axial: { on: false }, shear: { fill: '#336699', opacity: 0.5 }, moment: { fill: 'orange!30' } } }],
  ['only moment', { diagrams: { shear: { on: false }, axial: { on: false } }, deflection: 'fit' }],
  ['kip', { units: 'kip-ft', siUnits: true }],
  ['mm', { units: 'N-mm' }],
  ['odd', { view: 'plan', moments: 'up', units: 'tonnes', figures: 9, width: 40, grid: 7, diagrams: 3, deflection: -1, positions: 'yes' }]
];
for (const [name, make] of Object.entries(STARTERS)) {
  // every view plain and as a new drawing has it; each other Style on one view, taken in turn
  const turn = Object.keys(STARTERS).indexOf(name);
  STYLES.forEach(([label, style], j) => {
    for (const view of j < 2 ? VIEWS : [VIEWS[(turn + j) % VIEWS.length]]) add(`${name} ${view} ${label}`, make(), { view, ...style });
  });
  const model = make();
  for (const node of model.nodes) add(`${name} joint ${node.id}`, model, { view: 'joint', joint: node.id, siUnits: true });
  for (const cut of model.parts.filter((p) => p.kind === 'cut')) {
    add(`${name} cut ${cut.id}`, model, { view: 'section', cut: cut.id, siUnits: true });
    add(`${name} cut ${cut.id} flipped`, { ...model, parts: model.parts.map((p) => (p.id === cut.id ? { ...p, flip: true } : p)) }, { view: 'section', cut: cut.id });
  }
}

// ─── drawings of their own ───

const node = (id: string, x: number, y: number, more: Partial<SNode> = {}): SNode => ({ id, x, y, name: id, ...more });
const beam = (id: string, a: string, b: string, more: object = {}): Part => ({ id, kind: 'member', a, b, ...more });
const bar = (id: string, a: string, b: string, more: object = {}): Part => ({ id, kind: 'member', a, b, bar: true, ...more });
const support = (id: string, at: string, type: SupportType, more: object = {}): Part => ({ id, kind: 'support', node: at, type, ...more });
const udl = (id: string, member: string, from: number, to: number, w1: number, w2 = w1, more: object = {}): Part => ({ id, kind: 'dist', member, from, to, w1, w2, angle: -90, ...more });
const force = (id: string, on: M.Place, value: number, angle = -90, more: object = {}): Part => ({ id, kind: 'force', on, value, angle, ...more });
const moment = (id: string, on: M.Place, value: number, more: object = {}): Part => ({ id, kind: 'moment', on, value, ...more });
const everyView = (name: string, model: StructureModel, style: Style = {}) => {
  for (const view of VIEWS) add(`${name} ${view}`, model, { view, siUnits: true, ...style });
};

const span: SNode[] = [node('A', 0, 0), node('B', 6, 0)];
everyView('empty', M.emptyStructure());
everyView('nodes alone', { nodes: span, parts: [] });
everyView('no supports', { nodes: span, parts: [beam('m', 'A', 'B'), udl('w', 'm', 0, 6, 10)] });
everyView('two rollers', { nodes: span, parts: [beam('m', 'A', 'B'), support('a', 'A', 'roller'), support('b', 'B', 'roller'), force('f', { member: 'm', at: 2 }, 10, -60)] });
everyView('a mechanism', { nodes: [...span, node('C', 3, 0, { hinge: true })], parts: [beam('m', 'A', 'C'), beam('k', 'C', 'B'), support('a', 'A', 'pin'), support('b', 'B', 'roller'), force('f', { node: 'C' }, 10)] });
everyView('a loaded bar', { nodes: [...span, node('C', 3, 3)], parts: [bar('m', 'A', 'B'), bar('k', 'A', 'C'), bar('l', 'C', 'B'), support('a', 'A', 'pin'), support('b', 'B', 'roller'), force('f', { member: 'm', at: 2 }, 10)] });
everyView('fixed both ends', { nodes: span, parts: [beam('m', 'A', 'B'), support('a', 'A', 'fixed', { angle: -90 }), support('b', 'B', 'fixed', { angle: 90 }), udl('w', 'm', 0, 6, 10)] });
everyView('springs', { nodes: [...span, node('C', 3, 0)], parts: [beam('m', 'A', 'C', { EI: 2000 }), beam('k', 'C', 'B', { EI: 2000 }), support('a', 'A', 'pin'), support('b', 'B', 'roller'), support('c', 'C', 'spring', { k: 500 }), udl('w', 'm', 0, 3, 10), udl('v', 'k', 0, 3, 10)] }, { deflection: 'fit' });
everyView('a turning spring', { nodes: span, parts: [beam('m', 'A', 'B', { EI: 5000 }), support('a', 'A', 'rotspring', { k: 2000 }), support('b', 'B', 'roller'), force('f', { member: 'm', at: 3 }, 20)] }, { deflection: 100, positions: true });
everyView('a guided end', { nodes: span, parts: [beam('m', 'A', 'B'), support('a', 'A', 'fixed', { angle: -90 }), support('b', 'B', 'guided', { angle: 90 }), force('f', { node: 'B' }, 10)] });
everyView('a settlement', { nodes: [...span, node('C', 12, 0)], parts: [beam('m', 'A', 'B', { EI: 20000 }), beam('k', 'B', 'C', { EI: 20000 }), support('a', 'A', 'pin'), support('b', 'B', 'roller', { settle: 0.01 }), support('c', 'C', 'roller')] }, { deflection: 'fit' });
everyView('an inclined roller', { nodes: span, parts: [beam('m', 'A', 'B'), support('a', 'A', 'pin'), support('b', 'B', 'roller', { angle: 30 }), force('f', { member: 'm', at: 2 }, 12, -90, { label: '$P$' })] });
everyView('a shear release', { nodes: [node('A', 0, 0), node('B', 3, 0, { shear: true }), node('C', 6, 0)], parts: [beam('m', 'A', 'B'), beam('k', 'B', 'C'), support('a', 'A', 'fixed', { angle: -90 }), support('c', 'C', 'fixed', { angle: 90 }), force('f', { member: 'm', at: 1.5 }, 10)] });
everyView('released ends', { nodes: [node('A', 0, 0), node('B', 4, 0), node('C', 4, 3)], parts: [beam('m', 'A', 'B', { release: [false, true] }), beam('k', 'B', 'C', { release: [true, false] }), support('a', 'A', 'fixed', { angle: -90 }), support('c', 'C', 'fixed', { angle: 180 }), udl('w', 'm', 1, 3, 4, 8), moment('q', { member: 'm', at: 2 }, 6, { cw: true })] });
everyView('loads of every kind', {
  nodes: [node('A', 0, 0), node('B', 8, 0), node('C', 8, 4, { name: undefined })],
  parts: [
    beam('m', 'A', 'B'),
    beam('k', 'B', 'C', { EI: 2, EA: 3 }),
    support('a', 'A', 'pin'),
    support('c', 'C', 'pin', { angle: 180 }),
    udl('w', 'm', 1, 7, -6, 9, { label: '$w(x)$' }),
    udl('v', 'k', 0, 4, 5, 5, { perp: true }),
    udl('u', 'm', 0, 2, 3, 0, { angle: -60 }),
    force('f', { member: 'm', at: 4 }, -8, -90),
    force('g', { member: 'k', at: 2 }, 6, 0, { perp: true }),
    force('h', { node: 'B' }, 4, 200),
    moment('p', { node: 'B' }, -7),
    moment('q', { member: 'm', at: 6 }, 3, { cw: true, label: '$M_0$' }),
    { id: 'd1', kind: 'dim', a: 'A', b: 'B', dir: 'h', offset: -1.5 },
    { id: 'd2', kind: 'dim', a: 'B', b: 'C', dir: 'v', offset: 1.2, label: '$h$' },
    { id: 'd3', kind: 'dim', a: 'A', b: 'C', dir: 'aligned', offset: 0.8 },
    { id: 'd4', kind: 'dim', a: 'A', b: 'B', dir: 'h', offset: 1 },
    { id: 'd5', kind: 'dim', a: 'B', b: 'C', dir: 'v', offset: -0.7 },
    { id: 'n1', kind: 'label', at: { x: 4, y: 2 }, text: 'A note with 50% of $x$' },
    { id: 'g1', kind: 'angle', node: 'A', from: 0, to: 26.565, label: '$\\alpha$' },
    { id: 'g2', kind: 'angle', node: 'B', from: 90, to: 20 },
    { id: 'x1', kind: 'axes', at: { x: -1, y: 2 } },
    { id: 'c1', kind: 'cut', p: { x: 5, y: 2 }, q: { x: 5, y: -2 } }
  ]
});
everyView('colours and widths', {
  nodes: span,
  parts: [
    beam('m', 'A', 'B', { colour: 'blue!60', width: 'very thick' }),
    support('a', 'A', 'pin', { colour: 'red' }),
    support('b', 'B', 'roller', { colour: '#336699', width: 2 }),
    udl('w', 'm', 0, 6, 10, 10, { colour: 'teal', width: 0.8 }),
    force('f', { member: 'm', at: 2 }, 5, -90, { colour: '#aa0000', width: 'thick' }),
    moment('q', { node: 'B' }, 5, { colour: 'purple', width: 1.5 }),
    { id: 'd1', kind: 'dim', a: 'A', b: 'B', dir: 'h', offset: -1.5, colour: 'gray', width: 'thin' },
    { id: 'n1', kind: 'label', at: { x: 3, y: 2 }, text: 'Label', colour: 'orange' },
    { id: 'g1', kind: 'angle', node: 'A', from: 0, to: 45, label: '$\\theta$', colour: 'violet', width: 'huge' },
    force('z', { node: 'A' }, 5, 0, { colour: 'RoyalBlue', width: 99 })
  ]
});
for (const shape of ['parabola', 'sbend'] as const)
  for (const sag of [-0.6, 0.05]) {
    everyView(`a bent beam ${shape} ${sag}`, { nodes: [...span, node('C', 9, 2)], parts: [beam('m', 'A', 'B', { bend: { sag, shape, ghost: true } }), beam('k', 'B', 'C', { bend: { sag: sag / 2, shape, ghost: sag > 0, label: sag > 0 ? '$f$' : '' } }), support('a', 'A', 'pin'), support('b', 'B', 'roller'), support('c', 'C', 'roller'), udl('w', 'm', 0, 6, 10), force('f', { member: 'm', at: 3 }, 5), moment('q', { member: 'k', at: 1 }, 4), udl('v', 'k', 0.5, 3, 2, 6), { id: 'c1', kind: 'cut', p: { x: 4, y: 2 }, q: { x: 4, y: -2 } }] }, { cut: 'c1' });
  }
everyView('a bent bar is straight', { nodes: [...span, node('C', 3, 3)], parts: [bar('m', 'A', 'B', { bend: { sag: 1 } }), bar('k', 'A', 'C'), bar('l', 'C', 'B'), bar('z', 'C', 'A'), support('a', 'A', 'pin'), support('b', 'B', 'roller'), force('f', { node: 'C' }, 10, 0)] });
everyView('zero-force bars', { nodes: [node('A', 0, 0), node('B', 4, 0), node('C', 8, 0), node('D', 4, 3), node('E', 8, 3, { name: undefined })], parts: [bar('ab', 'A', 'B'), bar('bc', 'B', 'C'), bar('ad', 'A', 'D'), bar('bd', 'B', 'D'), bar('dc', 'D', 'C'), bar('de', 'D', 'E'), bar('ce', 'C', 'E'), support('a', 'A', 'pin'), support('c', 'C', 'roller'), force('f', { node: 'D' }, 12), { id: 'c1', kind: 'cut', p: { x: 6, y: 4 }, q: { x: 6, y: -1 } }, { id: 'c2', kind: 'cut', p: { x: 2, y: -1 }, q: { x: 2, y: 4 } }, { id: 'c3', kind: 'cut', p: { x: 4, y: -1 }, q: { x: 4, y: 4 } }, { id: 'c4', kind: 'cut', p: { x: 20, y: -1 }, q: { x: 20, y: 4 } }, { id: 'c5', kind: 'cut', p: { x: 6, y: 1 }, q: { x: 6, y: 2 } }] }, { cut: 'c1' });
for (const cut of ['c2', 'c3', 'c4', 'c5', 'none'])
  add(`zero-force bars cut ${cut}`, { nodes: [node('A', 0, 0), node('B', 4, 0), node('C', 8, 0), node('D', 4, 3)], parts: [bar('ab', 'A', 'B'), bar('bc', 'B', 'C'), bar('ad', 'A', 'D'), bar('bd', 'B', 'D'), bar('dc', 'D', 'C'), support('a', 'A', 'pin'), support('c', 'C', 'roller'), force('f', { node: 'D' }, 12), { id: 'c2', kind: 'cut', p: { x: 2, y: -1 }, q: { x: 2, y: 4 } }, { id: 'c3', kind: 'cut', p: { x: 4, y: -1 }, q: { x: 4, y: 4 } }, { id: 'c4', kind: 'cut', p: { x: 20, y: -1 }, q: { x: 20, y: 4 } }, { id: 'c5', kind: 'cut', p: { x: 6, y: 1 }, q: { x: 6, y: 2 } }] }, { view: 'section', cut });
everyView('a frame in mm', M.convertUnits(T.portalFrame(), 'kN-m', 'N-mm'), { units: 'N-mm' });
everyView('a truss in kip', M.convertUnits(T.prattTruss(), 'kN-m', 'kip-ft'), { units: 'kip-ft', figures: 4 });
everyView('a beam in lb', M.convertUnits(T.overhangingBeam(), 'kN-m', 'lb-in'), { units: 'lb-in', deflection: 'fit' });
everyView('a vertical cantilever', { nodes: [node('A', 0, 0), node('B', 0, 5)], parts: [beam('m', 'B', 'A'), support('a', 'A', 'fixed'), force('f', { node: 'B' }, 10, 0), udl('w', 'm', 0, 5, 2, 2, { angle: 0 })] }, { positions: true, deflection: 'fit' });
everyView('a beam drawn right to left', { nodes: span, parts: [beam('m', 'B', 'A'), support('a', 'A', 'pin'), support('b', 'B', 'roller'), udl('w', 'm', 0, 4, 10), force('f', { member: 'm', at: 5 }, 10)] }, { positions: true });
everyView('a load on nothing', { nodes: span, parts: [beam('m', 'A', 'B'), support('a', 'A', 'pin'), support('b', 'B', 'roller'), force('f', { node: 'Z' }, 10), force('g', { member: 'zz', at: 1 }, 10), moment('q', { node: 'A' }, 5), udl('w', 'zz', 0, 1, 1)] });

// ─── a seeded scatter over the starters: joints moved, loads and supports changed ───

function random(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
{
  const r = random(20261130);
  const pick = <V>(list: V[]) => list[Math.floor(r() * list.length)];
  const round = (v: number) => Math.round(v * 100) / 100;
  const names = Object.keys(STARTERS);
  for (let i = 0; i < 90; i += 1) {
    const name = pick(names);
    let model = STARTERS[name]();
    model = { ...model, nodes: model.nodes.map((nd) => (r() < 0.35 ? { ...nd, x: round(nd.x + (r() - 0.5) * 1.2), y: round(nd.y + (r() - 0.5) * 1.2) } : nd)) };
    model = M.fitLoads(model);
    const beams = M.members(model).filter((m) => !m.bar);
    const parts: Part[] = model.parts.map((p) => {
      if (p.kind === 'force' && r() < 0.5) return { ...p, value: round((r() - 0.3) * 40), angle: pick([-90, -90, 0, 180, -45, 30]) };
      if (p.kind === 'dist' && r() < 0.5) return { ...p, w1: round((r() - 0.2) * 20), w2: round((r() - 0.2) * 20), ...(r() < 0.3 && { perp: true }) };
      if (p.kind === 'support' && r() < 0.2) return { ...p, angle: pick([0, 15, -30, 90]) };
      if (p.kind === 'member' && !p.bar && r() < 0.3) return { ...p, EI: round(1 + r() * 4), ...(r() < 0.4 && { bend: { sag: round((r() - 0.5) * 1.2), ...(r() < 0.5 && { shape: 'sbend' as const }), ...(r() < 0.5 && { ghost: true }) } }) };
      return p;
    });
    if (beams.length && r() < 0.5) {
      const m = pick(beams);
      const L = M.frameOf(model, m).length;
      parts.push(force(`x${i}`, { member: m.id, at: round(r() * L) }, round(5 + r() * 20), pick([-90, -90, -60])));
      if (r() < 0.5) parts.push(moment(`y${i}`, { member: m.id, at: round(r() * L) }, round(2 + r() * 10), r() < 0.5 ? { cw: true } : {}));
    }
    const style: Style = { view: pick(VIEWS), ...pick(STYLES)[1], ...(r() < 0.5 && { joint: pick(model.nodes).id }) };
    add(`scatter ${i} ${name}`, { ...model, parts }, style);
  }
}

writeFileSync(`${out}/structures.json`, JSON.stringify(cases, null, 0).replace(/\},\{"name"/g, '},\n{"name"') + '\n');

// ─── the model's edits: before and after ───

const edits: unknown[] = [];
const edit = (name: string, op: string, args: unknown[], before: StructureModel, after: unknown) => edits.push({ name, op, args, before: kept(before), after: kept(after ?? null) });
const full: StructureModel = {
  nodes: [node('A', 0, 0), node('B', 8, 0, { hinge: true }), node('C', 8, 4), node('D', 12, 4, { shear: true })],
  parts: [
    beam('m', 'A', 'B', { release: [true, false], bend: { sag: -0.5, ghost: true } }),
    beam('k', 'B', 'C', { EI: 2, bend: { sag: 0.3, shape: 'sbend' } }),
    beam('j', 'C', 'D', { release: [false, true] }),
    bar('t', 'A', 'C'),
    support('a', 'A', 'pin', { k: 3 }),
    support('d', 'D', 'fixed', { angle: 90, settle: 0.01 }),
    support('s', 'C', 'spring', { k: 100 }),
    support('rs', 'B', 'rotspring', { k: 50 }),
    udl('w', 'm', 1, 7, 6, 9),
    udl('v', 'k', 0, 4, 5, 5, { perp: true, projected: true }),
    force('f', { member: 'm', at: 2 }, 8, -60),
    force('g', { member: 'k', at: 1 }, 6, 0, { perp: true }),
    force('h', { node: 'B' }, 4, 200),
    moment('p', { node: 'B' }, 7),
    moment('q', { member: 'm', at: 6 }, 3, { cw: true }),
    { id: 'd1', kind: 'dim', a: 'A', b: 'B', dir: 'h', offset: -1.5 },
    { id: 'd2', kind: 'dim', a: 'B', b: 'C', dir: 'v', offset: 1.2 },
    { id: 'd3', kind: 'dim', a: 'A', b: 'C', dir: 'aligned', offset: 0.8 },
    { id: 'n1', kind: 'label', at: { x: 4, y: 2 }, text: 'Note' },
    { id: 'g1', kind: 'angle', node: 'A', from: 0, to: 26.565, label: '$\\alpha$' },
    { id: 'x1', kind: 'axes', at: { x: -1, y: 2 } },
    { id: 'c1', kind: 'cut', p: { x: 5, y: 2 }, q: { x: 5, y: -2 } },
    { id: 'c2', kind: 'cut', p: { x: 10, y: 6 }, q: { x: 10, y: 2 }, flip: true }
  ]
};
const MODELS: [string, StructureModel][] = [['full', full], ['pratt', T.prattTruss()], ['three-hinged', T.threeHingedFrame()], ['beam', M.sampleBeam()]];
for (const [label, m] of MODELS) {
  const every = [...m.nodes.map((x) => x.id), ...m.parts.map((p) => p.id)];
  const first = M.members(m)[0];
  const lean = m !== full;
  const SELECTIONS: [string, string[]][] = ([
    ['everything', every],
    ['nothing', []],
    ['a node', [m.nodes[1].id]],
    ['a member', [first.id]],
    ['two nodes', [m.nodes[0].id, m.nodes[1].id]],
    ['the parts', m.parts.map((p) => p.id)],
    ['the loads', m.parts.filter(M.isLoad).map((p) => p.id)],
    ['the notes', m.parts.filter((p) => ['dim', 'label', 'angle', 'axes', 'cut'].includes(p.kind)).map((p) => p.id)],
    ['the supports', M.supports(m).map((p) => p.id)]
  ] as [string, string[]][]).filter(([what]) => !lean || what === 'everything' || what === 'a member');
  for (const [what, ids] of SELECTIONS) {
    const tag = `${label}: ${what}`;
    for (const d of [{ x: 1, y: 2 }, { x: -0.05, y: 0.1 }]) edit(`move ${tag}`, 'move', [ids, d], m, M.moveBy(m, ids, d));
    for (const degrees of [90, 45, -30]) edit(`turn ${tag} ${degrees}`, 'turn', [ids, degrees], m, M.turn(m, ids, degrees));
    for (const axis of ['x', 'y'] as const) {
      edit(`mirror ${tag} ${axis}`, 'mirror', [ids, axis], m, M.mirror(m, ids, axis));
      edit(`mirror ${tag} ${axis} twice`, 'mirror', [ids, axis], M.mirror(m, ids, axis), M.mirror(M.mirror(m, ids, axis), ids, axis));
    }
    edit(`colour ${tag}`, 'restyle', [ids, 'colour', 'red'], m, M.restyleIds(m, ids, { colour: 'red' }));
    edit(`width ${tag}`, 'restyle', [ids, 'width', 1.5], m, M.restyleIds(m, ids, { width: 1.5 }));
    const styled = M.restyleIds(m, ids, { colour: 'red', width: 'thick' });
    edit(`no colour ${tag}`, 'restyle', [ids, 'colour', null], styled, M.restyleIds(styled, ids, { colour: undefined }));
    edit(`remove ${tag}`, 'remove', [ids], m, M.removeIds(m, ids));
    edit(`copy ${tag}`, 'copy', [ids], m, M.copyIds(m, ids));
    const pasted = M.pasteInto(m, M.copyIds(m, ids), { x: 1, y: -1 });
    edit(`paste ${tag}`, 'paste', [M.copyIds(m, ids), { x: 1, y: -1 }], m, { model: pasted.model, ids: pasted.ids });
    edit(`centre ${tag}`, 'centre', [ids], m, M.centreOf(m, ids));
  }
  for (const box of [{ minX: -0.5, maxX: 8.5, minY: -0.5, maxY: 0.5 }, { minX: -50, maxX: 50, minY: -50, maxY: 50 }, { minX: 2, maxX: 7, minY: -3, maxY: 5 }]) edit(`a marquee ${label}`, 'inside', [box], m, M.inBox(m, box));
  for (const to of ['N-mm', 'kip-ft', 'lb-in'] as const) {
    edit(`units ${label} to ${to}`, 'units', ['kN-m', to], m, M.convertUnits(m, 'kN-m', to));
    edit(`units ${label} to ${to} and back`, 'units', [to, 'kN-m'], M.convertUnits(m, 'kN-m', to), M.convertUnits(M.convertUnits(m, 'kN-m', to), to, 'kN-m'));
  }
  edit(`fit loads ${label}`, 'fit', [], { ...m, nodes: m.nodes.map((x, i) => (i === 1 ? { ...x, x: x.x - 3 } : x)) }, M.fitLoads({ ...m, nodes: m.nodes.map((x, i) => (i === 1 ? { ...x, x: x.x - 3 } : x)) }));
  const L = M.frameOf(m, first).length;
  for (const at of [L / 2, L / 4, 2]) edit(`split ${label} at ${at}`, 'split', [first.id, at, m.nodes[m.nodes.length - 1].id], m, M.splitMember(m, first.id, at, m.nodes[m.nodes.length - 1].id));
  // a node dropped on another, on a member, and nowhere
  for (const [what, to] of [['on a node', m.nodes[0]], ['on a member', { x: (m.nodes[0].x + m.nodes[1].x) / 2, y: (m.nodes[0].y + m.nodes[1].y) / 2 }], ['nowhere', { x: 30, y: 30 }]] as const) {
    const id = m.nodes[m.nodes.length - 1].id;
    const dragged = { ...m, nodes: m.nodes.map((x) => (x.id === id ? { ...x, x: to.x, y: to.y } : x)) };
    edit(`settle ${label} ${what}`, 'settle', [id, 0.2], dragged, M.settleNode(dragged, id, 0.2));
  }
  const TOOLS = ['joint', 'hinge', 'shear', 'release', 'support:pin', 'support:roller', 'support:fixed', 'support:guided', 'support:spring', 'support:rotspring', 'support:wall', 'force', 'moment-ccw', 'moment-cw', 'udl', 'linear', 'label', 'axes', 'angle', 'nothing'];
  const SPOTS = [{ x: m.nodes[0].x, y: m.nodes[0].y }, { x: m.nodes[1].x + 0.05, y: m.nodes[1].y }, { x: (m.nodes[0].x + m.nodes[1].x) / 2, y: (m.nodes[0].y + m.nodes[1].y) / 2 + 0.1 }, { x: 1.5, y: 0.05 }, { x: 20, y: 20 }];
  for (const tool of TOOLS) for (const at of lean ? SPOTS.slice(1, 3) : SPOTS) edit(`place ${tool} ${label} at ${at.x},${at.y}`, 'place', [tool, at, 0.2], m, M.placeTool(m, tool, at, 0.2));
  const PAIRS = [[SPOTS[0], SPOTS[1]], [SPOTS[0], { x: 3, y: 5 }], [{ x: -2, y: -2 }, { x: 3, y: 5 }], [SPOTS[2], { x: 20, y: 20 }], [SPOTS[0], SPOTS[0]], [{ x: m.nodes[0].x, y: m.nodes[0].y }, { x: m.nodes[m.nodes.length - 1].x, y: m.nodes[m.nodes.length - 1].y }]];
  for (const tool of ['beam', 'bar', 'bent', 'dim-h', 'dim-v', 'dim-aligned', 'cut', 'nothing']) for (const [a, b] of lean ? PAIRS.slice(0, 3) : PAIRS) edit(`connect ${tool} ${label} ${a.x},${a.y} to ${b.x},${b.y}`, 'connect', [tool, a, b, 0.2], m, M.connect(m, tool, a, b, 0.2));
  for (const p of [{ x: 0.07, y: 0.04 }, { x: 3.13, y: 0.12 }, { x: 3.13, y: 2.6 }, { x: 8.02, y: 2.33 }]) for (const grid of [0.5, 0.25]) edit(`snap ${label} ${p.x},${p.y} to ${grid}`, 'snap', [p, grid, 0.2], m, M.snapOnMember(m, p, grid, 0.2));
}
writeFileSync(`${out}/structures-edits.json`, JSON.stringify(edits, null, 0).replace(/\},\{"name"/g, '},\n{"name"') + '\n');
console.log(cases.length, 'cases', edits.length, 'edits');
