// js-debug sends a class getter as a lazy `(...)` variable, drawn with the `$(eye)` button.
class Box {
	get size() {
		return 3;
	}
}
function main() {
	const box = new Box();
	debugger;
	console.log(box);
}
main();
