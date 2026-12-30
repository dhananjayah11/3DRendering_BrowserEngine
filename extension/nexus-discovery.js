(() => {
  "use strict";
  const strategies = new Map();
  const evidence = [];
  function registerStrategy(strategy) {
    if (!strategy || !strategy.id || typeof strategy.probe !== "function" || typeof strategy.acquire !== "function")
      throw new TypeError("Strategy requires id, probe(), and acquire()");
    strategies.set(strategy.id, Object.freeze(strategy));
  }
  function safeResource(raw) {
    try {
      const u = new URL(raw, location.href);
      // Never persist query strings, fragments, tickets, or credentials.
      return { origin: u.origin, path: u.pathname, sameOrigin: u.origin === location.origin };
    } catch (_) { return null; }
  }
  function observeResources() {
    const entries = performance.getEntriesByType("resource");
    const seen = new Set();
    const found = [];
    for (const entry of entries) {
      const item = safeResource(entry.name);
      if (!item) continue;
      const key = `${item.origin}${item.path}`;
      if (seen.has(key)) continue;
      seen.add(key);
      const lower = item.path.toLowerCase();
      const candidate = /jt|dataset|file|download|export|segment|model|geometry/.test(lower);
      if (candidate) found.push({ ...item, evidence: "resource-timing-metadata", confidence: "low" });
    }
    evidence.push(...found);
    return found;
  }
  async function discover(context = {}) {
    const results = [];
    for (const strategy of strategies.values()) {
      try {
        const probe = await strategy.probe(context);
        if (probe && probe.available) results.push({ id: strategy.id, label: strategy.label, confidence: probe.confidence || "unknown", requirements: probe.requirements || [] });
      } catch (error) {
        results.push({ id: strategy.id, label: strategy.label, available: false, reason: String(error.message || error) });
      }
    }
    return { candidates: results, observedResources: observeResources(), policy: "Only explicitly authorized acquisition routes may execute." };
  }
  async function acquire(strategyId, context = {}) {
    const strategy = strategies.get(strategyId);
    if (!strategy) throw new Error(`Unknown acquisition strategy: ${strategyId}`);
    const probe = await strategy.probe(context);
    if (!probe || !probe.available) throw new Error("Acquisition strategy is unavailable or not authorized");
    return strategy.acquire(context);
  }
  registerStrategy({
    id: "user-file", label: "User-selected local file",
    async probe() { return { available: true, confidence: "high", requirements: ["User selects a file they are authorized to use"] }; },
    async acquire({ file }) { if (!(file instanceof File)) throw new Error("A user-selected File is required"); return { file, source: "user-file" }; }
  });
  registerStrategy({
    id: "official-api", label: "Official application API",
    async probe({ officialApiConfigured }) { return { available: !!officialApiConfigured, confidence: "high", requirements: ["Documented API", "User authorization"] }; },
    async acquire({ officialApiAdapter }) { if (!officialApiAdapter || typeof officialApiAdapter.acquire !== "function") throw new Error("Configure an official API adapter"); return officialApiAdapter.acquire(); }
  });
  registerStrategy({
    id: "authorized-export", label: "Application export / file service",
    async probe({ exportConfigured }) { return { available: !!exportConfigured, confidence: "medium", requirements: ["Supported export or file service", "User authorization"] }; },
    async acquire({ exportAdapter }) { if (!exportAdapter || typeof exportAdapter.acquire !== "function") throw new Error("Configure an authorized export adapter"); return exportAdapter.acquire(); }
  });
  window.NexusDiscovery = Object.freeze({ registerStrategy, discover, acquire, observeResources, getEvidence: () => evidence.slice() });
})();
