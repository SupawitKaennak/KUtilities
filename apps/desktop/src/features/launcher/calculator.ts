/** Evaluate arithmetic without executing user-supplied code. */
export function calculate(input: string): number | null {
  if (!input.trim() || input.length > 200 || !/^[\d.()+\-*/\s]+$/.test(input)) return null;
  let i = 0;
  const whitespace = () => { while (i < input.length && /\s/.test(input[i])) i++; };
  const primary = (): number => {
    whitespace();
    if (input[i] === "+" || input[i] === "-") { const sign = input[i++] === "-" ? -1 : 1; return sign * primary(); }
    if (input[i] === "(") { i++; const value = expression(); whitespace(); if (input[i++] !== ")") throw new Error("parenthesis"); return value; }
    const match = input.slice(i).match(/^(?:\d+\.?\d*|\.\d+)/);
    if (!match) throw new Error("number");
    i += match[0].length; return Number(match[0]);
  };
  const term = (): number => { let value = primary(); while (true) { whitespace(); const op = input[i]; if (op !== "*" && op !== "/") return value; i++; const right = primary(); value = op === "*" ? value * right : value / right; } };
  const expression = (): number => { let value = term(); while (true) { whitespace(); const op = input[i]; if (op !== "+" && op !== "-") return value; i++; const right = term(); value = op === "+" ? value + right : value - right; } };
  try { const result = expression(); whitespace(); return i === input.length && Number.isFinite(result) ? result : null; } catch { return null; }
}
