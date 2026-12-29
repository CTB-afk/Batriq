'use strict';
const { test } = require('node:test');
const eq = require('node:assert').deepStrictEqual;
const a = require('./args.js');
const p = (line, character) => ({ line, character });
test('the line and the column', () => eq(a.open('F:\\a b\\x.js', p(0, 4)), ['--open', 'F:\\a b\\x.js:1:5']));
test('the lines that are chosen', () => {
  eq(a.ask('x', { start: p(2, 3), end: p(5, 1) })[3], '3-6');
  eq(a.ask('x', { start: p(2, 0), end: p(5, 0) })[3], '3-5');
  eq(a.ask('x', { start: p(2, 0), end: p(2, 0) })[3], '3-3');
});
test('only the program itself is started', () => {
  eq(a.program('C:\\x\\other.exe', {}, () => true), undefined);
  eq(a.program('C:\\x\\Batriq.exe', {}, () => true), 'C:\\x\\Batriq.exe');
  eq(a.program('', {}, () => true), undefined);
  eq(a.program('', { LOCALAPPDATA: 'C:\\u' }, () => true), 'C:\\u\\Programs\\Batriq\\Batriq.exe');
});
