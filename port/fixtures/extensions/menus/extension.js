const vscode = require('vscode');

const COMPLETIONS = ['port inline one', 'port inline two'];

exports.activate = function (context) {
	context.subscriptions.push(vscode.commands.registerCommand('port.menus.inlineAction', () => {}));
	context.subscriptions.push(vscode.languages.registerInlineCompletionItemProvider({ language: 'plaintext' }, {
		provideInlineCompletionItems(document, position) {
			const typed = document.lineAt(position.line).text.slice(0, position.character);
			if (typed.length === 0) {
				return [];
			}
			const range = new vscode.Range(position.line, 0, position.line, position.character);
			const items = COMPLETIONS.filter(text => text.startsWith(typed)).map(text => new vscode.InlineCompletionItem(text, range));
			return { items, commands: [{ command: 'port.menus.inlineAction', title: 'Port List Command' }] };
		},
	}));
};
