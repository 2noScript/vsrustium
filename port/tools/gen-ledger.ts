// Builds the Units table of port/ledger.md from the upstream tree and merges it with the rows already there,
// so milestone, status, gaps and evidence written by hand survive a rerun; the text above the table is kept. Run from the repo root: bun port/tools/gen-ledger.ts
import { readdirSync, existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { vscodeSrc } from './vscode-src.ts';

const ledgerPath = 'port/ledger.md';
const tableHeader = '| id | area | milestone | status | gaps | evidence |\n|----|------|-----------|--------|------|----------|\n';

const rows: { id: string; area: string }[] = [];
const add = (id: string, area: string) => rows.push({ id, area });

for (const id of ['seam/framing', 'seam/rpc', 'seam/handshake', 'seam/init-data', 'seam/bun-runtime', 'seam/node-control', 'seam/vscode-module-bun']) {
	add(id, 'extension host seam');
}

const protocol = readFileSync(join(vscodeSrc, 'src/vs/workbench/api/common/extHost.protocol.ts'), 'utf8');
for (const match of protocol.matchAll(/^export interface (MainThread\w+)Shape/gm)) {
	add(`mainthread/${match[1]}`, 'MainThread* shape (Rust side)');
}

const folders = (dir: string) => readdirSync(join(vscodeSrc, dir)).filter(name => statSync(join(vscodeSrc, dir, name)).isDirectory()).sort();
for (const name of folders('src/vs/base')) {
	add(`base/${name}`, 'src/vs/base');
}
for (const name of folders('src/vs/platform')) {
	add(`platform/${name}`, 'src/vs/platform');
}
for (const name of folders('src/vs/editor')) {
	if (name !== 'contrib') {
		add(`editor/${name}`, 'src/vs/editor');
	}
}
for (const name of folders('src/vs/editor/contrib')) {
	add(`editor/contrib/${name}`, 'src/vs/editor/contrib');
}
for (const name of folders('src/vs/workbench/browser/parts')) {
	if (name !== 'media') {
		add(`workbench/parts/${name}`, 'workbench part');
	}
}
for (const name of folders('src/vs/workbench/services')) {
	add(`workbench/services/${name}`, 'workbench service');
}
for (const name of folders('src/vs/workbench/contrib')) {
	add(`workbench/contrib/${name}`, 'workbench contribution');
}
for (const name of folders('extensions')) {
	if (existsSync(join(vscodeSrc, 'extensions', name, 'package.json'))) {
		add(`extension/${name}`, 'built-in extension');
	}
}
for (const id of ['telemetry/source-search', 'telemetry/network-capture', 'gallery/open-vsx', 'look/screenshot-diff', 'perf/memory-benchmark']) {
	add(id, 'cross-cutting check');
}

const [head, table] = readFileSync(ledgerPath, 'utf8').split(tableHeader);
// The hand-edited cells after the area are kept whole: evidence may hold `|` (MOCHA_GREP alternations).
const kept = new Map<string, string>();
for (const line of table.split('\n')) {
	if (line.startsWith('| ')) {
		kept.set(line.split(' | ')[0].slice(2), line);
	}
}

const lines = rows.map(row => {
	const old = kept.get(row.id);
	kept.delete(row.id);
	return old ?? `| ${row.id} | ${row.area} |  | todo |  |  |`;
});
// Rows added by hand (not generated) stay at the end.
lines.push(...kept.values());
await Bun.write(ledgerPath, head + tableHeader + lines.join('\n') + '\n');

const counts: Record<string, number> = {};
for (const line of lines) {
	const status = line.split(' | ')[3];
	counts[status] = (counts[status] ?? 0) + 1;
}
console.log(lines.length, 'rows', counts);
