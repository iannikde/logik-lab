import { memo } from "react";

import type { Block, Num, Pin, Schematic as Plan, Wire } from "../requests/types";
import { cx } from "./cx";

type SchematicProps = {
  plan: Plan;
  /** Wert je Leitung. Fehlt er, liegt kein Strom an, etwa weil der Chip noch Fehler hat. */
  values: Num[] | null;
  zoom: number;
  selected: number | null;
  format: (value: Num, width: number) => string;
  onSelect: (block: number) => void;
  /** Eingang umschalten oder in einen Chip hineinschauen. */
  onOpen: (block: number) => void;
};

/** Der Schaltplan als Blaupause: Bauteile sind weiß gezeichnet, Leitungen mit Strom gelb und kräftiger nachgezogen. */
export function Schematic({ plan, values, zoom, selected, format, onSelect, onOpen }: SchematicProps) {
  return (
    <svg
      width={plan.width * zoom}
      height={plan.height * zoom}
      viewBox={`0 0 ${plan.width} ${plan.height}`}
      role="group"
      aria-label="Schaltplan"
      className="m-auto shrink-0 font-sans select-none"
    >
      {plan.wires.map((wire, index) => (
        <WireLine
          key={index}
          wire={wire}
          value={values?.[index] ?? null}
          marked={selected === wire.from || wire.to.includes(selected ?? -1)}
        />
      ))}
      {plan.wires.map((wire, index) => {
        const from = plan.blocks[wire.from];
        const value = values?.[index];
        return wire.width > 1 && from && value !== undefined ? <BusValue key={index} wire={wire} text={format(value, wire.width)} /> : null;
      })}
      {plan.blocks.map((block, index) => (
        <Part
          key={index}
          index={index}
          block={block}
          value={plan.wires.length > 0 ? ownValue(plan, values, index) : null}
          selected={index === selected}
          format={format}
          onSelect={onSelect}
          onOpen={onOpen}
        />
      ))}
    </svg>
  );
}

/** Eingänge und Ausgänge zeigen den Wert ihrer Leitung. */
function ownValue(plan: Plan, values: Num[] | null, index: number): Num | null {
  const kind = plan.blocks[index]?.kind;
  if (kind !== "input" && kind !== "output" && kind !== "register") return null;
  const wire = plan.wires.findIndex((w) => (kind === "output" ? w.to.includes(index) : w.from === index));
  return values?.[wire] ?? null;
}

type WireLineProps = { wire: Wire; value: Num | null; marked: boolean };

const WireLine = memo(function WireLine({ wire, value, marked }: WireLineProps) {
  const on = value !== null && value !== 0;
  return (
    <g className={cx("transition-colors", on ? "text-board-on" : "text-board-off")}>
      <path
        d={wire.path}
        fill="none"
        stroke="currentColor"
        strokeLinejoin="miter"
        strokeWidth={(wire.width > 1 ? 3.5 : 1.5) + (on ? 0.75 : 0) + (marked ? 1.5 : 0)}
      />
      {wire.dots.map(([x, y], index) => (
        <circle key={index} cx={x} cy={y} r={wire.width > 1 ? 4.5 : 3.5} fill="currentColor" />
      ))}
    </g>
  );
});

function BusValue({ wire, text }: { wire: Wire; text: string }) {
  const start = /^M([\d.]+) ([\d.]+)/.exec(wire.path);
  if (!start) return null;
  return (
    <text x={Number(start[1]) + 5} y={Number(start[2]) - 6} className="fill-board-on font-mono" fontSize={11}>
      {text}
    </text>
  );
}

type PartProps = {
  index: number;
  block: Block;
  value: Num | null;
  selected: boolean;
  format: (value: Num, width: number) => string;
  onSelect: (block: number) => void;
  onOpen: (block: number) => void;
};

const isOpenable = (block: Block) => block.inst !== null || block.kind === "input";

