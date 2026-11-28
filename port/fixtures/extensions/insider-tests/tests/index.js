// Runs in a pre-release (Insiders) build from port/tools/update-check: the host sees VS Code Insiders' version and
// quality, and an Open VSX extension whose engines.vscode is an `-insider` range installs and activates.
const assert = require('assert');
const vscode = require('vscode');

const checks = {
	'the host sees an Insiders build'() {
		assert.strictEqual(vscode.version, '1.147.0-insider');
		assert.strictEqual(vscode.env.appQuality, 'insider');
		assert.strictEqual(vscode.env.appName, 'VSRustium');
	},
	async 'ms-vscode.hexeditor (engines ^1.89.0-insider) installs from Open VSX and activates'() {
		const changed = new Promise(resolve => { const listener = vscode.extensions.onDidChange(() => { listener.dispose(); resolve(); }); });
		await vscode.commands.executeCommand('workbench.extensions.installExtension', 'ms-vscode.hexeditor@1.11.1');
		await changed;
		const hexeditor = vscode.extensions.getExtension('ms-vscode.hexeditor');
		assert.strictEqual(hexeditor.packageJSON.engines.vscode, '^1.89.0-insider');
		await hexeditor.activate();
		assert.strictEqual(hexeditor.isActive, true);
	},
};

exports.run = async () => {
	let failed = 0;
	for (const [name, check] of Object.entries(checks)) {
		try {
			await check();
			console.log(`ok ${name}`);
		} catch (error) {
			failed++;
			console.log(`FAILED ${name}: ${error.message}`);
		}
	}
	if (failed) {
		throw new Error(`${failed} failed`);
	}
};
