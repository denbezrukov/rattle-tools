import type { ChildProcess } from "node:child_process";
import * as fs from "node:fs";
import * as path from "node:path";
import * as v from "vscode";
import {
  CloseAction, ErrorAction, LanguageClient, Middleware, PublishDiagnosticsNotification,
  PublishDiagnosticsParams, ServerCapabilities, TextDocumentSyncKind,
} from "vscode-languageclient/node";

const ws = v.workspace;
const setting = "rattleTools.serverPath";
const restart = "rattleTools.restart";
const accept = "rattleTools._acceptMember";
const actions = new WeakMap<object, () => void>();

function userPath() {
  return ws.getConfiguration().inspect<string>(setting)?.globalValue;
}

function inside(root: string, file: string) {
  const relative = path.relative(root, file);
  return relative !== ".." && !relative.startsWith(".." + path.sep) && !path.isAbsolute(relative);
}

function executable(root: string) {
  return installedExecutable(root, userPath());
}

/** @internal */
export function installedExecutable(root: string, value: unknown) {
  if (typeof value !== "string" || !path.isAbsolute(value)) return;
  try {
    // Launch only the exact path the user entered. Following an intermediate
    // link can hand control to the project even if the final file is outside.
    const bytes = Buffer.from(value);
    if (bytes.toString() !== value ||
        !fs.realpathSync.native(value, { encoding: "buffer" }).equals(bytes)) return;
    if (inside(root, value) || inside(fs.realpathSync.native(root), value)) return;

    // Different spellings can name the same folder on a case-insensitive disk.
    const project = fs.statSync(root, { bigint: true });
    for (let dir = path.dirname(value); ; dir = path.dirname(dir)) {
      const parent = fs.lstatSync(dir, { bigint: true });
      if (!parent.isDirectory() || (parent.dev === project.dev && parent.ino === project.ino)) return;
      if (dir === path.dirname(dir)) break;
    }
    const file = fs.lstatSync(value);
    if (!file.isFile() || file.nlink !== 1) return;
    fs.accessSync(value, fs.constants.X_OK);
    return value;
  } catch {
    return undefined;
  }
}

function boundary(doc: v.TextDocument, pos: v.Position) {
  if (!doc.validatePosition(pos).isEqual(pos)) return false;
  const line = doc.lineAt(pos.line).text;
  const before = line.charCodeAt(pos.character - 1);
  const after = line.charCodeAt(pos.character);
  return !(before >= 0xd800 && before <= 0xdbff && after >= 0xdc00 && after <= 0xdfff);
}

class Slot {
  document?: v.TextDocument;
  opening?: Promise<void>;
  version?: number;
  generation = 0;
  closing = 0;
  readonly uri: v.Uri;

  constructor(root: v.Uri, readonly pattern: string, readonly language: string) {
    this.uri = v.Uri.joinPath(root, pattern);
  }

  matches(doc: v.TextDocument) {
    return doc.uri.toString() === this.uri.toString() && doc.languageId === this.language;
  }

  current() {
    const open = ws.textDocuments.find(doc => doc.uri.toString() === this.uri.toString());
    return open === this.document && open?.version === this.version &&
      (!open || (!open.isClosed && this.matches(open)));
  }
}

function pairFiles(root: v.Uri): [Slot, Slot] {
  return [new Slot(root, "src/lib.rt", "rattle"), new Slot(root, "specs/Lib.antt", "antt")];
}

function compatible(caps: ServerCapabilities) {
  const sync = caps.textDocumentSync;
  const full = sync === TextDocumentSyncKind.Full ||
    (typeof sync === "object" && sync?.openClose === true && sync.change === TextDocumentSyncKind.Full);
  const definition = caps.definitionProvider;
  const triggers = caps.completionProvider?.triggerCharacters;
  return full && (caps.positionEncoding === undefined || caps.positionEncoding === "utf-16") &&
    (definition === true || (definition !== null && typeof definition === "object" && !Array.isArray(definition))) &&
    Array.isArray(triggers) && triggers.includes(".");
}

class Pair {
  private readonly client: LanguageClient;
  private child?: ChildProcess;
  private readonly caller: Slot;
  private readonly provider: Slot;
  private readonly slots: Slot[];
  private revision = new v.CancellationTokenSource();
  private acknowledged = false;
  private active = false;

