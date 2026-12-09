const DEG = Math.PI / 180;

export const DEFAULT_FOV = 70 * DEG;
export const MIN_FOV = 12 * DEG;
export const MAX_FOV = 140 * DEG;
export const DRAG_SENSITIVITY = 0.0045;
export const AUTO_ROTATE_STEP = 0.0025;
export const KEY_STEP = 0.09;

export class ViewerState {
  constructor() {
    this.yaw = 0;
    this.pitch = 0;
    this.fov = DEFAULT_FOV;
    this.autoRotate = false;
    this.dirty = true;
  }

  dragBy(dx, dy) {
    this.yaw += dx * DRAG_SENSITIVITY;
    this.pitch = clamp(this.pitch + dy * DRAG_SENSITIVITY, -Math.PI / 2, Math.PI / 2);
    this.dirty = true;
  }

  zoom(steps) {
    this.fov = clamp(this.fov * Math.pow(0.9, steps), MIN_FOV, MAX_FOV);
    this.dirty = true;
  }

  zoomByRatio(ratio) {
    if (!Number.isFinite(ratio) || ratio <= 0) return;
    this.fov = clamp(this.fov * ratio, MIN_FOV, MAX_FOV);
    this.dirty = true;
  }

  rotateBy(dYaw, dPitch) {
    this.yaw += dYaw;
    this.pitch = clamp(this.pitch + dPitch, -Math.PI / 2, Math.PI / 2);
    this.dirty = true;
  }

  toggleAutoRotate() {
    this.autoRotate = !this.autoRotate;
    this.dirty = true;
  }

  reset() {
    this.yaw = 0;
    this.pitch = 0;
    this.fov = DEFAULT_FOV;
    this.autoRotate = false;
    this.dirty = true;
  }
}

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}
