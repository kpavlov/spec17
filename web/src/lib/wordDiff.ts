// (WEB-76) a word-level diff of two requirement texts: the longest common subsequence of words and punctuation
export type Part = { k: "" | "del" | "ins"; t: string };
const words = (s: string) => s.match(/\s*(?:[\p{L}\p{N}_]+|\S)/gu) ?? [];

export function wordDiff(before: string, after: string): Part[] {
  const a = words(before), b = words(after), out: Part[] = [];
  const push = (k: Part["k"], t: string) => { const last = out.at(-1); if (last?.k === k) last.t += t; else out.push({ k, t }); };
  // ponytail: O(n·m) table; past 4M cells the whole text shows as replaced. Myers if requirements ever get that long
  if (a.length * b.length > 4e6) return [{ k: "del", t: before }, { k: "ins", t: after }];
  // len[i][j]: common words of a from i and b from j
  const len = Array.from({ length: a.length + 1 }, () => new Uint32Array(b.length + 1));
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) len[i][j] = a[i].trim() === b[j].trim() ? len[i + 1][j + 1] + 1 : Math.max(len[i + 1][j], len[i][j + 1]);
  let i = 0, j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i].trim() === b[j].trim()) { push("", b[j]); i++; j++; }
    else if (i < a.length && (j === b.length || len[i + 1][j] >= len[i][j + 1])) push("del", a[i++]);
    else push("ins", b[j++]);
  }
  return out;
}
