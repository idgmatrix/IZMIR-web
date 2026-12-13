export type KeyHandler = (code: string, pressed: boolean) => void;

const GAMEPAD_KEYS = [
  "ArrowUp",
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
  "ControlLeft",
  "AltLeft",
  "Escape",
  "GamepadStart",
] as const;

export type GamepadMappedKey = (typeof GAMEPAD_KEYS)[number];

export class GamepadPoller {
  private prev = new Map<GamepadMappedKey, boolean>();
  private prevAnalogX = 0;
  private prevAnalogY = 0;
  private connected = false;

  isConnected(): boolean {
    return this.connected;
  }

  poll(
    onKey: KeyHandler,
    onAnalog?: (x: number, y: number) => void,
    analogMovement = false
  ): boolean {
    const pads = navigator.getGamepads?.() ?? [];
    let activePad: Gamepad | null = null;
    for (const p of pads) {
      if (p && p.connected) {
        activePad = p;
        break;
      }
    }

    this.connected = activePad !== null;

    const next = new Map<GamepadMappedKey, boolean>();
    for (const k of GAMEPAD_KEYS) {
      next.set(k, false);
    }

    let outAx = 0;
    let outAy = 0;

    if (activePad) {
      const deadzone = 0.22;
      const axX = activePad.axes[0] ?? 0;
      const axY = activePad.axes[1] ?? 0;
      const rescale = (v: number) =>
        Math.abs(v) < deadzone ? 0 : Math.sign(v) * Math.min(1, (Math.abs(v) - deadzone) / (1 - deadzone));
      outAx = rescale(axX);
      outAy = rescale(axY);
      const btn = (idx: number) => Boolean(activePad!.buttons[idx]?.pressed);

      const useDigitalAxes = !analogMovement || !onAnalog;
      next.set("ArrowLeft", (useDigitalAxes && axX < -0.3) || btn(14));
      next.set("ArrowRight", (useDigitalAxes && axX > 0.3) || btn(15));
      next.set("ArrowUp", (useDigitalAxes && axY < -0.3) || btn(12));
      next.set("ArrowDown", (useDigitalAxes && axY > 0.3) || btn(13));
      next.set("ControlLeft", btn(0) || btn(2) || btn(7));
      next.set("AltLeft", btn(1) || btn(3) || btn(4) || btn(5));
      next.set("GamepadStart", btn(9));
      next.set("Escape", btn(8));
    }

    if (onAnalog && (Math.abs(outAx - this.prevAnalogX) > 0.01 || Math.abs(outAy - this.prevAnalogY) > 0.01)) {
      this.prevAnalogX = outAx;
      this.prevAnalogY = outAy;
      onAnalog(outAx, outAy);
    }

    for (const key of GAMEPAD_KEYS) {
      const nowPressed = next.get(key) ?? false;
      const wasPressed = this.prev.get(key) ?? false;
      if (nowPressed !== wasPressed) {
        this.prev.set(key, nowPressed);
        onKey(key, nowPressed);
      }
    }

    return this.connected;
  }
}

export function bindTouchPad(container: HTMLElement, onKey: KeyHandler): () => void {
  const activePointers = new Map<number, { key: string; el: HTMLElement }>();
  const keyCounts = new Map<string, number>();

  const pressKey = (key: string) => {
    const count = keyCounts.get(key) ?? 0;
    keyCounts.set(key, count + 1);
    if (count === 0) {
      onKey(key, true);
    }
  };

  const releaseKey = (key: string) => {
    const count = keyCounts.get(key) ?? 0;
    if (count <= 1) {
      keyCounts.delete(key);
      if (count === 1) {
        onKey(key, false);
      }
    } else {
      keyCounts.set(key, count - 1);
    }
  };

  const releasePointer = (pointerId: number) => {
    const entry = activePointers.get(pointerId);
    if (!entry) return;
    activePointers.delete(pointerId);
    entry.el.classList.remove("pressed");
    releaseKey(entry.key);
  };

  const onPointerDown = (e: PointerEvent) => {
    const target = (e.target as HTMLElement | null)?.closest<HTMLElement>("[data-key]");
    if (!target || !container.contains(target)) return;
    const key = target.dataset.key;
    if (!key) return;
    e.preventDefault();
    try {
      target.setPointerCapture(e.pointerId);
    } catch {
      // Ignore if pointer capture is unsupported in simulated environments.
    }
    if (activePointers.has(e.pointerId)) {
      releasePointer(e.pointerId);
    }
    activePointers.set(e.pointerId, { key, el: target });
    target.classList.add("pressed");
    pressKey(key);
  };

  const onPointerUp = (e: PointerEvent) => {
    if (activePointers.has(e.pointerId)) {
      e.preventDefault();
      releasePointer(e.pointerId);
    }
  };

  container.addEventListener("pointerdown", onPointerDown);
  container.addEventListener("pointerup", onPointerUp);
  container.addEventListener("pointercancel", onPointerUp);
  container.addEventListener("lostpointercapture", onPointerUp);

  return () => {
    container.removeEventListener("pointerdown", onPointerDown);
    container.removeEventListener("pointerup", onPointerUp);
    container.removeEventListener("pointercancel", onPointerUp);
    container.removeEventListener("lostpointercapture", onPointerUp);
    for (const id of [...activePointers.keys()]) {
      releasePointer(id);
    }
  };
}
