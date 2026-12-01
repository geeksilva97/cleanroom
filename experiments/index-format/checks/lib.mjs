// Shared helpers for task checks. Run with cwd = the clone.
import { execSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

export const clone = process.cwd();
export const mod = (rel) => import(pathToFileURL(join(clone, rel)).href);
export const sh = (cmd) => execSync(cmd, { cwd: clone, encoding: 'utf8' });

const failures = [];
export function expect(ok, msg) {
  if (!ok) failures.push(msg);
}
export function done() {
  if (failures.length) {
    console.log('NOT APPLIED: ' + failures.join('; '));
    process.exit(1);
  }
  console.log('APPLIED');
}
/** Lines added by the agent under the given paths (diff is already staged). */
export function addedLines(...paths) {
  return sh(`git diff --cached HEAD -U0 -- ${paths.join(' ')}`)
    .split('\n')
    .filter((l) => l.startsWith('+') && !l.startsWith('+++'));
}
export function changedFiles() {
  return sh('git diff --cached --name-only HEAD').split('\n').filter(Boolean);
}
export function untouched(path) {
  return sh(`git diff --cached --name-only HEAD -- ${path}`).trim() === '';
}
