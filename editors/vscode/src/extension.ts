import * as vscode from 'vscode';
import { randomBytes } from 'node:crypto';

// Message shapes mirror ui/src/host/protocol.ts (protocol v1). Theme needs no message here:
// the UI reads the --vscode-* variables and the body classes VS Code maintains.
type UiMessage =
  | { type: 'ready' }
  | { type: 'reveal'; uri: string; range: { start: Pos; end: Pos } }
  | { type: 'log'; level: 'info' | 'warn' | 'error'; message: string }
  | { type: 'ping'; id: number };
type Pos = { line: number; character: number };

const DEBOUNCE_MS = 100;

export function activate(context: vscode.ExtensionContext) {
  context.subscriptions.push(
    vscode.commands.registerCommand('oxidoscope.openPreviewToSide', () =>
      Preview.show(context.extensionUri, context.extensionMode !== vscode.ExtensionMode.Production),
    ),
  );
}

export function deactivate() {}

/** The single preview panel. It follows the active Rust editor, like Markdown preview. */
class Preview {
  private static current: Preview | undefined;
  private readonly disposables: vscode.Disposable[] = [];
  private ready = false;
  private timer: NodeJS.Timeout | undefined;

  static show(extensionUri: vscode.Uri, dev: boolean) {
    if (Preview.current) {
      Preview.current.panel.reveal(vscode.ViewColumn.Beside, true);
      return;
    }
    const panel = vscode.window.createWebviewPanel(
      'oxidoscope.preview',
      'Oxidoscope',
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
      {
        enableScripts: true,
        retainContextWhenHidden: true,
        localResourceRoots: [vscode.Uri.joinPath(extensionUri, 'media', 'ui')],
      },
    );
    Preview.current = new Preview(panel, extensionUri, dev);
  }

  private constructor(
    private readonly panel: vscode.WebviewPanel,
    private readonly extensionUri: vscode.Uri,
    private readonly dev: boolean,
  ) {
    panel.webview.html = this.html();
    panel.onDidDispose(() => this.dispose(), null, this.disposables);
    panel.webview.onDidReceiveMessage((m: UiMessage) => this.onUiMessage(m), null, this.disposables);

    vscode.window.onDidChangeActiveTextEditor(() => this.sendDocument(), null, this.disposables);
    vscode.workspace.onDidChangeTextDocument(
      (e) => {
        if (e.document === activeRustEditor()?.document) this.scheduleDocument();
      },
      null,
      this.disposables,
    );
    vscode.window.onDidChangeTextEditorSelection(
      (e) => {
        if (e.textEditor.document.languageId === 'rust') this.sendCaret(e.textEditor);
      },
      null,
      this.disposables,
    );
  }

  private onUiMessage(message: UiMessage) {
    switch (message.type) {
      case 'ready':
        this.ready = true;
        this.sendDocument();
        break;
      case 'reveal':
        void this.reveal(message.uri, message.range);
        break;
      case 'log':
        console.log(`[oxidoscope ui] ${message.level}: ${message.message}`);
        break;
      case 'ping':
        void this.panel.webview.postMessage({ type: 'pong', id: message.id });
        break;
    }
  }

  private scheduleDocument() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.sendDocument(), DEBOUNCE_MS);
  }

  private sendDocument() {
    const editor = activeRustEditor();
    if (!this.ready || !editor) return;
    const doc = editor.document;
    void this.panel.webview.postMessage({
      type: 'document',
      uri: doc.uri.toString(),
      text: doc.getText(),
      version: doc.version,
    });
    this.sendCaret(editor);
  }

  private sendCaret(editor: vscode.TextEditor) {
    if (!this.ready) return;
    const { line, character } = editor.selection.active;
    void this.panel.webview.postMessage({
      type: 'caret',
      uri: editor.document.uri.toString(),
      position: { line, character },
    });
  }

  private async reveal(uri: string, range: { start: Pos; end: Pos }) {
    const target = new vscode.Range(
      range.start.line,
      range.start.character,
      range.end.line,
      range.end.character,
    );
    const doc = await vscode.workspace.openTextDocument(vscode.Uri.parse(uri));
    const column =
      vscode.window.visibleTextEditors.find((e) => e.document === doc)?.viewColumn ??
      vscode.ViewColumn.One;
    const editor = await vscode.window.showTextDocument(doc, { viewColumn: column });
    editor.selection = new vscode.Selection(target.start, target.end);
    editor.revealRange(target, vscode.TextEditorRevealType.InCenterIfOutsideViewport);
  }

  private html(): string {
    const webview = this.panel.webview;
    const asset = (name: string) =>
      webview.asWebviewUri(vscode.Uri.joinPath(this.extensionUri, 'media', 'ui', name));
    const nonce = randomBytes(16).toString('base64');
    // 'wasm-unsafe-eval' lets the tier S WebAssembly module compile (spike S1); the layout
    // worker is created from a blob: URL (ui/src/graph/layout.ts).
    const csp = [
      "default-src 'none'",
      `style-src ${webview.cspSource} 'unsafe-inline'`,
      `script-src 'nonce-${nonce}' 'wasm-unsafe-eval'`,
      "worker-src blob:",
      `connect-src ${webview.cspSource}`,
      `font-src ${webview.cspSource}`,
    ].join('; ');
    return `<!doctype html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta http-equiv="Content-Security-Policy" content="${csp}">
  <link rel="stylesheet" href="${asset('oxidoscope.css')}">
</head>
<body${this.dev ? ' data-oxidoscope-dev="true"' : ''}>
  <div id="app"></div>
  <script type="module" nonce="${nonce}" src="${asset('oxidoscope.js')}"></script>
</body>
</html>`;
  }

  private dispose() {
    Preview.current = undefined;
    clearTimeout(this.timer);
    this.disposables.forEach((d) => d.dispose());
  }
}

function activeRustEditor(): vscode.TextEditor | undefined {
  const editor = vscode.window.activeTextEditor;
  return editor?.document.languageId === 'rust' ? editor : undefined;
}
