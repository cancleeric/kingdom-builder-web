export const PLATFORM_PORT_VERSION = '1.0.0';

const parseOrNull = text => { try { return JSON.parse(text); } catch { return null; } };
const isOk = status => status === 200 || status === 201;
const backoffMs = attempts => Math.min(300000, 5000 * 2 ** Math.min(attempts, 6));

function flight() {
  let current = null;
  return {
    get busy() { return !!current; },
    get current() { return current; },
    reset() { current = null; },
    run(fn) {
      if (current) return current;
      const mine = (async () => fn())();
      current = mine;
      const clear = () => { if (current === mine) current = null; };
      mine.then(clear, clear);
      return mine;
    },
  };
}

export function createPlatformPort(options = {}) {
  const gameId = options.gameId;
  if (!gameId) throw new TypeError('createPlatformPort: gameId required');
  const apiBase = options.apiBase ?? '';
  const fetchImpl = options.fetchImpl ?? ((...args) => fetch(...args));
  const storage = options.storage ?? {
    getItem: key => { try { return localStorage.getItem(key); } catch { return null; } },
    setItem: (key, value) => { try { localStorage.setItem(key, value); } catch {} },
  };
  const now = options.now ?? (() => Date.now());
  const setTimer = options.setTimeout ?? ((fn, ms) => setTimeout(fn, ms));
  const clearTimer = options.clearTimeout ?? (id => clearTimeout(id));
  const onChange = options.onChange ?? (() => {});
  const recordQueueKey = options.recordQueueKey ?? `${gameId}-upload-queue`;
  const syncKey = options.syncKey ?? null;

  function persisted(key, valid, empty) {
    let state = null;
    const load = () => {
      if (!state) {
        const raw = parseOrNull(storage.getItem(key) || 'null');
        state = valid(raw) ? raw : empty();
      }
      return state;
    };
    return [load, () => { if (state) storage.setItem(key, JSON.stringify(state)); }];
  }

  async function apiFetch(path, init = {}, timeoutMs = 0) {
    const ctl = timeoutMs && typeof AbortController !== 'undefined'
      ? new AbortController() : null;
    const timer = ctl ? setTimer(() => ctl.abort(), timeoutMs) : null;
    try {
      const resp = await fetchImpl(apiBase + path,
        ctl ? { ...init, signal: ctl.signal } : init);
      let body = null;
      try { body = JSON.parse(await resp.text()); } catch {}
      return { status: resp.status, body };
    } finally { if (timer) clearTimer(timer); }
  }
  const postJson = (path, body, timeoutMs = 6000) => apiFetch(path,
    { method: 'POST', headers: { 'content-type': 'application/json' }, body },
    timeoutMs);

  function markRetry(entry, err) {
    entry.attempts = (entry.attempts || 0) + 1;
    entry.last_error = String(err?.message || err);
    entry.next_at = now() + backoffMs(entry.attempts);
  }
  function pushUnique(entries, done, key, item) {
    if ([...done, ...entries].some(e => e[key] === item[key])) return false;
    entries.push(item);
    return true;
  }
  const pushDone = (list, item) => {
    list.push(item);
    return list.length > 50 ? list.slice(-50) : list;
  };
  function armTimer(timer, at, fn) {
    if (timer) clearTimer(timer);
    return at ? setTimer(fn, Math.max(1000, at - now())) : null;
  }
  function queueFlusher(flightObj, key, getEntries, sendOne, afterEach, onDone, label) {
    return (force = false) => flightObj.run(async () => {
      const summary = { tried: 0, done: 0, dead: 0, queued: 0 };
      try {
        const tried = new Set();
        for (;;) {
          const at = now();
          const pending = getEntries().filter(e => !e.dead && !tried.has(e[key])
            && (force || !e.next_at || e.next_at <= at));
          if (!pending.length) break;
          for (const entry of pending) {
            tried.add(entry[key]);
            summary.tried++;
            summary[await sendOne(entry)]++;
            afterEach?.();
          }
        }
      } catch (err) {
        console.error(label, err);
        return { tried: 0, done: 0, dead: 0, queued: 0 };
      } finally { onDone?.(); }
      return summary;
    });
  }

  const [loadRecordState, saveRecordState] = persisted(
    recordQueueKey,
    raw => Array.isArray(raw?.entries) && Array.isArray(raw?.done),
    () => ({ entries: [], done: [] }));
  const recordFlight = flight();
  let recordTimer = null;
  let lastFailedRecordId = null;

  function enqueueRecord({ id, digest, payload }) {
    const st = loadRecordState();
    if (!id || typeof payload !== 'string') return false;
    if (!pushUnique(st.entries, st.done, 'id', {
      id, digest: digest || null, payload,
      attempts: 0, next_at: null, last_error: null, dead: false,
      enqueued_at: now(),
    })) return false;
    saveRecordState();
    onChange('records');
    return true;
  }

  function enqueueRecordsFromQueueJson(queueJson) {
    let added = 0;
    try {
      for (const entry of JSON.parse(queueJson || 'null')?.entries || []) {
        if (entry.kind !== 'record' || typeof entry.payload !== 'string') continue;
        const sessionId = parseOrNull(entry.payload)?.session_id;
        if (enqueueRecord({ id: entry.digest || sessionId,
          digest: entry.digest, payload: entry.payload })) added++;
      }
    } catch {}
    return added;
  }

  async function uploadRecordOne(entry) {
    lastFailedRecordId = null;
    onChange('records');
    let result;
    try {
      const { status, body } = await postJson('/api/v1/records', entry.payload, 0);
      if (isOk(status)) {
        if (entry.digest && body?.digest && body.digest !== entry.digest) {
          throw new Error('回執 digest 與佇列不符');
        }
        const st = loadRecordState();
        st.entries = st.entries.filter(e => e.id !== entry.id);
        st.done = pushDone(st.done, { id: entry.id,
          digest: body?.digest || entry.digest || null,
          duplicate: !!body?.duplicate, uploaded_at: now() });
        result = 'done';
      } else if (status === 400) {
        const detail = body?.detail || body?.error || `HTTP ${status}`;
        entry.dead = true;
        entry.last_error = `400 ${detail}`;
        entry.next_at = null;
        result = 'dead';
      } else {
        const detail = body?.detail || body?.error || `HTTP ${status}`;
        throw new Error(detail.startsWith('HTTP ') ? detail : `HTTP ${status} ${detail}`);
      }
    } catch (err) {
      markRetry(entry, err);
      lastFailedRecordId = entry.id;
      result = 'queued';
    }
    saveRecordState();
    onChange('records');
    return result;
  }

  const flushRecords = queueFlusher(recordFlight, 'id',
    () => loadRecordState().entries, uploadRecordOne, null, () => {
      const times = loadRecordState().entries
        .filter(e => !e.dead && e.next_at).map(e => e.next_at);
      recordTimer = armTimer(recordTimer,
        times.length ? Math.min(...times) : null, () => flushRecords());
      onChange('records');
    }, '上傳佇列 flush 失敗');

  function recordStatus(currentId) {
    const st = loadRecordState();
    const done = st.done.find(d => d.id === currentId) || null;
    const entry = st.entries.find(e => e.id === currentId) || null;
    const pending = st.entries.filter(e => !e.dead).length;
    let phase = 'idle';
    if (done) phase = 'done';
    else if (entry?.dead) phase = 'dead';
    else if (entry && lastFailedRecordId === entry.id) phase = 'queued';
    else if (entry) phase = 'uploading';
    else if (pending) phase = 'waiting';
    return { phase, done, entry, pending };
  }

  async function fetchLeaderboard() {
    const { status, body } = await apiFetch(
      `/api/v1/games/${encodeURIComponent(gameId)}/leaderboard`);
    if (!isOk(status)) throw new Error(`HTTP ${status}`);
    const rows = Array.isArray(body)
      ? body : (body?.rows || body?.entries || body?.leaderboard || []);
    if (!Array.isArray(rows)) throw new Error('bad leaderboard shape');
    return rows.map((r, i) => ({
      rank: r.rank ?? i + 1,
      name: r.name ?? r.display_name ?? r.player_name ?? r.player_id ?? '',
      best: r.best ?? r.best_score ?? r.score ?? '',
      games: r.games ?? '',
      wins: r.wins ?? '',
    }));
  }

  const [loadSyncState, persistSyncState] = syncKey ? persisted(
    syncKey,
    raw => !!(raw?.save && raw?.scores),
    () => ({
      save: { pending: null, phase: 'idle', attempts: 0, next_at: null,
        last_error: null, server_updated_at_ms: null,
        synced_updated_at_ms: null, synced_payload: null },
      tombstone_ms: null,
      scores: { entries: [], done: [] },
    })) : [null, null];
  const saveFlight = flight();
  const scoreFlight = flight();
  let saveTimer = null;
  const autosavePath = `/api/v1/games/${encodeURIComponent(gameId)}/saves/autosave`;
  const requireSync = () => {
    if (!syncKey) throw new Error('platform-port: syncKey not configured (unsupported)');
  };
  const touchSync = () => { persistSyncState(); onChange('sync'); };
  function setSavePhase(phase, patch = {}) {
    Object.assign(loadSyncState().save, patch, { phase });
    touchSync();
    return phase;
  }
  const saveUpdatedMs = payload => parseOrNull(payload)?.updated_at_ms ?? null;

  function queueSave(payload) {
    requireSync();
    if (typeof payload !== 'string' || !payload) return;
    const st = loadSyncState();
    const save = st.save;
    const updated = saveUpdatedMs(payload);
    if (st.tombstone_ms && updated !== null && updated <= st.tombstone_ms) return;
    if (st.tombstone_ms && updated !== null) st.tombstone_ms = null;
    if (save.pending === payload || save.synced_payload === payload) return;
    save.pending = payload;
    save.attempts = 0;
    save.next_at = null;
    if (save.phase !== 'conflict'
        || (updated !== null && save.server_updated_at_ms !== null
            && updated > save.server_updated_at_ms)) {
      save.phase = 'queued';
    }
    touchSync();
    flushSave(true);
  }

  function scheduleSaveRetry() {
    const st = loadSyncState();
    saveTimer = armTimer(saveTimer,
      st.save.pending ? st.save.next_at : null, () => flushSave());
  }

  function flushSave(force = false) {
    requireSync();
    if (saveFlight.busy) return saveFlight.current;
    const save = loadSyncState().save;
    if (!save.pending) { onChange('sync'); return Promise.resolve('idle'); }
    if (!force && save.next_at && save.next_at > now()) {
      scheduleSaveRetry();
      return Promise.resolve('queued');
    }
    if (save.phase === 'conflict' && !force) return Promise.resolve('conflict');
    return saveFlight.run(async () => {
      const payload = save.pending;
      save.phase = 'syncing';
      onChange('sync');
      try {
        const { status, body } = await postJson('/api/v1/saves', payload);
        if (isOk(status)) {
          if (save.pending === payload) save.pending = null;
          setSavePhase('synced', { attempts: 0, next_at: null, last_error: null,
            synced_updated_at_ms: saveUpdatedMs(payload),
            synced_payload: payload });
          if (save.pending) { saveFlight.reset(); return flushSave(true); }
          return 'synced';
        }
        if (status === 401) return setSavePhase('signed_out', { last_error: 'not_signed_in' });
        if (status === 409) {
          return setSavePhase('conflict', {
            server_updated_at_ms: body?.server_updated_at_ms ?? null,
            last_error: body?.error || 'save_conflict' });
        }
        if (status === 400) {
          return setSavePhase('dead',
            { last_error: `400 ${body?.detail || body?.error || ''}` });
        }
        throw new Error(`HTTP ${status} ${body?.error || ''}`.trim());
      } catch (err) {
        markRetry(save, err);
        const phase = setSavePhase('queued');
        scheduleSaveRetry();
        return phase;
      }
    });
  }

  async function fetchSave() {
    requireSync();
    const st = loadSyncState();
    const clearSignedOut = () => {
      if (st.save.phase === 'signed_out') st.save.phase = 'idle';
      touchSync();
    };
    try {
      const { status, body } = await apiFetch(autosavePath, {}, 6000);
      if (status === 401) {
        if (st.save.phase !== 'conflict') setSavePhase('signed_out');
        else touchSync();
        return { kind: 'signed_out' };
      }
      if (status === 404 || (status === 200 && body && !body.save)) {
        clearSignedOut();
        return { kind: 'none' };
      }
      if (status !== 200 || !body) return { kind: 'error', error: `HTTP ${status}` };
      clearSignedOut();
      return { kind: 'ok', save: body.save, digest: body.digest };
    } catch (err) {
      return { kind: 'error', error: String(err?.message || err) };
    }
  }

  async function deleteSave() {
    requireSync();
    loadSyncState().tombstone_ms = now();
    setSavePhase('idle', { pending: null, synced_payload: null,
      synced_updated_at_ms: null });
    await apiFetch(autosavePath, { method: 'DELETE' }, 6000).catch(() => {});
  }

  function forceLocalSaveWins(persistLocal) {
    requireSync();
    const save = loadSyncState().save;
    if (!save.pending) return;
    try {
      const parsed = JSON.parse(save.pending);
      parsed.updated_at_ms = now();
      save.pending = JSON.stringify(parsed);
      persistLocal?.(save.pending);
    } catch {}
    setSavePhase('queued', { next_at: null });
    flushSave(true);
  }

  function markSaveSynced(payload) {
    requireSync();
    setSavePhase('synced', { pending: null,
      synced_updated_at_ms: saveUpdatedMs(payload), synced_payload: payload });
  }

  function enqueueScore(entry) {
    requireSync();
    const scores = loadSyncState().scores;
    if (!entry?.session_id) return false;
    if (!pushUnique(scores.entries, scores.done, 'session_id',
      { ...entry, attempts: 0, next_at: null, last_error: null,
        dead: false, signed_out: false })) return false;
    touchSync();
    flushScores(true);
    return true;
  }

  async function sendScoreOne(entry) {
    const scores = loadSyncState().scores;
    const { attempts, next_at, last_error, dead, signed_out, ...score } = entry;
    try {
      const { status, body } = await postJson('/api/v1/scores', JSON.stringify(score));
      if (isOk(status)) {
        scores.entries = scores.entries.filter(e => e.session_id !== entry.session_id);
        scores.done = pushDone(scores.done, { session_id: entry.session_id,
          score: entry.score, duplicate: !!body?.duplicate,
          record_matched: !!body?.record_matched, uploaded_at: now() });
        return 'done';
      }
      if (status === 401) {
        entry.signed_out = true;
        entry.last_error = 'not_signed_in';
        return 'queued';
      }
      if (status === 400 || status === 409) {
        entry.dead = true;
        entry.last_error = `${status} ${body?.error || ''}`.trim();
        return 'dead';
      }
      throw new Error(`HTTP ${status} ${body?.error || ''}`.trim());
    } catch (err) {
      entry.signed_out = false;
      markRetry(entry, err);
      return 'queued';
    }
  }

  const flushScores = syncKey ? queueFlusher(scoreFlight, 'session_id',
    () => loadSyncState().scores.entries, sendScoreOne,
    () => touchSync(), () => onChange('sync'), '分數佇列 flush 失敗')
    : () => { requireSync(); };

  const flushAll = force => {
    const jobs = [flushRecords(force)];
    if (syncKey) jobs.push(flushSave(force), flushScores(force));
    return Promise.all(jobs);
  };

  function attach() {
    if (typeof window === 'undefined' || typeof document === 'undefined') {
      return () => {};
    }
    const online = () => { flushAll(true); onChange('online'); };
    const visible = () => {
      if (document.visibilityState === 'visible') flushAll();
    };
    window.addEventListener('online', online);
    document.addEventListener('visibilitychange', visible);
    return () => {
      window.removeEventListener('online', online);
      document.removeEventListener('visibilitychange', visible);
    };
  }

  return {
    gameId,
    enqueueRecord,
    enqueueRecordsFromQueueJson,
    flushRecords,
    recordStatus,
    recordState: () => JSON.parse(JSON.stringify(loadRecordState())),
    fetchLeaderboard,
    queueSave,
    flushSave,
    fetchSave,
    deleteSave,
    forceLocalSaveWins,
    markSaveSynced,
    enqueueScore,
    flushScores,
    syncState: () => {
      requireSync();
      return JSON.parse(JSON.stringify(loadSyncState()));
    },
    flushAll,
    attach,
  };
}
