import test from "node:test";
import assert from "node:assert/strict";
import { createWheelDrag } from "../src/app/components/wheel-drag.ts";

function setup() {
  const calls = [];
  let captured = false;
  const target = {
    setPointerCapture(id) { captured = true; calls.push(["capture", id]); },
    hasPointerCapture() { return captured; },
    releasePointerCapture(id) { captured = false; calls.push(["release", id]); },
  };
  const drag = createWheelDrag({
    canDrag: () => true,
    hideTooltip: () => calls.push(["hide-tooltip"]),
    startDragging: async () => { calls.push(["drag"]); },
    onError: error => calls.push(["error", error]),
    onToggle: () => calls.push(["toggle"]),
  });
  const event = (overrides = {}) => ({ pointerId: 7, button: 0, buttons: 1, clientX: 10, clientY: 10, currentTarget: target, ...overrides });
  return { drag, calls, event };
}

test("a fast movement outside the centre remains captured and starts one native drag", () => {
  const { drag, calls, event } = setup();
  drag.pointerDown(event());
  drag.pointerMove(event({ clientX: 100, clientY: 90 }));
  drag.pointerMove(event({ clientX: 150, clientY: 140 }));
  drag.pointerCancel(event());
  drag.click(1);
  assert.deepEqual(calls, [["hide-tooltip"], ["capture", 7], ["release", 7], ["drag"]]);
});

test("clicks and keyboard activation still toggle, including after a drag", () => {
  const { drag, calls, event } = setup();
  drag.pointerDown(event());
  drag.pointerMove(event({ clientX: 12 }));
  drag.click(1);
  drag.pointerDown(event());
  drag.pointerMove(event({ clientX: 25 }));
  drag.click(0);
  assert.equal(calls.filter(([name]) => name === "toggle").length, 2);
  drag.pointerDown(event());
  drag.click(1);
  assert.equal(calls.filter(([name]) => name === "toggle").length, 3);
});

test("ignores other pointers, released buttons, non-primary presses and cancelled clicks", () => {
  const { drag, calls, event } = setup();
  drag.pointerDown(event({ button: 2, buttons: 2 }));
  drag.pointerMove(event({ clientX: 100 }));
  drag.pointerDown(event());
  drag.pointerMove(event({ pointerId: 8, clientX: 100 }));
  drag.pointerMove(event({ buttons: 0, clientX: 100 }));
  drag.pointerCancel(event());
  drag.pointerMove(event({ clientX: 100 }));
  assert.equal(calls.filter(([name]) => name === "drag").length, 0);
});
