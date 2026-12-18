import { useEffect, useRef, useState } from "react";

interface Props {
  source: string;
  type: string;
}

export function Simulation3dViewer({ source, type }: Props) {
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const [turn, setTurn] = useState(0);
  const [zoom, setZoom] = useState(1);
  const dragStart = useRef<number | null>(null);

  useEffect(() => {
    const node = canvas.current;
    const context = node?.getContext("2d");
    if (!node || !context) return;

    context.clearRect(0, 0, node.width, node.height);
    context.fillStyle = "#eaf1f7";
    context.fillRect(0, 0, node.width, node.height);
    context.save();
    context.translate(node.width / 2, node.height / 2);
    context.rotate(turn * Math.PI / 180);
    context.scale(zoom, zoom);
    context.fillStyle = "#0f4c81";
    context.fillRect(-44, -44, 88, 88);
    context.fillStyle = "#fff";
    context.fillRect(-22, -22, 44, 44);
    context.restore();

    return () => context.clearRect(0, 0, node.width, node.height);
  }, [turn, zoom]);

  if (source.startsWith("https://") && type === "video") {
    return (
      <video className="mt-3 aspect-video w-full rounded-lg bg-black"
        controls preload="metadata" src={source}
      />
    );
  }

  return (
    <div className="mt-3 space-y-2">
      <canvas
        ref={canvas}
        width={480}
        height={240}
        aria-label="Mô phỏng tương tác, kéo để xoay, dùng nút phóng to để điều chỉnh kích thước"
        className="h-48 w-full touch-pan-y rounded-lg border border-border"
        onPointerDown={event => {
          dragStart.current = event.clientX;
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={event => {
          const start = dragStart.current;
          if (start !== null && event.buttons === 1) {
            setTurn(value => value + (event.clientX - start) * 0.8);
            dragStart.current = event.clientX;
          }
        }}
        onPointerUp={() => { dragStart.current = null; }}
        onPointerCancel={() => { dragStart.current = null; }}
        onWheel={event => setZoom(value =>
          Math.max(0.65, Math.min(1.8, value + (event.deltaY < 0 ? 0.05 : -0.05)))
        )}
      />
      <div className="flex items-center gap-2">
        <button type="button" className="h-9 rounded-md border border-border px-3 text-sm"
          aria-label="Thu nhỏ mô hình" onClick={() => setZoom(value => Math.max(0.65, value - 0.1))}
        >−</button>
        <button type="button" className="h-9 rounded-md border border-border px-3 text-sm"
          aria-label="Phóng to mô hình" onClick={() => setZoom(value => Math.min(1.8, value + 0.1))}
        >+</button>
        <span className="text-xs text-muted-foreground">
          Kéo để xoay · cuộn hoặc dùng nút để thu phóng
        </span>
      </div>
    </div>
  );
}
