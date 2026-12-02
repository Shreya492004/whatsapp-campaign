import { forwardRef, useCallback, useEffect, useImperativeHandle, useRef, useState, type PointerEvent as ReactPointerEvent, type WheelEvent } from "react";
import { BLOCK_TYPES, outputsOf } from "../../../services/chatbotEngine";
import type { Block, BlockConnection } from "../../../types/chatbot";
import { BLOCK_TONE, NODE_BODY, NODE_HEAD, NODE_ROW, NODE_W, blockSummary, curve, inputPoint, nodeHeight, portPoint, type SummaryContext } from "../blockMeta";

interface BotCanvasProps {
  blocks: Block[];
  connections: BlockConnection[];
  selectedBlockId: string | null;
  selectedConnectionId: string | null;
  errorBlockIds: Set<string>;
  visited: Set<string>;
  activeBlockId: string | null;
  readOnly: boolean;
  summary: SummaryContext;
  onSelectBlock: (id: string | null) => void;
  onSelectConnection: (id: string | null) => void;
  onMoveBlock: (id: string, x: number, y: number) => void;
  onConnect: (from: string, port: string, to: string) => void;
  onDeleteConnection: (id: string) => void;
}

export interface BotCanvasHandle {
  /** Centre of the visible area in canvas coordinates, for placing new blocks. */
  viewCenter: () => { x: number; y: number };
  fit: () => void;
}

type Drag =
  | { kind: "pan"; startX: number; startY: number; panX: number; panY: number }
  | { kind: "block"; id: string; startX: number; startY: number; blockX: number; blockY: number; moved: boolean }
  | { kind: "link"; from: string; port: string };

const MIN_ZOOM = 0.2;
const MAX_ZOOM = 1.6;
const GRID = 10;
const snap = (v: number) => Math.round(v / GRID) * GRID;

