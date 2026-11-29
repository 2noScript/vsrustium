#!/usr/bin/env bun
// Writes the coverage block of README.md (between the `coverage` markers) from the status column of port/ledger.md's Units table.
// Run after a ledger recount: bun port/tools/readme-coverage.ts
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dir, '../..');
const statuses = ['verified', 'ported', 'removed', 'n/a'] as const;
const areas = new Map<string, Record<string, number>>();
const units = readFileSync(join(root, 'port/ledger.md'), 'utf8').split('\n## Units')[1];
for (const line of units.split('\n')) {
	const cells = line.split(' | ');
	if (!line.startsWith('| ') || cells.length < 6 || cells[3] === 'status' || cells[3].startsWith('-')) {
		continue;
	}
	const [, area, , status] = cells;
	const counts = areas.get(area) ?? { verified: 0, ported: 0, removed: 0, 'n/a': 0, stub: 0, todo: 0 };
	counts[status]++;
	areas.set(area, counts);
}

const total: Record<string, number> = { verified: 0, ported: 0, removed: 0, 'n/a': 0, stub: 0, todo: 0 };
for (const counts of areas.values()) {
	for (const status in counts) {
		total[status] += counts[status];
	}
}

const bar = (done: number, all: number) => {
	const filled = all === 0 ? 20 : Math.round((done / all) * 20);
	return `${'█'.repeat(filled)}${'░'.repeat(20 - filled)} ${all === 0 ? 100 : Math.round((done / all) * 100)}%`;
};
const inScope = (c: Record<string, number>) => c.verified + c.ported + c.stub + c.todo;

const lines = [
	`Coverage of VS Code 1.147.0, from [port/ledger.md](port/ledger.md) (${inScope(total) + total.removed + total['n/a']} rows). Verified means 1:1 with a named check; ported means written, with its open gaps in the same row.`,
	'',
	'```mermaid',
	'pie showData',
	...statuses.map(status => `    "${status}" : ${total[status]}`),
	'```',
	'',
	'| area | verified | ported | removed | n/a | verified of in scope |',
	'|---|---:|---:|---:|---:|---|',
];
for (const [area, c] of [...areas].sort((a, b) => inScope(b[1]) + b[1].removed - inScope(a[1]) - a[1].removed)) {
	lines.push(`| ${area} | ${c.verified} | ${c.ported} | ${c.removed} | ${c['n/a']} | \`${bar(c.verified, inScope(c))}\` |`);
}
lines.push(`| **all** | **${total.verified}** | **${total.ported}** | **${total.removed}** | **${total['n/a']}** | \`${bar(total.verified, inScope(total))}\` |`);

const readmePath = join(root, 'README.md');
const readme = readFileSync(readmePath, 'utf8');
const start = '<!-- coverage:start -->';
const end = '<!-- coverage:end -->';
if (!readme.includes(start) || !readme.includes(end)) {
	throw new Error(`README.md has no ${start} ... ${end} block`);
}
writeFileSync(readmePath, readme.slice(0, readme.indexOf(start) + start.length) + '\n' + lines.join('\n') + '\n' + readme.slice(readme.indexOf(end)));