  constructor(folder: v.WorkspaceFolder, command: string,
              private readonly reports: v.DiagnosticCollection, lost: () => void) {
    const files = pairFiles(folder.uri);
    [this.caller, this.provider] = files;
    this.slots = files;
    const documentSelector = this.slots.map(({ pattern, language }) => ({
      scheme: "file", language, pattern: { baseUri: folder.uri.toString(), pattern },
    }));

    // Explicit TransportKind.stdio would append a third argument to this command.
    this.client = new LanguageClient("rattleTools", "Rattle Tools",
      { command, args: ["lsp", "--pair"], options: { cwd: folder.uri.fsPath } },
      {
        workspaceFolder: folder, documentSelector, middleware: this.middleware(),
        initializationFailedHandler: () => false,
        errorHandler: {
          error: () => {
            if (this.active) lost();
            return { action: ErrorAction.Shutdown, handled: true };
          },
          closed: () => {
            if (this.active) lost();
            return { action: CloseAction.DoNotRestart, handled: true };
          },
        },
      });
    this.client.registerFeature({
      // The SDK drops its process reference on failed initialization, before
      // the child has necessarily exited. A retry must still wait for it.
      fillInitializeParams: () => { this.child = this.client.serverProcess; },
      fillClientCapabilities(caps) {
        const text = caps.textDocument ??= {};
        const reports = text.publishDiagnostics ??= {};
        reports.versionSupport = true;
        reports.dataSupport = true;
      },
      preInitialize: caps => {
        // This runs before the SDK enumerates already open documents.
        const info = this.client.initializeResult?.serverInfo;
        this.active = !this.revision.token.isCancellationRequested &&
          info?.name === "rattle-tools" && info.version === "0.1.0" && !!compatible(caps);
      },
      initialize() {},
      clear() {},
      getState: () => ({ kind: "static" }),
    });
    // The default converter loses the wire version before handleDiagnostics.
    this.client.onNotification(PublishDiagnosticsNotification.type, batch => this.report(batch));
  }

  async start() {
    const timer = setTimeout(() => this.client.serverProcess?.kill(), 15000);
    try {
      await this.client.start();
      if (!this.active) throw new Error("Expected rattle-tools 0.1.0 with UTF-16, full sync, definition and dot completion.");
    } finally {
      clearTimeout(timer);
    }
  }

  retire() {
    this.active = false;
    this.revision.cancel();
  }

  async stop() {
    this.retire();
    const child = this.child ?? this.client.serverProcess;
    const running = this.client.isRunning();
    try {
      if (running) await this.client.dispose();
    } finally {
      this.revision.dispose();
      if (child?.pid && child.exitCode === null && child.signalCode === null) {
        // After a failed handshake the SDK refuses a normal shutdown.
        if (!running) child.kill();
        await new Promise<void>((resolve, reject) => {
          const exited = () => { clearTimeout(timer); resolve(); };
          const timer = setTimeout(() => {
            child.off("exit", exited);
            reject(new Error("Previous server is still running."));
          }, 4000);
          child.once("exit", exited);
        });
      }
    }
  }

  private invalidate() {
    this.acknowledged = false;
    this.revision.cancel();
    this.revision.dispose();
    this.revision = new v.CancellationTokenSource();
  }

  private middleware(): Middleware {
    return {
      didOpen: async (doc, next) => {
        const slot = this.slots.find(s => s.matches(doc));
        if (!this.active || !slot || slot.document) return;
        this.invalidate();
        slot.document = doc;
        slot.generation++;
        slot.version = doc.version;
        slot.opening = next(doc);
        await slot.opening;
      },
      didChange: async (event, next) => {
        const slot = this.slots.find(s => s.document === event.document);
        if (!this.active || !slot?.matches(event.document)) return;
        this.invalidate();
        slot.version = event.document.version;
        await next(event);
      },
      didClose: async (doc, next) => {
        const slot = this.slots.find(s => s.document === doc);
        if (!this.active || !slot) return;
        this.invalidate();
        slot.document = undefined;
        slot.version = undefined;
        slot.opening = undefined;
        slot.closing++;
        await next(doc);
      },
      didSave: async () => {},
      provideDefinition: (doc, pos, token, next) =>
        this.query(doc, pos, token, linked => next(doc, pos, linked)),
      provideCompletionItem: async (doc, pos, context, token, next) => {
        const version = this.revision;
        const result = await this.query(doc, pos, token, linked => next(doc, pos, context, linked));
        if (!result || !this.current(version)) return;
        const items = Array.isArray(result) ? result : result.items;
        const safe = items.flatMap(item => this.suggestion(doc, pos, item, version));
        return new v.CompletionList(safe, true);
      },
    };
  }

