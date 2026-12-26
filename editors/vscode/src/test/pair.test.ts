import { strict as assert } from "node:assert";
import * as fs from "node:fs";
import { join } from "node:path";
import * as v from "vscode";
import { installedExecutable } from "../extension";

const tools = process.env.RATTLE_TEST_TOOLS!;
const order = process.env.RATTLE_TEST_ORDER;
const workspace = v.workspace;
const root = workspace.workspaceFolders![0].uri;
const caller = v.Uri.joinPath(root, "src/lib.rt");
const provider = v.Uri.joinPath(root, "specs/Lib.antt");
const position = new v.Position(25, 29);

async function waitFor(test: () => boolean, description: string) {
  const end = Date.now() + 15000;
  while (!test()) {
    if (Date.now() >= end) throw new Error("Timed out waiting for " + description);
    await new Promise(resolve => setTimeout(resolve, 25));
  }
}

async function open(uri: v.Uri, id: string) {
  await v.commands.executeCommand("vscode.open", uri, { preview: false });
  const doc = v.window.activeTextEditor!.document;
  assert.equal(doc.uri.toString(), uri.toString());
  assert.equal(doc.languageId, id, uri.fsPath + " must use " + id);
  return doc;
}

function traces() {
  return fs.readdirSync(tools).filter(file => file.endsWith(".jsonl"));
}

function frames(file: string) {
  // Ignore a partially written final line.
  return fs.readFileSync(join(tools, file), "utf8").split("\n").slice(0, -1)
    .map(line => JSON.parse(line));
}

function messages(file: string) {
  return frames(file).filter(frame => frame.side === "from_client")
    .map(frame => frame.body);
}

async function navigation() {
  const locations = await v.commands.executeCommand<v.Location[]>(
    "vscode.executeDefinitionProvider", caller, position,
  );
  assert.equal(locations.length, 1);
  assert.equal(locations[0].uri.toString(), provider.toString());
  assert(locations[0].range.isEqual(new v.Range(7, 11, 7, 17)));
}

async function replace(document: v.TextDocument, text: string) {
  const edit = new v.WorkspaceEdit();
  edit.replace(document.uri, new v.Range(new v.Position(0, 0),
    document.positionAt(document.getText().length)), text);
  assert(await workspace.applyEdit(edit));
  assert.equal(document.getText(), text);
}

