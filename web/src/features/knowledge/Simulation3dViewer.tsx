import { useEffect, useRef, useState } from "react";
import { knowledgeApi } from "./api";
import type { SimulationHotspot } from "./types";
import { isSafeMediaUrl } from "./utils";
import type { SimulationSceneHandle } from "./simulation3dScene";

interface Props {
  source: string;
  type: string;
  glbFileId?: string | null;
  hotspots?: SimulationHotspot[];
}

function isModelUrl(url: string): boolean {
  if (!isSafeMediaUrl(url)) return false;
  const path = new URL(url).pathname.toLowerCase();
  return path.endsWith(".glb") || path.endsWith(".gltf");
}

export function Simulation3dViewer({ source, type, glbFileId, hotspots = [] }: Props) {
  const host = useRef<HTMLDivElement | null>(null);
  const scene = useRef<SimulationSceneHandle | null>(null);
  const [modelUrl, setModelUrl] = useState<string | null>(null);
  const [loading, setLoading] = useState(Boolean(glbFileId));
  const [error, setError] = useState("");
  const [selected, setSelected] = useState<SimulationHotspot | null>(null);

  useEffect(() => {
    let active = true;
    setError("");
    if (!glbFileId) {
      setModelUrl(isModelUrl(source) ? source : null);
      setLoading(false);
      return () => { active = false; };
    }
    setLoading(true);
    void knowledgeApi.fileUrl(glbFileId).then(url => {
      if (!active) return;
      if (!isSafeMediaUrl(url)) {
        setError("Đường dẫn mô hình không an toàn hoặc không phải tệp GLB/GLTF.");
        setModelUrl(null);
      } else {
        setModelUrl(url);
      }
    }).catch(() => {
      if (active) setError("Không lấy được đường dẫn tải mô hình 3D.");
    }).finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [glbFileId, source]);

  useEffect(() => {
    setSelected(null);
  }, [glbFileId, source, hotspots]);

  const isVideo = type === "video" && isSafeMediaUrl(source);

  useEffect(() => {
    if (isVideo || loading) return;
    let active = true;
    void import("./simulation3dScene").then(({ createSimulationScene }) => {
      if (!active || !host.current) return;
      scene.current = createSimulationScene(host.current, modelUrl, setError);
    }).catch(() => {
      if (active) setError("Không thể khởi tạo trình xem WebGL.");
    });
    return () => {
      active = false;
      scene.current?.dispose();
      scene.current = null;
    };
  }, [modelUrl, loading, isVideo]);

  if (isVideo) {
    return <video className="mt-3 aspect-video w-full rounded-lg bg-black" controls preload="metadata" src={source} />;
  }

  return (
    <section className="mt-3 space-y-3" aria-label="Mô phỏng 3D tương tác">
      {loading && <p role="status">Đang tải mô hình 3D…</p>}
      {error && <p role="alert" className="rounded-md border border-amber-300 bg-amber-50 p-3 text-sm text-amber-900">{error}</p>}
      <div ref={host} className="h-64 w-full overflow-hidden rounded-lg border border-border bg-slate-100 sm:h-80"
        aria-label="Mô hình 3D. Kéo để xoay, cuộn để thu phóng." />
      <div className="flex flex-wrap items-center gap-2" aria-label="Điều khiển mô hình 3D">
        <button type="button" className="h-9 rounded-md border border-border px-3 text-sm" aria-label="Thu nhỏ" onClick={() => scene.current?.zoomOut()}>Thu nhỏ</button>
        <button type="button" className="h-9 rounded-md border border-border px-3 text-sm" aria-label="Phóng to" onClick={() => scene.current?.zoomIn()}>Phóng to</button>
        <button type="button" className="h-9 rounded-md border border-border px-3 text-sm" aria-label="Đặt lại góc nhìn" onClick={() => { setSelected(null); scene.current?.resetView(); }}>Đặt lại góc nhìn</button>
      </div>
      {hotspots.length > 0 && <div className="space-y-2">
        <h3 className="text-sm font-semibold">Điểm chú thích (Hotspots)</h3>
        <ul className="flex flex-wrap gap-2">{hotspots.map(hotspot => (
          <li key={hotspot.id}><button type="button" className="rounded-md border border-border px-3 py-2 text-sm hover:border-primary focus-visible:outline focus-visible:outline-2 focus-visible:outline-primary"
            aria-pressed={selected?.id === hotspot.id}
            onClick={() => { setSelected(hotspot); scene.current?.focusTarget(hotspot.position); }}
          >{hotspot.label}</button></li>
        ))}</ul>
        {selected && <p className="rounded-md bg-secondary p-3 text-sm" role="status">{selected.description}</p>}
      </div>}
    </section>
  );
}
