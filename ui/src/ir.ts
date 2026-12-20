// Hand-written mirror of crates/ir/src/lib.rs (serde camelCase). Replaced by generated types
// once `cargo xtask gen-types` exists. Positions are zero-based line + UTF-16 column.

export interface Position {
  line: number;
  character: number;
}

export interface Range {
  start: Position;
  end: Position;
}

export type ViewKind = 'fileMap' | 'typeGraph' | 'flowchart' | 'callGraph' | 'moduleGraph';

export type NodeKind =
  | 'module'
  | 'struct'
  | 'enum'
  | 'union'
  | 'trait'
  | 'impl'
  | 'fn'
  | 'const'
  | 'static'
  | 'typeAlias'
  | 'macro'
  | 'field'
  | 'variant'
  | 'entry'
  | 'exit'
  | 'stmt'
  | 'branch'
  | 'loop'
  | 'matchArm'
  | 'await'
  | 'errorExit'
  | 'panic'
  | 'unsafeBlock';

export type EdgeKind =
  | 'contains'
  | 'implements'
  | 'fieldType'
  | 'derives'
  | 'bound'
  | 'uses'
  | 'reExports'
  | 'calls'
  | 'controlFlow'
  | 'errorFlow'
  | 'loopBack';

export type Badge =
  | { kind: 'pub' | 'async' | 'unsafe' | 'const' | 'test' | 'panic' | 'await' }
  | { kind: 'derive'; value: string };

export interface Node {
  id: string;
  kind: NodeKind;
  label: string;
  detail?: string;
  range?: Range;
  group?: string;
  badges?: Badge[];
}

export interface Edge {
  from: string;
  to: string;
  kind: EdgeKind;
  label?: string;
}

export interface Group {
  id: string;
  kind?: NodeKind;
  label: string;
  parent?: string;
}

export interface Note {
  severity: 'info' | 'warning';
  message: string;
}

export interface Graph {
  schemaVersion: number;
  view: ViewKind;
  nodes: Node[];
  edges: Edge[];
  groups: Group[];
  notes: Note[];
}
