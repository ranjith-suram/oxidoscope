// Development-only extension for S1 task 3.3: runs ui/bench.html inside a real VS Code
// webview, writes the result to $OXIDOSCOPE_S1_OUT and closes the window. Launched by
// `cargo xtask bench-vscode` with a throwaway profile; does nothing when the variable is unset.
const vscode = require('vscode');
const fs = require('node:fs');
const crypto = require('node:crypto');

function activate() {
  const out = process.env.OXIDOSCOPE_S1_OUT;
  if (!out) return;

  const repo = vscode.Uri.joinPath(vscode.Uri.file(__dirname), '..', '..', '..');
  const panel = vscode.window.createWebviewPanel('oxidoscope.s1bench', 'S1 bench', vscode.ViewColumn.One, {
    enableScripts: true,
    localResourceRoots: [repo],
  });
  const webview = panel.webview;
  const uri = (path) => webview.asWebviewUri(vscode.Uri.joinPath(repo, path)).toString();
  const nonce = crypto.randomBytes(16).toString('base64');
  const csp = [
    "default-src 'none'",
    `script-src 'nonce-${nonce}' 'wasm-unsafe-eval' ${webview.cspSource}`,
    `connect-src ${webview.cspSource}`,
    "style-src 'unsafe-inline'",
  ].join('; ');

  webview.onDidReceiveMessage((result) => {
    result.vscodeVersion = vscode.version;
    result.electron = process.versions.electron;
    fs.writeFileSync(out, JSON.stringify(result, null, 2));
    setTimeout(() => vscode.commands.executeCommand('workbench.action.quit'), 200);
  });

  webview.html = `<!doctype html>
<html><head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="${csp}">
<style>body { font: 13px monospace; }</style>
</head><body>
<pre id="out">running…</pre>
<script nonce="${nonce}">
  const vscodeApi = acquireVsCodeApi();
  window.S1_CORPUS = ${JSON.stringify(uri('target/corpus') + '/')};
  window.addEventListener('oxidoscope-s1-result', (e) => vscodeApi.postMessage(e.detail));
</script>
<script type="module" nonce="${nonce}" src="${uri('ui/bench/browser.js')}"></script>
</body></html>`;
}

module.exports = { activate, deactivate() {} };
