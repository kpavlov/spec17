// Small, safe markdown subset for spec files: everything is HTML-escaped first, then a fixed set of patterns is turned back into tags.
// Requirement IDs (ABC-12) become <a data-id> so the viewer can open their trace.
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// (WEB-81) the ID shapes and the look-alikes of core/resources/spec_format.toml
export const ID = String.raw`\b(?:[A-Z][A-Z0-9]{1,9}(?:-[A-Z][A-Z0-9]{1,9}){0,2}-|[A-Z][A-Z0-9]{1,9}(?:_[A-Z][A-Z0-9]{1,9}){0,2}_)\d{1,5}(?:\.\d{1,4})*\b`;
export const NOT_ID = /^(?:UTF-\d{1,2}|UCS-\d|ISO-\d{3,5}|IEC-\d{3,5}|SHA-\d{1,3}|RFC-\d{3,4}|TLS-1\.\d|SSL-\d(?:\.\d)?|HTTP-[123](?:\.\d)?|CVE-\d{4}|CWE-\d{1,4}|PEP-\d{1,4}|JSR-\d{2,3}|JEP-\d{3}|ECMA-\d{3}|IEEE-\d{3,4}|COVID-19)$/;
const TAG_OR_ID = new RegExp(String.raw`(<a\b[^>]*>.*?<\/a>|<[^>]+>)|(${ID})`, "g");

/** One line of markdown as HTML: code spans, bold, italic, strike, links and requirement-ID links. */
export function inline(s: string): string {
  const codes: string[] = [];
  let t = esc(s).replace(/(`+)\s?(.+?)\s?\1(?!`)/g, (_, __, c) => `\u0000${codes.push(c) - 1}\u0000`); // code spans: no further formatting
  t = t
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/~~(.+?)~~/g, "<s>$1</s>")
    .replace(/(^|[^*\w])\*([^*\s][^*]*?)\*(?!\w)/g, "$1<em>$2</em>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>');
  // IDs (the core's shape) outside tags and links: not inside an address, and no link inside a link
  t = t.replace(TAG_OR_ID, (m, tag, id) => (tag || NOT_ID.test(id) ? m : `<a class="id" href="/requirements/${id}" data-id="${id}">${id}</a>`));
  // RFC 2119 level, swapped for a LevelPill by levelPills.ts; skips tags so hrefs stay intact
  t = t.replace(/(<[^>]+>)|\b(MUST|SHALL|SHOULD|MAY)\b/g, (m, tag, w) => (tag ? m : `<span class="rfc" data-level="${w}">${w}</span>`));
  return t.replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${codes[+i]}</code>`);
}

const cells = (row: string) => row.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());

export function render(md: string): string {
  const ls = md.split("\n");
  const out: string[] = [];
  let i = 0;
  while (i < ls.length) {
    const l = ls[i];
    if (/^```/.test(l)) {
      const code: string[] = [];
      for (i++; i < ls.length && !/^```/.test(ls[i]); i++) code.push(ls[i]);
      i++;
      out.push(`<pre><code>${esc(code.join("\n"))}</code></pre>`);
    } else if (/^#{1,6}\s/.test(l)) {
      const n = l.match(/^#+/)![0].length;
      out.push(`<h${n}>${inline(l.replace(/^#+\s*/, ""))}</h${n}>`);
      i++;
    } else if (/^\s*[-*]\s/.test(l)) {
      const items: string[] = [];
      for (; i < ls.length && (/^\s*[-*]\s/.test(ls[i]) || (/^\s+\S/.test(ls[i]) && items.length)); i++) {
        if (/^\s*[-*]\s/.test(ls[i])) items.push(ls[i].replace(/^\s*[-*]\s/, ""));
        else items[items.length - 1] += " " + ls[i].trim(); // wrapped bullet
      }
      out.push(`<ul>${items.map((x) => `<li>${inline(x)}</li>`).join("")}</ul>`);
    } else if (/^\|.*\|\s*$/.test(l) && /^\|?[\s:|-]+\|[\s:|-]*$/.test(ls[i + 1] ?? "")) {
      const head = cells(l);
      const body: string[][] = [];
      for (i += 2; i < ls.length && /^\|.*\|\s*$/.test(ls[i]); i++) body.push(cells(ls[i]));
      out.push(`<table><thead><tr>${head.map((c) => `<th>${inline(c)}</th>`).join("")}</tr></thead><tbody>${body.map((r) => `<tr>${r.map((c) => `<td>${inline(c)}</td>`).join("")}</tr>`).join("")}</tbody></table>`);
    } else if (!l.trim()) {
      i++;
    } else {
      const p: string[] = [];
      for (; i < ls.length && ls[i].trim() && !/^(#{1,6}\s|```|\s*[-*]\s)/.test(ls[i]); i++) p.push(ls[i].trim());
      out.push(`<p>${inline(p.join(" "))}</p>`);
    }
  }
  return out.join("\n");
}