export async function oneClientForBothLanguages() {
  const first = order === "provider" ? provider : caller;
  await open(first, first === provider ? "antt" : "rattle");
  await waitFor(() => v.extensions.getExtension("rattle-tools-dev.rattle-tools")?.isActive === true,
    "automatic activation");
  if (order === "restricted") return;

  // Make both opens independently observable, including their order.
  await waitFor(() => traces().length > 0 &&
    messages(traces()[0]).some(m => m.method === "textDocument/didOpen"), "first open");
  await open(first === caller ? provider : caller, first === caller ? "antt" : "rattle");
  await waitFor(() => messages(traces()[0]).filter(m =>
    m.method === "textDocument/didOpen").length === 2, "second open");
  await navigation();

  for (const [file, language] of [
    ["lib.rs", "rust"], ["Other.core.antt", "plaintext"],
    ["Other.CORE.ANTT", "plaintext"], ["Other.antt", "antt"],
  ]) {
    const uri = v.Uri.joinPath(root, file);
    const doc = await open(uri, language);
    if (language === "plaintext") await v.languages.setTextDocumentLanguage(doc, "antt");
    const active = v.window.activeTextEditor!.document;
    await replace(active, "edited\n");
    await v.commands.executeCommand("vscode.executeDefinitionProvider", uri, new v.Position(0, 0));
    await v.commands.executeCommand("vscode.executeCompletionItemProvider", uri, new v.Position(0, 0));
    await v.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  }

  const spec = await open(provider, "antt");
  const base = spec.getText();
  const problems = () => v.languages.getDiagnostics(caller).filter(d => d.source === "rattle-tools");
  await replace(spec, Buffer.from(base).subarray(0, 150).toString());
  await waitFor(() => problems().length === 2, "both errors");
  const errors = problems().sort((a, b) => a.range.start.line - b.range.start.line);
  for (const [index, line] of [15, 25].entries()) {
    assert.equal(errors[index].code, "spec.missingMember");
    assert(errors[index].range.isEqual(new v.Range(line, 29, line, 35)));
  }
  await replace(spec, base);
  await waitFor(() => problems().length === 0, "diagnostic clear");
  await navigation();
  const source = await open(caller, "rattle");
  const bytes = Buffer.from(source.getText());
  // VS Code can represent halfway through a surrogate pair and can clamp
  // an overlong column. Neither is a valid location to send for an edit.
  const text = bytes.toString().replace("result ≡ specs.larger x y", "𝒙 ≡ specs.larger x y");
  await replace(source, text);
  const split = source.lineAt(25).text.indexOf("𝒙") + 1;
  assert(split > 0);
  for (const column of [split, 99000]) {
    const at = new v.Position(25, column);
    await v.commands.executeCommand("vscode.executeDefinitionProvider", caller, at);
    await v.commands.executeCommand("vscode.executeCompletionItemProvider", caller, at);
  }
  await replace(source, bytes.toString());
  await navigation();
  assert(!messages(traces()[0]).some(m => m.params?.position?.line === 25 &&
    [split, 99000].includes(m.params.position.character)), "invalid UTF-16 position on the wire");

  await replace(source, Buffer.concat([bytes.subarray(0, 740), bytes.subarray(751)]).toString());
  v.window.activeTextEditor!.selection = new v.Selection(position, position);
  const items = await v.commands.executeCommand<v.CompletionList>(
    "vscode.executeCompletionItemProvider", caller, position, ".",
  );
  assert(items.items.some(item => item.label === "larger"), "expected larger on Dot");
  await replace(source, bytes.toString());
  await navigation();

  assert.equal(traces().length, 1);
  const sent = messages(traces()[0]);
  const pair = [caller.toString(), provider.toString()];
  const opens = sent.filter(m => m.method === "textDocument/didOpen");
  assert.deepEqual(opens.map(m => m.params.textDocument.uri),
    order === "caller" ? pair : [...pair].reverse());
  for (const message of sent) {
    if (message.params?.textDocument) assert(pair.includes(message.params.textDocument.uri));
    assert.notEqual(message.method, "textDocument/didSave");
    if (message.method === "textDocument/didChange") {
      assert.equal(message.params.contentChanges.length, 1);
      assert.deepEqual(Object.keys(message.params.contentChanges[0]), ["text"]);
    }
  }
  console.log("oneClientForBothLanguages passed", order, sent.length, "client messages");
}

function checkInstallationPaths() {
  // Exercise the real decision without launching anything or changing settings.
  const dir = fs.mkdtempSync(join(tools, "paths-"));
  const project = join(dir, "pair");
  const bin = join(dir, "private tools λ");
  fs.mkdirSync(project);
  fs.mkdirSync(bin);
  const external = join(bin, "rattle tools");
  const local = join(project, "rattle tools");
  const linked = join(dir, "shared");
  for (const file of [external, local, join(dir, "replacement-\ufffd")]) {
    fs.writeFileSync(file, "", { flag: "wx", mode: 0o700 });
  }
  fs.symlinkSync(project, join(dir, "alias"));
  fs.symlinkSync(bin, join(project, "bin"));
  fs.symlinkSync(join(project, "bin"), join(dir, "redirect"));
  fs.symlinkSync(external, join(dir, "shortcut"));
  fs.linkSync(local, linked);
  fs.writeFileSync(join(project, "only"), "", { flag: "wx", mode: 0o700 });
  fs.writeFileSync(join(bin, "data"), "", { flag: "wx", mode: 0o600 });

  assert.equal(installedExecutable(project, external), external);
  assert.equal(installedExecutable(join(dir, "alias"), external), external);
  const refused: Record<string, unknown> = {
    unset: undefined,
    relative: "rattle tools",
    absent: join(dir, "missing"),
    directory: bin,
    inert: join(bin, "data"),
    project: join(project, "only"),
    alias: join(dir, "alias", "rattle tools"),
    indirect: join(dir, "alias", "bin", "rattle tools"),
    redirect: join(dir, "redirect", "rattle tools"),
    symlink: join(dir, "shortcut"),
    noncanonical: bin + "/../private tools λ/rattle tools",
    lossy: join(dir, "replacement-\ud800"),
    hardlink: linked,
  };
  const accepted = Object.keys(refused).filter(key =>
    installedExecutable(project, refused[key]) !== undefined);
  assert.deepEqual(accepted, [], "Unexpected server paths");
  assert.equal(installedExecutable(join(dir, "alias"), join(project, "only")), undefined);
  assert.equal(installedExecutable(project, external), external);
}

