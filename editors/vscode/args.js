// What the app is started with. Lines are counted from 1 there, and from 0 in the editor.
'use strict';
const path = require('node:path');

/** The file at the line of the cursor. */
const open = (file, at) => ['--open', `${file}:${at.line + 1}:${at.character + 1}`];
/** The same with the lines that are chosen. One that is only touched at its beginning is not among them. */
const ask = (file, sel) => {
  const last = sel.end.character === 0 && sel.end.line > sel.start.line ? sel.end.line - 1 : sel.end.line;
  return ['--open', `${file}:${sel.start.line + 1}`, '--ask', `${sel.start.line + 1}-${last + 1}`];
};
/** Where the program is: what he wrote, or where its setup puts it. */
const program = (said, env, there) => {
  const l = said ? [said] : [env.LOCALAPPDATA && path.win32.join(env.LOCALAPPDATA, 'Programs', 'Batriq', 'Batriq.exe')];
  return l.find(p => p && path.win32.basename(p).toLowerCase() === 'batriq.exe' && there(p));
};
module.exports = { open, ask, program };
