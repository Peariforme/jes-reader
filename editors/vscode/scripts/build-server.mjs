// Builds jes-reader-lsp in release mode and copies it into server/, where
// the extension looks for it by default.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, renameSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const extension = dirname(dirname(fileURLToPath(import.meta.url)));
const workspace = join(extension, '..', '..');
const exe = process.platform === 'win32' ? 'jes-reader-lsp.exe' : 'jes-reader-lsp';
const target = join(extension, 'server', exe);

execFileSync('cargo', ['build', '--release', '-p', 'jes-reader-lsp'], {
  cwd: workspace,
  stdio: 'inherit',
});
mkdirSync(join(extension, 'server'), { recursive: true });
// Windows locks the binary of a running server (an Extension Development
// Host left open) against writes, but not against renames: move it aside,
// so that the next start of the server runs the new one.
const old = `${target}.old`;
try {
  rmSync(old, { force: true });
} catch {
  // Still running from an earlier rebuild: keep it, the rename below fails
  // and the copy reports the lock.
}
try {
  renameSync(target, old);
} catch {
  // No binary yet, or the old one could not be moved: copy over it.
}
copyFileSync(join(workspace, 'target', 'release', exe), target);
console.log(`server/${exe} ready: run "JES Reader: Restart Server" in a window that already uses it`);
