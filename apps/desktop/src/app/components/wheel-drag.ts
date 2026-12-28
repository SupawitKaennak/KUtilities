type CaptureTarget = Pick<HTMLElement, "setPointerCapture" | "hasPointerCapture" | "releasePointerCapture">;
type WheelPointer = {
  pointerId: number;
  button: number;
  buttons: number;
  clientX: number;
  clientY: number;
  currentTarget: CaptureTarget;
};

type WheelDragOptions = {
  canDrag: () => boolean;
  hideTooltip: () => void;
  startDragging: () => Promise<void>;
  onError: (error: unknown) => void;
  onToggle: () => void;
};

/** Track the pointer even when a fast movement leaves the centre button. */
export function createWheelDrag(options: WheelDragOptions) {
  let gesture: { id: number; x: number; y: number; dragged: boolean } | null = null;
  return {
    pointerDown(event: WheelPointer) {
      if (event.button !== 0 || !options.canDrag()) return;
      gesture = { id: event.pointerId, x: event.clientX, y: event.clientY, dragged: false };
      options.hideTooltip();
      try { event.currentTarget.setPointerCapture(event.pointerId); } catch { /* Pointer may no longer be active. */ }
    },
    pointerMove(event: WheelPointer) {
      if (!gesture || gesture.id !== event.pointerId || gesture.dragged || !(event.buttons & 1)
        || Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y) < 5) return;
      gesture.dragged = true;
      // Give native Windows dragging control of the pointer.
      try {
        if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
      } catch { /* The browser may already have released it. */ }
      void options.startDragging().catch(options.onError);
    },
    pointerCancel(event: WheelPointer) {
      if (gesture?.id === event.pointerId && !gesture.dragged) gesture = null;
    },
    click(detail: number) {
      const wasDrag = gesture?.dragged && detail !== 0;
      gesture = null;
      if (!wasDrag) options.onToggle();
    },
  };
}
