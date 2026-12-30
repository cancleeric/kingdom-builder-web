export function parseLaunchQuery(query) {
  const params = { ruleset: null, room: null, contentPacks: [], seed: null };
  const seen = new Set();
  for (const pair of String(query || '').replace(/^\?/, '').split('&').filter(Boolean)) {
    const at = pair.indexOf('=');
    const key = at < 0 ? pair : pair.slice(0, at);
    const value = decodeURIComponent((at < 0 ? '' : pair.slice(at + 1)).replace(/\+/g, ' '));
    if (!value) throw new Error(`empty launch value: ${key}`);
    if (/[\u0000-\u001f\u007f]/.test(value)) throw new Error(`control character in ${key}`);
    if (key !== 'pack') {
      if (seen.has(key)) throw new Error(`duplicate launch key: ${key}`);
      seen.add(key);
    }
    if (key === 'ruleset') params.ruleset = value;
    else if (key === 'room') params.room = value;
    else if (key === 'pack') params.contentPacks.push(value);
    else if (key === 'seed') {
      if (!/^\d+$/.test(value)) throw new Error(`bad seed: ${value}`);
      params.seed = Number(value);
    } else throw new Error(`unknown launch key: ${key}`);
  }
  return params;
}
function checkPath(path) {
  if (!path) throw new Error('asset path is empty');
  if (path.startsWith('/') || path.includes('\\') || path.split('/').some(s => !s || s === '..')) {
    throw new Error(`unsafe asset path: ${path}`);
  }
}
export class AssetManager {
  constructor(entries = []) {
    this.entries = new Map();
    for (const entry of entries) this.add(entry);
  }
  add(entry) {
    checkPath(entry.path);
    if (!entry.digest) throw new Error(`empty digest: ${entry.path}`);
    if (this.entries.has(entry.path)) throw new Error(`duplicate asset: ${entry.path}`);
    this.entries.set(entry.path, { ...entry });
  }
  require(paths) {
    for (const path of paths) {
      checkPath(path);
      if (!this.entries.has(path)) throw new Error(`missing asset: ${path}`);
    }
    return true;
  }
  applyPatch(entries) {
    for (const entry of entries) {
      checkPath(entry.path);
      if (!entry.digest) throw new Error(`empty digest: ${entry.path}`);
      this.entries.set(entry.path, { ...entry });
    }
  }
  totalBytes() {
    return [...this.entries.values()].reduce((sum, e) => sum + (e.bytes || 0), 0);
  }
  manifest() {
    return [...this.entries.values()].sort((a, b) => a.path.localeCompare(b.path));
  }
}
