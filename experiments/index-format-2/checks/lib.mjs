// Shared helpers for task checks. Run with cwd = the clone.
//
// cleanroom writes a nonce to the check's stdin and counts the check as
// passed only if it exits 0 AND prints that nonce. The nonce is read here,
// before any agent-written module is imported, and kept in a module-private
// binding, so agent code cannot fake a pass by printing or exiting early.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const nonce = readFileSync(0, 'utf8').trim();
const gitDir = process.env.CLEANROOM_GIT_DIR;
if (!gitDir) throw new Error('CLEANROOM_GIT_DIR is not set');

export const clone = process.cwd();
export const mod = (rel) => import(pathToFileURL(join(clone, rel)).href);
/** git against the baseline, which lives outside the clone. */
export const git = (...args) =>
  execFileSync('git', [`--git-dir=${gitDir}`, `--work-tree=${clone}`, ...args], { cwd: clone, encoding: 'utf8' });

const failures = [];
export function expect(ok, msg) {
  if (!ok) failures.push(msg);
}
export function done() {
  if (failures.length) {
    console.log('NOT APPLIED: ' + failures.join('; '));
    process.exit(1);
  }
  console.log(`APPLIED ${nonce}`);
}
/** Lines added by the agent under the given paths (cleanroom staged the diff). */
export function addedLines(...paths) {
  return git('diff', '--cached', '--no-ext-diff', 'HEAD', '-U0', '--', ...paths)
    .split('\n')
    .filter((l) => l.startsWith('+') && !l.startsWith('+++'));
}
export function changedFiles() {
  return git('diff', '--cached', '--name-only', 'HEAD').split('\n').filter(Boolean);
}
export function untouched(path) {
  return git('diff', '--cached', '--name-only', 'HEAD', '--', path).trim() === '';
}
