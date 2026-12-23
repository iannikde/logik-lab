/** Antworten des Kerns. Die Namen entsprechen `crates/logik-wasm/src/session.rs`. */

export type Result<T> = [T, null] | [null, string];

/** Zahlen über 53 Bit kommen als Text, weil JavaScript sie sonst rundet. */
export type Num = number | string;

export type Files = Record<string, string>;

export type Span = { file: string; from: number; to: number };

export type Diagnostic = {
  severity: "error" | "warning";
  message: string;
  hint: string | null;
  fix: { label: string; insertTop: string } | null;
  span: Span | null;
};

export type Port = { name: string; width: number };

export type ChipInfo = {
  name: string;
  file: string;
  main: boolean;
  broken: boolean;
  span: Span | null;
  params: string[];
  inputs: Port[];
  outputs: Port[];
  hasDevices: boolean;
  parts: string[];
};

export type CheckReport = { diagnostics: Diagnostic[]; chips: ChipInfo[]; tests: number };

export type TestRow = { inputs: Num[]; expected: (Num | null)[]; got: Num[]; ok: boolean; span: Span | null };

export type TestResult = {
  chip: string;
  span: Span | null;
  inputs: string[];
  outputs: string[];
  clocked: boolean;
  passed: boolean;
  problem: Diagnostic | null;
  rows: TestRow[];
};

export type Judgement = { passed: boolean; diagnostics: Diagnostic[]; tests: TestResult[]; parts: string[] };

export type Device =
  | { kind: "screen"; mem: number; width: number; height: number; start: number }
  | { kind: "textScreen"; mem: number; columns: number; rows: number; start: number }
  | { kind: "keyboard"; code: number; count: number; down: number }
  | { kind: "mouse"; x: number; y: number; down: number }
  | { kind: "clock"; ms: number; seconds: number }
  | { kind: "button"; label: string; input: number }
  | { kind: "switch"; label: string; input: number }
  | { kind: "lamp"; label: string; output: number }
  | { kind: "display"; label: string; output: number; width: number };

export type MemInfo = { name: string; depth: number; width: number };

export type OpenedChip = {
  problem: Diagnostic | null;
  loop: Diagnostic | null;
  inputs: Port[];
  outputs: Port[];
  devices: Device[];
  mems: MemInfo[];
  clocked: boolean;
};

export type Pin = { name: string; width: number; y: number; note: string | null };

export type BlockKind = "input" | "output" | "gate" | "chip" | "device" | "register" | "memory" | "bundle";

export type Block = {
  kind: BlockKind;
  label: string;
  detail: string;
  inverted: boolean;
  x: number;
  y: number;
  w: number;
  h: number;
  span: Span | null;
  inst: number | null;
  inputs: Pin[];
  outputs: Pin[];
};

export type Wire = { path: string; dots: [number, number][]; width: number; name: string | null; from: number; to: number[] };

export type Schematic = {
  blocks: Block[];
  wires: Wire[];
  width: number;
  height: number;
  tooBig: boolean;
  path: { inst: number; name: string; chip: string }[];
};

export type SimState = {
  wires: Num[];
  inputs: Num[];
  outputs: Num[];
  ticks: number;
  settled: boolean;
  oscillates: boolean;
};

export type TableRow = { inputs: Num[]; outputs: Num[] };

export type Slot = { name: string; width: number; offset: number };
export type Cells = { name: string; depth: number; width: number; offset: number; cellBytes: number };
export type Layout = { inputs: Slot[]; regs: Slot[]; outputs: Slot[]; mems: Cells[] };

export type CompileReport = { gatesBefore: number; gatesAfter: number; proven: [string, number][] };

export type Compiled = { layout: Layout; devices: Device[]; report: CompileReport } | { problem: Diagnostic };

export type Listing = {
  listing: { line: number; address: number; words: Num[] }[];
  size: number;
  labels: Record<string, number>;
};