  private current(version: v.CancellationTokenSource) {
    return this.active && version === this.revision && this.slots.every(s => s.current());
  }

  private async query<T>(doc: v.TextDocument, pos: v.Position, token: v.CancellationToken,
                         run: (linked: v.CancellationToken) => v.ProviderResult<T>) {
    const version = this.revision;
    if (!this.active || !this.slots.some(s => s.document === doc) || !boundary(doc, pos)) return;
    // Running alone does not prove that the dirty provider has been replayed.
    await Promise.all(this.slots.map(s => s.opening));
    if (token.isCancellationRequested || !this.current(version)) return;
    const source = new v.CancellationTokenSource();
    const original = token.onCancellationRequested(() => source.cancel());
    const changed = version.token.onCancellationRequested(() => source.cancel());
    try {
      const result = await run(source.token);
      if (!source.token.isCancellationRequested && this.current(version)) return result;
    } finally {
      changed.dispose();
      original.dispose();
      source.dispose();
    }
  }

  private suggestion(doc: v.TextDocument, pos: v.Position, item: v.CompletionItem,
                     version: v.CancellationTokenSource): v.CompletionItem[] {
    const range = item.range;
    const text = item.insertText;
    if (doc !== this.caller.document || !(range instanceof v.Range) ||
        !range.isSingleLine || !range.end.isEqual(pos) || !boundary(doc, range.start) ||
        typeof text !== "string" ||
        text !== item.label || !text.startsWith(doc.getText(range))) return [];
    const editor = v.window.activeTextEditor;
    if (!editor || editor.document !== doc || editor.selections.length !== 1 ||
        !editor.selection.isEmpty || !editor.selection.active.isEqual(pos)) return [];
    const word = doc.getWordRangeAtPosition(pos);
    if (word ? !word.isEqual(range) : !range.isEmpty) return [];

    // A visible choice can outlive its request. VS Code applies the snippet
    // BEFORE the command. Echo only text typed since this item was offered,
    // leaving the existing prefix in place. Never dismiss unrelated choices.
    const count = pos.character - range.start.character;
    const choice = new v.CompletionItem(item.label, item.kind);
    choice.range = new v.Range(pos, pos);
    choice.insertText = new v.SnippetString(count === 0
      ? "${TM_CURRENT_WORD}$0" : "${TM_CURRENT_WORD/^.{0," + count + "}//}$0");
    const key = {};
    actions.set(key, () => {
      if (!this.current(version) || v.window.activeTextEditor !== editor ||
          editor.selections.length !== 1 || !editor.selection.isEmpty ||
          !editor.selection.active.isEqual(pos)) return;
      const edit = new v.WorkspaceEdit();
      edit.replace(doc.uri, range, text);
      // Include the open provider in VS Code's atomic version check without
      // changing its contents, dirty flag or undo history.
      const provider = this.provider.document;
      if (provider) edit.insert(provider.uri, new v.Position(0, 0), "");
      void ws.applyEdit(edit);
    });
    choice.command = { command: accept, title: "Insert current member", arguments: [key] };
    return [choice];
  }

  private report(batch: PublishDiagnosticsParams) {
    if (!this.active) return;
    const slot = this.slots.find(s => s.uri.toString() === batch.uri);
    if (!slot) return;
    // A close clear separates old messages from a reopened version 1.
    if (batch.version === undefined) {
      if (slot.closing > 0 && batch.diagnostics.length === 0) slot.closing--;
      this.acknowledged = false;
      return;
    }
    const previous = this.acknowledged;
    this.acknowledged = false;
    if (!slot.document || batch.version !== slot.document.version ||
        this.slots.some(s => s.closing || !s.current())) return;
    if (batch.diagnostics.some(({ data: d }) =>
      d?.callerOpen !== this.caller.generation || d.providerOpen !== this.provider.generation ||
      d.callerVersion !== (this.caller.document?.version ?? null) ||
      d.providerVersion !== (this.provider.document?.version ?? null))) return;

    // Empty reports lack per-item provenance. The server publishes the
    // current provider first, even when both lists are empty.
    if (slot === this.caller && this.provider.document && !previous) return;
    this.acknowledged = slot === this.provider;
    const converter = this.client.protocol2CodeConverter;
    this.reports.set(slot.uri, batch.diagnostics.map(d => converter.asDiagnostic(d)));
  }
}

