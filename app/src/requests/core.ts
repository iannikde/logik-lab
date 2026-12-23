import { ask, askBytes } from "./client";
import type { CheckReport, Compiled, Files, Judgement, Listing, Num, OpenedChip, Schematic, SimState, TableRow, TestResult } from "./types";

export const checkProject = (files: Files) => ask<CheckReport>({ cmd: "check", files });
export const runTests = (file?: string) => ask<TestResult[]>({ cmd: "test", file });
export const judgeTask = (files: Files, file: string) => ask<Judgement>({ cmd: "judge", files, file });
export const assembleFile = (file: string) => ask<Listing>({ cmd: "assemble", file });

export const openChip = (file: string, chip: string) => ask<OpenedChip>({ cmd: "open", file, chip });
export const viewInstance = (inst: number) => ask<Schematic>({ cmd: "view", inst });
export const setInputs = (values: [number, Num][]) => ask<null>({ cmd: "set", values });
export const settle = () => ask<SimState>({ cmd: "run", kind: "settle" });
export const stepGate = () => ask<SimState>({ cmd: "run", kind: "step" });
/** Nur die Taktflanke: Register übernehmen, die Leitungen dahinter ziehen erst mit den nächsten Schritten nach. */
export const clockEdge = () => ask<SimState>({ cmd: "run", kind: "clock" });
export const tick = (count: number) => ask<SimState>({ cmd: "run", kind: "tick", count });
export const readState = () => ask<SimState | null>({ cmd: "state" });
export const resetChip = () => ask<SimState | null>({ cmd: "reset" });
export const truthTable = () => ask<TableRow[] | null>({ cmd: "table" });

export const compileChip = (optimized: boolean) => askBytes<Compiled>({ cmd: "compile", optimized });
export const saveState = () => askBytes<{ ticks: number }>({ cmd: "save" });
export const loadState = (memory: Uint8Array, ticks: number) => ask<SimState>({ cmd: "load", ticks }, memory);

export async function readCells(mem: number, start: number, count: number): Promise<Uint32Array> {
  const [found] = await askBytes<null>({ cmd: "cells", mem, start, count });
  return found ? new Uint32Array(found.bytes.buffer, 0, found.bytes.byteLength / 4) : new Uint32Array();
}
