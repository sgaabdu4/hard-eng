// Reads code on stdin and prints it as the parser of Bun sees it: no comments, one spelling.
const loader = process.argv[2];
const source = await Bun.stdin.text();
const parser = new Bun.Transpiler({ loader });
const code = parser.transformSync(source);
console.log(JSON.stringify({ code, imports: parser.scanImports(source).map((one) => one.path) }));
