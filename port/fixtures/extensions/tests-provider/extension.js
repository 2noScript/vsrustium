// Each `test('name', ...)` line of a *.test.js file is one test; a test whose line says `fail` fails, with a
// diffable message when the line also has `expected "..." actual "..."` (JSON strings), a markdown one when it has
// `markdown "..."`, and a call stack when it has `stack`: a frame at the test's line and one without a source.
const vscode = require('vscode');

exports.activate = async function (context) {
	const controller = vscode.tests.createTestController('portTests', 'Port Tests');
	context.subscriptions.push(controller);
	const files = await vscode.workspace.findFiles('**/*.test.js', '**/node_modules/**');
	console.log(`tests-provider: ${files.length} test files`);
	for (const uri of files) {
		const file = controller.createTestItem(uri.toString(), vscode.workspace.asRelativePath(uri), uri);
		file.canResolveChildren = true;
		controller.items.add(file);
	}
	const failing = new Map();
	controller.resolveHandler = async item => {
		if (!item) {
			return;
		}
		const text = (await vscode.workspace.fs.readFile(item.uri)).toString();
		text.split('\n').forEach((line, index) => {
			const match = /test\('([^']+)'/.exec(line);
			if (match) {
				const test = controller.createTestItem(`${item.id}/${match[1]}`, match[1], item.uri);
				test.range = new vscode.Range(index, 0, index, line.length);
				if (line.includes('fail')) {
					const diff = /expected (".*") actual (".*")/.exec(line);
					const markdown = /markdown (".*")/.exec(line);
					const message = diff
						? vscode.TestMessage.diff('Expected values to be strictly equal', JSON.parse(diff[1]), JSON.parse(diff[2]))
						: new vscode.TestMessage(markdown ? new vscode.MarkdownString(JSON.parse(markdown[1])) : `${match[1]} failed`);
					if (line.includes('stack')) {
						message.stackTrace = [
							new vscode.TestMessageStackFrame(match[1], item.uri, new vscode.Position(index, 2)),
							new vscode.TestMessageStackFrame('processTicksAndRejections', undefined, new vscode.Position(95, 5)),
						];
					}
					failing.set(test.id, message);
				}
				item.children.add(test);
			}
		});
	};
	const runHandler = debug => async (request, token) => {
		const run = controller.createTestRun(request);
		const queue = [];
		const collect = item => item.children.size ? item.children.forEach(collect) : queue.push(item);
		(request.include ?? [...controller.items].map(([, item]) => item)).forEach(collect);
		for (const test of queue) {
			if (token.isCancellationRequested) {
				break;
			}
			run.started(test);
			run.appendOutput(`running ${test.label}\r\n`, undefined, test);
			if (failing.has(test.id)) {
				run.failed(test, failing.get(test.id), 5);
			} else {
				run.passed(test, 3);
			}
		}
		if (debug) {
			run.appendOutput('debug profile\r\n');
		}
		run.end();
	};
	controller.createRunProfile('Run', vscode.TestRunProfileKind.Run, runHandler(false), true);
	controller.createRunProfile('Debug', vscode.TestRunProfileKind.Debug, runHandler(true), true);
};
