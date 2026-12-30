export function physicalKeyId(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return `key-${code.slice(3)}`;
  if (/^Digit[0-9]$/.test(code)) return `digit-${code.slice(5)}`;
  if (/^F([1-9]|1[0-2])$/.test(code)) return code.toLowerCase();
  if (/^Numpad[0-9]$/.test(code)) return `num${code.slice(6)}`;
  const map: Record<string,string> = {
    Escape:"escape", PrintScreen:"print", ScrollLock:"scroll", Pause:"pause", Backquote:"grave", Minus:"minus", Equal:"equals", Backspace:"backspace", Tab:"tab", BracketLeft:"bracket-left", BracketRight:"bracket-right", Backslash:"backslash", CapsLock:"caps", Semicolon:"semicolon", Quote:"quote", Enter:"enter", ShiftLeft:"shift-left", ShiftRight:"shift-right", ControlLeft:"ctrl-left", ControlRight:"ctrl-right", MetaLeft:"win-left", MetaRight:"win-right", AltLeft:"alt-left", AltRight:"alt-right", ContextMenu:"menu", Space:"space", Insert:"insert", Home:"home", PageUp:"pageup", Delete:"delete", End:"end", PageDown:"pagedown", ArrowUp:"up", ArrowDown:"down", ArrowLeft:"left", ArrowRight:"right", NumLock:"num-lock", NumpadDivide:"num-divide", NumpadMultiply:"num-multiply", NumpadSubtract:"num-subtract", NumpadAdd:"num-add", NumpadEnter:"num-enter", NumpadDecimal:"num-decimal", Comma:"comma", Period:"period", Slash:"slash"
  };
  return map[code] ?? null;
}
export function mouseButtonName(button: number): string | null {
  return ["left", "middle", "right", "back", "forward"][button] ?? null;
}
