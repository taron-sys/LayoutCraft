// The fonts the vector PDF embeds. `fonts/manifest.json` (next to this file) lists open-licence TrueType files and the font families they stand in for:
//   { "fonts": [ { "name": "LiberationSans", "aliases": ["arial", "helvetica", "liberation sans"],
//                  "files": { "regular": "LiberationSans-Regular.ttf", "bold": "LiberationSans-Bold.ttf", "italic": "...", "boldItalic": "..." } } ] }
// A drawing that uses a listed family gets a subset of that file embedded; every other family (and every drawing when no font file is there) keeps the 14
// standard PDF fonts. This file only fetches the manifest and the files the drawing's families ask for; the Rust core reads them (a file that is not TrueType, or
// whose licence bits forbid embedding, is skipped there without an error) and writes the subsets (engine.setPdfFonts, engine.exportPdf).

const familiesOf = (css) => String(css || '').split(',').map((f) => f.trim().replace(/^["']|["']$/g, '').toLowerCase()).filter(Boolean);

/** The font families named in some SVG texts (lower case, each CSS list split at the commas). */
export function familiesInSvg(texts) {
  const out = new Set();
  for (const text of texts) for (const m of text.matchAll(/font-family="([^"]*)"/g)) for (const f of familiesOf(m[1].replace(/&quot;/g, '"'))) out.add(f);
  return out;
}

/**
 * Fetch the manifest and the files of the listed fonts that `families` asks for. Returns `{ manifest, files: Map(file name -> bytes) }` for engine.setPdfFonts,
 * or null when there is nothing to embed. `fetchBytes(url)` and `fetchJson(url)` can be given for tests (default: fetch next to this module).
 */
export async function loadPdfFonts(families, { base = new URL('./fonts/', import.meta.url).href, fetchJson = null, fetchBytes = null } = {}) {
  const getJson = fetchJson || (async (url) => { const r = await fetch(url); if (!r.ok) throw new Error(String(r.status)); return r.json(); });
  const getBytes = fetchBytes || (async (url) => { const r = await fetch(url); if (!r.ok) throw new Error(String(r.status)); return new Uint8Array(await r.arrayBuffer()); });
  let manifest;
  try { manifest = await getJson(base + 'manifest.json'); } catch { return null; }
  const files = new Map();
  const wanted = [];
  for (const entry of manifest?.fonts || []) {
    const aliases = (entry.aliases || []).map((a) => String(a).toLowerCase());
    if (!aliases.some((a) => families.has(a))) continue;
    wanted.push(entry);
    for (const file of Object.values(entry.files || {})) {
      try { files.set(file, await getBytes(base + file)); } catch { /* skipped: missing */ }
    }
  }
  if (!files.size) return null;
  return { manifest: { fonts: wanted }, files };
}