const Part = memo(function Part({ index, block, value, selected, format, onSelect, onOpen }: PartProps) {
  const { x, y, w, h, kind } = block;
  const pin = kind === "input" ? block.outputs[0] : block.inputs[0];
  const isPort = kind === "input" || kind === "output";
  const on = value !== null && value !== 0;
  const shown = value !== null && pin ? format(value, pin.width) : null;
  return (
    <g
      transform={`translate(${x} ${y})`}
      role="button"
      tabIndex={0}
      aria-label={`${block.detail || block.label} ${block.label}${shown ? `, Wert ${shown}` : ""}`}
      onClick={() => (kind === "input" ? onOpen(index) : onSelect(index))}
      onDoubleClick={() => block.inst !== null && onOpen(index)}
      onKeyDown={(event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        event.preventDefault();
        if (isOpenable(block)) onOpen(index);
        else onSelect(index);
      }}
      className={cx("outline-offset-2", isOpenable(block) && "cursor-pointer")}
    >
      {selected && (
        <rect
          x={-4}
          y={-4}
          width={w + 8}
          height={h + 8}
          rx={isPort ? h / 2 + 4 : 0}
          fill="none"
          strokeWidth={1.5}
          strokeDasharray="6 4"
          className="stroke-board-print"
        />
      )}
      <rect
        width={w}
        height={h}
        rx={isPort ? h / 2 : 0}
        className={on && isPort ? "fill-board-on stroke-board-on" : "fill-board-part stroke-board-print"}
        strokeWidth={1.5}
      />
      {kind === "output" && pin && <PinText pin={pin} x={0} anchor="start" named={false} />}
      {isPort ? <PortText block={block} on={on} shown={shown} /> : <PartText block={block} shown={shown} />}
      {block.inverted && block.outputs[0] && (
        <circle cx={w + 4} cy={block.outputs[0].y} r={4} className="fill-board stroke-board-print" strokeWidth={1.5} />
      )}
    </g>
  );
});

function PortText({ block, on, shown }: { block: Block; on: boolean; shown: string | null }) {
  const label = shown === null ? block.label : `${block.label} ${shown}`;
  return (
    <text
      x={block.w / 2}
      y={block.h / 2}
      textAnchor="middle"
      dominantBaseline="central"
      fontSize={13}
      fontWeight={600}
      className={on ? "fill-board-on-foreground" : "fill-board-print"}
    >
      {label}
    </text>
  );
}

function PartText({ block, shown }: { block: Block; shown: string | null }) {
  const { kind, w, h, label, detail } = block;
  if (kind === "bundle") return null;
  const isGate = kind === "gate";
  return (
    <>
      {!isGate && <path d={`M${w / 2 - 6} 0a6 6 0 0 0 12 0`} className="fill-board stroke-board-print" strokeWidth={1.5} />}
      <text
        x={w / 2}
        y={isGate ? h / 2 : 18}
        textAnchor="middle"
        dominantBaseline={isGate ? "central" : "auto"}
        fontSize={isGate ? 16 : 13}
        fontWeight={600}
        className="fill-board-print"
      >
        {label}
      </text>
      {!isGate && (kind !== "register" || shown !== null) && (
        <text
          x={w / 2}
          y={h - 7}
          textAnchor="middle"
          fontSize={11}
          className={cx(kind === "register" ? "fill-board-on font-mono" : "fill-board-muted")}
        >
          {kind === "register" ? shown : detail === label ? "" : detail}
        </text>
      )}
      {block.inputs.map((pin, index) => (
        <PinText key={index} pin={pin} x={6} anchor="start" named={!isGate} />
      ))}
      {!isGate && block.outputs.map((pin, index) => <PinText key={index} pin={pin} x={w - 6} anchor="end" named />)}
    </>
  );
}

function PinText({ pin, x, anchor, named }: { pin: Pin; x: number; anchor: "start" | "end"; named: boolean }) {
  return (
    <>
      {named && (
        <text x={x} y={pin.y} textAnchor={anchor} dominantBaseline="central" fontSize={11} className="fill-board-muted">
          {pin.name}
        </text>
      )}
      {pin.note !== null && (
        <text x={-6} y={pin.y - 5} textAnchor="end" fontSize={10} className="fill-board-muted font-mono">
          {pin.note}
        </text>
      )}
    </>
  );
}
