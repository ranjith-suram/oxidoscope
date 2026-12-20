import type { NodeKind } from '../ir';

const CHAR_WIDTH = 7.4;
const MAX_CHARS = 44;
export const NODE_HEIGHT = 38;

export function displayLabel(label: string): string {
  const oneLine = label.replace(/\s+/g, ' ').trim();
  return oneLine.length > MAX_CHARS ? `${oneLine.slice(0, MAX_CHARS - 1)}…` : oneLine;
}

/** Node box estimated from the label length: no DOM measuring, so layout can run in a worker. */
export function nodeSize(kind: NodeKind, label: string): { width: number; height: number } {
  const text = displayLabel(label).length * CHAR_WIDTH;
  switch (kind) {
    case 'branch':
      return { width: Math.max(120, text * 1.5 + 40), height: NODE_HEIGHT + 24 };
    case 'await':
      return { width: Math.max(90, text + 64), height: NODE_HEIGHT };
    case 'matchArm':
      return { width: Math.max(70, text + 24), height: NODE_HEIGHT - 6 };
    default:
      return { width: Math.max(80, text + 36), height: NODE_HEIGHT };
  }
}
