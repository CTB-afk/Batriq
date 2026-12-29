// It asks Batriq, which is a program of its own, for a file. It sends nothing over the network and reads no file.
'use strict';
const vscode = require('vscode');
const { spawn } = require('node:child_process');
const { existsSync } = require('node:fs');
const args = require('./args.js');

const ar = vscode.env.language.startsWith('ar');
const t = (en, his) => ar ? his : en;

async function go(make) {
  const e = vscode.window.activeTextEditor;
  if (!e || e.document.uri.scheme !== 'file') return;
  // Batriq reads the file as it is on the disk
  if (e.document.isDirty && !await e.document.save()) return;
  const exe = args.program(vscode.workspace.getConfiguration('batriq').get('path'), process.env, existsSync);
  if (!exe) {
    const set = t('Set its place', 'حدد مكانه');
    const said = await vscode.window.showWarningMessage(t('Batriq was not found on this computer.', 'ما لقيت بطريق على هذا الجهاز.'), set);
    if (said === set) vscode.commands.executeCommand('workbench.action.openSettings', 'batriq.path');
    return;
  }
  const p = spawn(exe, make(e.document.uri.fsPath, e.selection), { detached: true, stdio: 'ignore', shell: false });
  p.on('error', x => vscode.window.showErrorMessage(`${t('Batriq did not start', 'بطريق ما اشتغل')}: ${x.message}`));
  p.unref();
}
exports.activate = c => c.subscriptions.push(
  vscode.commands.registerCommand('batriq.open', () => go((f, s) => args.open(f, s.active))),
  vscode.commands.registerCommand('batriq.ask', () => go((f, s) => args.ask(f, s))),
);
exports.deactivate = () => {};
