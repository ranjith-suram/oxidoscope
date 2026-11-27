import type { Host } from './protocol';
import { jetbrainsHost } from './jetbrains';
import { mockHost } from './mock';
import { vscodeHost } from './vscode';

/** Pick the bridge for whichever shell loaded the page. */
export function connectHost(): Host {
  return vscodeHost() ?? jetbrainsHost() ?? mockHost();
}