let shutdown: (() => Promise<void>) | undefined;

export function activate(context: v.ExtensionContext) {
  // Keep the published problems through a restart. Disposing the SDK's own
  // collection would briefly clear still-current errors before dirty replay.
  const reports = v.languages.createDiagnosticCollection("rattle-tools");
  const status = v.languages.createLanguageStatusItem("rattleTools.pair", ["rattle", "antt"]);
  status.name = "Rattle Tools";
  status.command = { title: "Restart Pair Server", command: restart };
  let session: Pair | undefined;
  let queue = Promise.resolve();
  let generation = 0;
  let waiting = false;
  let configured = userPath();

  function setup(reason: string) {
    reports.clear();
    status.text = "Rattle Tools · coloring only";
    status.detail = reason;
    status.severity = v.LanguageStatusSeverity.Warning;
    const id = generation;
    void v.window.showWarningMessage(reason, "Open User Settings", "Retry")
      .then(action => {
        if (id !== generation) return;
        if (action === "Retry") void refresh();
        if (action === "Open User Settings") void v.commands.executeCommand(
          "workbench.action.openSettings", "@id:" + setting);
      });
  }

  async function stop() {
    if (session) await session.stop();
    session = undefined;
  }

  function refresh(dispose = false, failure?: string) {
    const id = ++generation;
    waiting = false;
    session?.retire();
    queue = queue.then(async () => {
      await stop();
      if (id !== generation || dispose) return;
      if (failure) return setup(failure);
      if (!ws.isTrusted) return setup("Restricted Mode allows coloring only. Review workspace trust before starting the server.");
      const folders = ws.workspaceFolders;
      if (v.env.remoteName || folders?.length !== 1 || folders[0].uri.scheme !== "file") {
        return setup("Open one local folder with src/lib.rt and specs/Lib.antt.");
      }
      const folder = folders[0];
      const slots = pairFiles(folder.uri);
      if (!ws.textDocuments.some(doc => slots.some(slot => slot.matches(doc)))) {
        reports.clear();
        status.text = "Rattle Tools · coloring only";
        status.detail = "Open src/lib.rt or specs/Lib.antt in the pair folder.";
        waiting = true;
        return;
      }
      const command = executable(folder.uri.fsPath);
      if (!command) return setup(
        "Set rattleTools.serverPath in User Settings to the absolute path of a private " +
        "executable outside this project. Copy the file and avoid symbolic and hard links.");
      status.text = "Rattle Tools · starting";
      session = new Pair(folder, command, reports, () => {
        if (id === generation) void refresh(false, "The server stopped. Check rattleTools.serverPath and retry.");
      });
      await session.start();
      if (id !== generation) return;
      status.text = "Rattle Tools · local pair";
      status.detail = "Structural checks, definitions and member suggestions only.";
      status.severity = v.LanguageStatusSeverity.Information;
    }).catch(async error => {
      if (id === generation && !dispose) {
        const reason = error instanceof Error ? error.message : String(error);
        setup(reason + " Check rattleTools.serverPath and restart the pair server.");
      }
      await stop().catch(e => console.error("Rattle Tools shutdown", e));
    });
    return queue;
  }

  shutdown = () => refresh(true);
  context.subscriptions.push(
    status, reports,
    v.commands.registerCommand(restart, () => refresh()),
    v.commands.registerCommand(accept, (key: object) => actions.get(key)?.()),
    ws.onDidGrantWorkspaceTrust(() => void refresh()),
    ws.onDidChangeWorkspaceFolders(() => { reports.clear(); void refresh(); }),
    ws.onDidCloseTextDocument(doc => { if (reports.has(doc.uri)) reports.delete(doc.uri); }),
    ws.onDidOpenTextDocument(() => { if (waiting) void refresh(); }),
    ws.onDidChangeConfiguration(event => {
      if (event.affectsConfiguration(setting) && userPath() !== configured) {
        configured = userPath();
        void refresh();
      }
    }),
  );
  return refresh();
}

export function deactivate() {
  return shutdown?.();
}
