import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

export interface SimulationSceneHandle {
  focusTarget: (position: [number, number, number]) => void;
  zoomIn: () => void;
  zoomOut: () => void;
  resetView: () => void;
  dispose: () => void;
}

export function createSimulationScene(
  host: HTMLElement,
  modelUrl: string | null,
  onError: (message: string) => void,
): SimulationSceneHandle | null {
  let renderer: THREE.WebGLRenderer;
  try {
    renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  } catch {
    onError("Trình duyệt hoặc thiết bị hiện không hỗ trợ WebGL.");
    return null;
  }
  let disposed = false;
  let frame = 0;
  const scene = new THREE.Scene();
  scene.background = new THREE.Color("#f1f5f9");
  const camera = new THREE.PerspectiveCamera(40, 1, 0.1, 1000);
  camera.position.set(4, 3, 5);
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setSize(host.clientWidth || 640, host.clientHeight || 320);
  host.appendChild(renderer.domElement);
  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.target.set(0, 0.8, 0);
  scene.add(new THREE.HemisphereLight(0xffffff, 0x64748b, 2));
  const key = new THREE.DirectionalLight(0xffffff, 2.4);
  key.position.set(4, 8, 5);
  scene.add(key);
  const initialPosition = camera.position.clone();
  const initialTarget = controls.target.clone();
  const resizeObserver = new ResizeObserver(() => {
    if (disposed) return;
    const width = Math.max(host.clientWidth, 1);
    const height = Math.max(host.clientHeight, 1);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    renderer.setSize(width, height);
  });
  resizeObserver.observe(host);
  const material = (color: number, roughness = 0.5) =>
    new THREE.MeshStandardMaterial({ color, roughness, metalness: 0.12 });
  const addBox = (name: string, size: [number, number, number], position: [number, number, number], color: number) => {
    const mesh = new THREE.Mesh(new THREE.BoxGeometry(...size), material(color));
    mesh.name = name;
    mesh.position.set(...position);
    sample.add(mesh);
    return mesh;
  };
  const sample = new THREE.Group();
  addBox("Thân máy xét nghiệm", [2.8, 1.5, 1.7], [0, 0.85, 0], 0xe2e8f0);
  addBox("Khay mẫu", [1.35, 0.18, 0.8], [0.25, 0.3, 1.15], 0x0f4c81);
  addBox("Màn hình", [0.95, 0.72, 0.12], [0.72, 1.45, 0.9], 0x38bdf8);
  addBox("Đế", [3.1, 0.18, 1.9], [0, 0.08, 0], 0x94a3b8);
  scene.add(sample);
  let model: THREE.Object3D | null = null;
  let modelRadius = 3;
  const positionCameraForRadius = (radius: number) => {
    controls.target.set(0, 0, 0);
    camera.position.set(radius * 1.7, radius * 1.15, radius * 1.7);
    camera.near = Math.max(radius / 100, 0.01);
    camera.far = Math.max(radius * 100, 100);
    camera.updateProjectionMatrix();
    controls.update();
  };
  const fitCamera = (object: THREE.Object3D) => {
    const bounds = new THREE.Box3().setFromObject(object);
    const center = bounds.getCenter(new THREE.Vector3());
    object.position.sub(center);
    const size = bounds.getSize(new THREE.Vector3());
    modelRadius = Math.max(size.x, size.y, size.z, 1);
    positionCameraForRadius(modelRadius);
  };
  if (modelUrl) {
    new GLTFLoader().load(modelUrl, gltf => {
      if (disposed) {
        disposeObject(gltf.scene);
        return;
      }
      scene.remove(sample);
      disposeObject(sample);
      model = gltf.scene;
      scene.add(model);
      fitCamera(model);
    }, undefined, () => {
      if (!disposed) onError("Không tải được mô hình 3D. Hãy kiểm tra tệp và quyền truy cập.");
    });
  }
  const animate = () => {
    if (disposed) return;
    frame = requestAnimationFrame(animate);
    controls.update();
    renderer.render(scene, camera);
  };
  animate();
  const zoomBy = (factor: number) => {
    const offset = camera.position.clone().sub(controls.target);
    const nextLength = Math.max(0.5, Math.min(modelRadius * 12, offset.length() * factor));
    offset.setLength(nextLength);
    camera.position.copy(controls.target).add(offset);
    controls.update();
  };
  return {
    focusTarget: position => {
      controls.target.set(...position);
      controls.update();
    },
    zoomIn: () => zoomBy(0.85),
    zoomOut: () => zoomBy(1.18),
    resetView: () => {
      if (model) {
        positionCameraForRadius(modelRadius);
      } else {
        camera.position.copy(initialPosition);
        controls.target.copy(initialTarget);
        controls.update();
      }
    },
    dispose: () => {
      if (disposed) return;
      disposed = true;
      cancelAnimationFrame(frame);
      resizeObserver.disconnect();
      controls.dispose();
      disposeObject(scene);
      renderer.dispose();
      renderer.forceContextLoss();
      renderer.domElement.remove();
    },
  };
}

function disposeObject(root: THREE.Object3D) {
  root.traverse(object => {
    if (!(object instanceof THREE.Mesh)) return;
    object.geometry.dispose();
    const materials = Array.isArray(object.material) ? object.material : [object.material];
    for (const material of materials) {
      for (const value of Object.values(material)) {
        if (value instanceof THREE.Texture) value.dispose();
      }
      material.dispose();
    }
  });
}