export async function trustedExecutableOnly() {
  checkInstallationPaths();
  assert.equal(workspace.isTrusted, order !== "restricted");
  const log = join(tools, "launch");
  if (order === "restricted") {
    await v.commands.executeCommand("rattleTools.restart");
    assert(!fs.existsSync(log));
    assert.deepEqual(traces(), []);
  } else {
    assert.deepEqual(fs.readFileSync(log, "utf8").trimEnd().split("\n"),
      [join(tools, "trace launch"), root.fsPath, "2", "lsp", "--pair"]);
  }
  console.log("trustedExecutableOnly passed", order);
}

export async function changedProviderInvalidatesCompletion() {
  if (order === "restricted") return;
  const config = join(tools, "delay_proxy.json");
  const settings = JSON.parse(fs.readFileSync(config, "utf8"));
  fs.writeFileSync(config, JSON.stringify({ ...settings, mode: "--hold-provider" }));
  const old = traces()[0];
  const spec = await open(provider, "antt");
  const source = await open(caller, "rattle");
  const bytes = Buffer.from(source.getText());
  const dot = Buffer.concat([bytes.subarray(0, 740), bytes.subarray(751)]).toString();
  await replace(source, dot);
  v.window.activeTextEditor!.selection = new v.Selection(position, position);
  await v.commands.executeCommand("rattleTools.restart");
  assert.equal(traces().length, 2);
  assert(frames(old).some(f => f.side === "stop" && f.body.completed));
  const file = traces().find(f => f !== old)!;
  await waitFor(() => messages(file).filter(m => m.method === "textDocument/didOpen").length === 2,
    "dirty replay");
  const replay = messages(file).find(m => m.method === "textDocument/didOpen" &&
    m.params.textDocument.uri === caller.toString());
  assert.equal(replay.params.textDocument.text, dot);

  const pending = v.commands.executeCommand<v.CompletionList>(
    "vscode.executeCompletionItemProvider", caller, position, ".",
  );
  await waitFor(() => frames(file).some(f => f.side === "hold"), "real Dot response");
  const id = frames(file).find(f => f.side === "hold").body.id;
  const original = spec.getText();
  await replace(spec, Buffer.from(original).subarray(0, 150).toString());
  await waitFor(() => frames(file).some(f => f.side === "release" && f.body.id === id),
    "release after provider edit");
  await waitFor(() => frames(file).some(f => f.side === "to_client" && f.body.id === id &&
    f.body.result?.items?.[0]?.label === "larger"), "delivery of old result");
  assert(!(await pending).items.some(item => item.label === "larger"));
  const fresh = await v.commands.executeCommand<v.CompletionList>(
    "vscode.executeCompletionItemProvider", caller, position, ".",
  );
  assert(!fresh.items.some(item => item.label === "larger"));
  assert.equal(source.getText(), dot);
  await replace(source, bytes.toString());
  const problems = () => v.languages.getDiagnostics(caller).filter(d => d.source === "rattle-tools");
  await waitFor(() => problems().length === 2, "dirty provider errors");
  const before = traces();
  fs.writeFileSync(config, JSON.stringify(settings));
  let cleared = false;
  const subscription = v.languages.onDidChangeDiagnostics(event => {
    if (event.uris.some(uri => uri.toString() === caller.toString()) && problems().length === 0) {
      cleared = true;
    }
  });
  try {
    await v.commands.executeCommand("rattleTools.restart");
    const next = traces().find(f => !before.includes(f))!;
    await waitFor(() => frames(next).some(f => f.side === "to_client" &&
      f.body.method === "textDocument/publishDiagnostics" &&
      f.body.params.uri === caller.toString() && f.body.params.diagnostics.length === 2),
      "dirty provider replay");
    const result = await v.commands.executeCommand<v.Location[]>(
      "vscode.executeDefinitionProvider", caller, position,
    );
    assert.equal(result.length, 0);
    assert.equal(problems().length, 2);
    assert(!cleared, "restarting cleared current diagnostics");
  } finally {
    subscription.dispose();
  }
  await replace(spec, original);
  await navigation();
  await waitFor(() => problems().length === 0, "restored provider");
  console.log("changedProviderInvalidatesCompletion passed", order, id);
}
