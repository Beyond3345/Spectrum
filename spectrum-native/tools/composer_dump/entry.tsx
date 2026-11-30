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