/** Pan/zoom canvas: drag the background to pan, drag a block header to move it, drag from a ● port onto a block to connect. */
export const BotCanvas = forwardRef<BotCanvasHandle, BotCanvasProps>(function BotCanvas(props, ref) {
  const { blocks, connections, selectedBlockId, selectedConnectionId, errorBlockIds, visited, activeBlockId, readOnly, summary } = props;
  const viewport = useRef<HTMLDivElement>(null);
  const [pan, setPan] = useState({ x: 40, y: 40 });
  const [zoom, setZoom] = useState(0.9);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [cursor, setCursor] = useState<{ x: number; y: number } | null>(null);
  const [hoverTarget, setHoverTarget] = useState<string | null>(null);
  const propsRef = useRef(props);
  propsRef.current = props;

  const toCanvas = useCallback(
    (clientX: number, clientY: number) => {
      const rect = viewport.current!.getBoundingClientRect();
      return { x: (clientX - rect.left - pan.x) / zoom, y: (clientY - rect.top - pan.y) / zoom };
    },
    [pan, zoom],
  );

  const fit = useCallback(() => {
    const el = viewport.current;
    if (!el || blocks.length === 0) return;
    const minX = Math.min(...blocks.map((b) => b.x));
    const minY = Math.min(...blocks.map((b) => b.y));
    const maxX = Math.max(...blocks.map((b) => b.x + NODE_W));
    const maxY = Math.max(...blocks.map((b) => b.y + nodeHeight(b)));
    const { width, height } = el.getBoundingClientRect();
    // Never fit above 100%, so a small bot doesn't open blown up.
    const z = Math.min(1, Math.max(MIN_ZOOM, Math.min((width - 80) / (maxX - minX), (height - 80) / (maxY - minY))));
    setZoom(z);
    setPan({ x: (width - (maxX - minX) * z) / 2 - minX * z, y: (height - (maxY - minY) * z) / 2 - minY * z });
  }, [blocks]);

  useImperativeHandle(
    ref,
    () => ({
      viewCenter: () => {
        const rect = viewport.current!.getBoundingClientRect();
        return { x: snap((rect.width / 2 - pan.x) / zoom - NODE_W / 2), y: snap((rect.height / 2 - pan.y) / zoom - 60) };
      },
      fit,
    }),
    [pan, zoom, fit],
  );

  // Fit once when the editor opens.
  const fitted = useRef(false);
  useEffect(() => {
    if (!fitted.current && blocks.length) {
      fitted.current = true;
      fit();
    }
  }, [blocks.length, fit]);

  // Window-level listeners while dragging, so the pointer can leave the element.
  useEffect(() => {
    if (!drag) return;
    function move(e: PointerEvent) {
      if (!drag) return;
      if (drag.kind === "pan") setPan({ x: drag.panX + e.clientX - drag.startX, y: drag.panY + e.clientY - drag.startY });
      else if (drag.kind === "block") {
        const dx = (e.clientX - drag.startX) / zoom;
        const dy = (e.clientY - drag.startY) / zoom;
        if (!drag.moved && Math.hypot(dx, dy) < 3) return;
        drag.moved = true;
        propsRef.current.onMoveBlock(drag.id, snap(drag.blockX + dx), snap(drag.blockY + dy));
      } else {
        setCursor(toCanvas(e.clientX, e.clientY));
        const target = (document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null)?.closest<HTMLElement>("[data-block-id]");
        setHoverTarget(target?.dataset.blockId ?? null);
      }
    }
    function up(e: PointerEvent) {
      if (drag?.kind === "link") {
        const target = (document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null)?.closest<HTMLElement>("[data-block-id]");
        const to = target?.dataset.blockId;
        const toBlock = propsRef.current.blocks.find((b) => b.id === to);
        if (to && to !== drag.from && toBlock && toBlock.type !== "start") propsRef.current.onConnect(drag.from, drag.port, to);
      }
      setDrag(null);
      setCursor(null);
      setHoverTarget(null);
    }
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }, [drag, zoom, toCanvas]);

  function onWheel(e: WheelEvent<HTMLDivElement>) {
    e.preventDefault();
    const rect = viewport.current!.getBoundingClientRect();
    const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1)));
    // Zoom around the pointer.
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    setPan({ x: px - ((px - pan.x) / zoom) * next, y: py - ((py - pan.y) / zoom) * next });
    setZoom(next);
  }

  function zoomBy(factor: number) {
    const rect = viewport.current!.getBoundingClientRect();
    const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom * factor));
    const cx = rect.width / 2;
    const cy = rect.height / 2;
    setPan({ x: cx - ((cx - pan.x) / zoom) * next, y: cy - ((cy - pan.y) / zoom) * next });
    setZoom(next);
  }

  // React's wheel listener is passive; attach a non-passive one so preventDefault stops page scroll.
  useEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const stop = (e: globalThis.WheelEvent) => e.preventDefault();
    el.addEventListener("wheel", stop, { passive: false });
    return () => el.removeEventListener("wheel", stop);
  }, []);

  function startPan(e: ReactPointerEvent<HTMLDivElement>) {
    if (e.button !== 0 || e.target !== e.currentTarget) return;
    props.onSelectBlock(null);
    props.onSelectConnection(null);
    setDrag({ kind: "pan", startX: e.clientX, startY: e.clientY, panX: pan.x, panY: pan.y });
  }

  const byId = new Map(blocks.map((b) => [b.id, b]));
  const linkFrom = drag?.kind === "link" ? byId.get(drag.from) : undefined;
  const linkStart = drag?.kind === "link" && linkFrom ? portPoint(linkFrom, drag.port) : null;

  return (
    <div className={`bot-viewport${drag?.kind === "pan" ? " is-panning" : ""}`} ref={viewport} onPointerDown={startPan} onWheel={onWheel}>
      <div className="bot-stage" style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }} onPointerDown={startPan}>
        <svg className="bot-edges" aria-hidden="true">
          <defs>
            <marker id="bot-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
              <path d="M 0 0 L 10 5 L 0 10 z" />
            </marker>
          </defs>
          {connections.map((c) => {
            const from = byId.get(c.from);
            const to = byId.get(c.to);
            const a = from && portPoint(from, c.port);
            if (!from || !to || !a) return null;
            const d = curve(a, inputPoint(to));
            const selected = c.id === selectedConnectionId;
            const walked = visited.has(c.from) && visited.has(c.to);
            return (
              <g key={c.id} className={`bot-edge${selected ? " is-selected" : ""}${walked ? " is-walked" : ""}`}>
                <path className="bot-edge-hit" d={d} onPointerDown={(e) => e.stopPropagation()} onClick={() => props.onSelectConnection(c.id)} />
                <path className="bot-edge-line" d={d} markerEnd="url(#bot-arrow)" />
              </g>
            );
          })}
          {linkStart && cursor && <path className="bot-edge-draft" d={curve(linkStart, cursor)} />}
        </svg>

        {connections
          .filter((c) => c.id === selectedConnectionId && !readOnly)
          .map((c) => {
            const from = byId.get(c.from);
            const to = byId.get(c.to);
            const a = from && portPoint(from, c.port);
            if (!from || !to || !a) return null;
            const b = inputPoint(to);
            return (
              <button
                key={c.id}
                type="button"
                className="bot-edge-delete"
                style={{ left: (a.x + b.x) / 2, top: (a.y + b.y) / 2 }}
                aria-label="Delete this connection"
                onPointerDown={(e) => e.stopPropagation()}
                onClick={() => props.onDeleteConnection(c.id)}
              >
                ×
              </button>
            );
          })}

        {blocks.map((b) => {
          const outputs = outputsOf(b);
          const tone = BLOCK_TONE[b.type];
          const classes = [
            "bot-node",
            `tone-${tone}`,
            b.id === selectedBlockId && "is-selected",
            errorBlockIds.has(b.id) && "has-error",
            visited.has(b.id) && "is-visited",
            b.id === activeBlockId && "is-active",
            hoverTarget === b.id && drag?.kind === "link" && b.id !== drag.from && b.type !== "start" && "is-drop-target",
          ]
            .filter(Boolean)
            .join(" ");
          return (
            <div
              key={b.id}
              data-block-id={b.id}
              className={classes}
              style={{ left: b.x, top: b.y, width: NODE_W, height: nodeHeight(b) }}
              onPointerDown={(e) => {
                e.stopPropagation();
                props.onSelectBlock(b.id);
                props.onSelectConnection(null);
              }}
            >
              <div
                className="bot-node-head"
                style={{ height: NODE_HEAD }}
                onPointerDown={(e) => {
                  if (readOnly || e.button !== 0) return;
                  setDrag({ kind: "block", id: b.id, startX: e.clientX, startY: e.clientY, blockX: b.x, blockY: b.y, moved: false });
                }}
              >
                {b.type !== "start" && <span className="bot-node-in" aria-hidden="true" />}
                <span className="bot-node-type">{b.type === "start" ? "Start" : BLOCK_TYPES[b.type].label}</span>
                {errorBlockIds.has(b.id) && <span className="bot-node-flag" title="This block has a problem">!</span>}
              </div>
              <button type="button" className="bot-node-body" style={{ height: NODE_BODY }} onClick={() => props.onSelectBlock(b.id)}>
                {blockSummary(b, summary)}
              </button>
              {outputs.map((o) => {
                const linked = connections.some((c) => c.from === b.id && c.port === o.port);
                return (
                  <div key={o.port} className="bot-node-out" style={{ height: NODE_ROW }}>
                    <span className="bot-node-out-label">{o.label}</span>
                    <span
                      className={`bot-port${linked ? " is-linked" : ""}`}
                      role={readOnly ? undefined : "button"}
                      aria-label={`Connect "${o.label}" to a block`}
                      title="Drag onto a block to connect"
                      onPointerDown={(e) => {
                        if (readOnly) return;
                        e.stopPropagation();
                        setCursor(toCanvas(e.clientX, e.clientY));
                        setDrag({ kind: "link", from: b.id, port: o.port });
                      }}
                    />
                  </div>
                );
              })}
            </div>
          );
        })}
      </div>

      <div className="bot-zoom" onPointerDown={(e) => e.stopPropagation()}>
        <button type="button" aria-label="Zoom out" onClick={() => zoomBy(1 / 1.2)}>
          −
        </button>
        <span>{Math.round(zoom * 100)}%</span>
        <button type="button" aria-label="Zoom in" onClick={() => zoomBy(1.2)}>
          +
        </button>
        <button type="button" onClick={fit}>
          Fit
        </button>
      </div>
      {blocks.length <= 1 && !readOnly && <p className="bot-hint">Add a block from the left, then drag from a ● port onto it to connect.</p>}
    </div>
  );
});
