export interface LaunchParams { ruleset: string | null; room: string | null; contentPacks: string[]; seed: number | null; }
export declare function parseLaunchQuery(query: string): LaunchParams;
export interface AssetEntry { path: string; bytes: number; digest: string; }
export declare class AssetManager {
  constructor(entries?: AssetEntry[]);
  add(entry: AssetEntry): void;
  require(paths: string[]): true;
  applyPatch(entries: AssetEntry[]): void;
  totalBytes(): number;
  manifest(): AssetEntry[];
}
