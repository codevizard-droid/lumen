# ADR-005: Federated providers with local ranking

Status: PROPOSED
Date: 2026-11-25
Record type: Retrospective
Implemented in: v0.1.0 (2026-11-21)
Supersedes: —
Superseded by: —

## Context

Lumen searches several heterogeneous sources:

- the GitHub REST API (repositories, sorted by stars);
- the Internet Archive advanced search API;
- a public BitTorrent index (apibay);
- DuckDuckGo HTML results (scraped), restricted to direct file links.

Each source has a different schema, rate limit, failure mode, and legal posture.
The product needs one ranked list, not four tabs. There is no backend, no central
index, and no crawler.

v0.1.0 implements a Rust `SearchProvider` trait, runs all providers concurrently,
normalises their results into a `SearchResult` model, and scores them locally.
ADR-008 adds file grouping and source trust levels on top of the same provider
contract. This ADR records the provider architecture and its costs.

## Goals

- One query across multiple sources with one result list.
- Add a provider without changing the UI or the core model.
- Isolate provider failures: one broken source must not break the search.
- Rank results locally, without a remote ranking service or AI dependency.
- Keep queries direct from the user's device to the sources (no central index).
- Respect provider terms, rate limits, and attribution.
- Keep the privileged surface small and testable.
- Support a future provider ecosystem without committing to one now.

## Options Considered

### Option A — Central crawler and index

**Advantages**

- Fast, consistent queries.
- Full control over ranking, deduplication, and freshness.
- Could support offline search.

**Disadvantages**

- Requires infrastructure, crawling, storage, and legal review.
- Contradicts the local-first, no-backend principle.
- Staleness, abuse, and takedown obligations.
- Far beyond the project's scope and capacity.

### Option B — Client-side federated fan-out (chosen)

**Advantages**

- No backend, no index, no central point of failure.
- Fresh results directly from the sources.
- Queries stay between the user and the providers.
- Adding a provider is a Rust module plus a registry entry.
- Failure isolation per provider is straightforward.

**Disadvantages**

- Latency is bounded by the slowest provider.
- Each provider's quirks leak into the adapter.
- Rate limits are per user, not pooled.
- No cross-provider pagination or caching by default.
- Scraping some sources is brittle and terms-sensitive.
- Ranking across sources is inherently uncalibrated.

### Option C — Per-provider tabs / manual source selection

**Advantages**

- Simple, predictable, and honest about provenance.
- No cross-source ranking problem.
- Providers can have completely different UIs.

**Disadvantages**

- The user must repeat the query and compare manually.
- No unified relevance ordering.
- More UI complexity for each provider.
- Loses the core "one search" value.

### Option D — Remote metasearch service (for example SearXNG)

**Advantages**

- Aggregation, caching, and ranking are handled elsewhere.
- Could normalise many sources quickly.

**Disadvantages**

- Queries leave the device for a third-party service.
- Availability and trust become external dependencies.
- Still needs a resolver and downloader.
- Contradicts the local-first default unless self-hosted and optional.

### Option E — Scrape everything in the frontend WebView

**Advantages**

- Avoids CORS issues for some sources.
- Reuses browser behaviour.

**Disadvantages**

- Cookies, sessions, and anti-bot behaviour become the app's problem.
- Hard to test, rate-limit, and secure.
- Inconsistent across WebViews.
- Blurs the boundary between UI and privileged network access.

## Decision

Use a **client-side federated search** with pluggable providers and **local
ranking**.

### Provider contract

```rust
#[async_trait]
pub trait SearchProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn search(&self, query: &str, client: &Client)
        -> Result<Vec<SearchResult>, String>;
}
```

- Providers are registered in `SearchEngine::new()`.
- Each provider returns normalised `SearchResult` values with source, category,
  size/seeders where available, description, thumbnail, risk, trust level, and a
  display rating.
- The engine runs providers concurrently, discards failures (logging them),
  scores every result locally, and groups the results into file-centric
  `FileGroup` values (ADR-008).
- The frontend invokes one `search` command and filters categories client-side.

### Current providers

| Provider | Mechanism | Typical cap | Trust | Notes |
|---|---|---|---|---|
| GitHub | REST API, repositories sorted by stars | 15 | Official | 60 requests/hour unauthenticated |
| Archive.org | Advanced search API | 20 | Verified | Metadata only; resolution later |
| Torrent | apibay JSON | index-dependent | Community | Magnet links only; no download |
| Web | DuckDuckGo HTML scraping | 15 | Community | Direct file URLs only; HTML pages are discarded |

### Ranking

- Normalised Levenshtein (40%), Jaro-Winkler (30%), title keyword coverage (25%),
  description keyword coverage (5%).
- Exact title match → 100; substring match → bonus up to 99.
- Clamped to 0–100; no source prior, popularity, or freshness in v0.1.

### Scope and non-goals

- No central index or crawler.
- No remote ranking service.
- No AI/LLM dependency for relevance.
- No third-party plugins before a sandbox model exists.
- No silent scraping beyond the reviewed providers.
- No claim that the tile list is exhaustive.

## Rationale

The product's value is a single query across sources, and the project cannot
operate an index. Client-side fan-out is the only architecture that satisfies
local-first, no-backend, and fresh results at the same time. The trait boundary
keeps provider chaos out of the UI and makes each adapter independently testable
and replaceable.

Local lexical ranking is weaker than a learned ranker, but it is explainable,
offline, deterministic, cheap, and free of privacy cost. For a first release, that
is the right trade-off. The ranking can be improved without changing the
architecture.

## Consequences

### Positive

- No backend, no index, no central failure point.
- Queries go directly to sources; no third-party aggregator.
- Providers can be added or removed independently.
- Results are fresh and attributed.
- Ranking is offline, deterministic, and testable.
- The UI is decoupled from provider schemas.

### Negative

- Total latency is the slowest provider, currently up to a 20 s client timeout.
- One provider can stall the whole search; there is no per-provider timeout yet.
- Provider errors are logged to stderr and invisible to the user.
- `category` is ignored by the backend; filtering is client-side and wastes quota.
- Grouping is heuristic: it can merge different files or split the same file.
- No pagination or caching; the source cap per group is arbitrary.
- Ranking is uncalibrated across sources; a GitHub star count and a torrent
  seeder count are not comparable.
- GitHub's unauthenticated limit is low; DDG scraping and apibay are fragile and
  terms-sensitive.
- Network-dependent tests are hard; there are no fixtures yet.

### Risks

- **Provider API or HTML changes** break a source silently. Mitigation: fixtures,
  contract tests, provider health, and visible status.
- **Rate limits and blocking.** Mitigation: optional GitHub token, backoff,
  per-provider budgets, and caching.
- **Terms-of-service or legal exposure** from scraping. Mitigation: provider
  checklist, prefer official APIs, review, and remove sources that prohibit it.
- **Slow provider DoS.** One provider can hold the search for 20 s. Mitigation:
  per-provider timeout and partial results (SRCH-101).
- **Ranking bias.** Lexical scoring may bury the right result. Mitigation:
  calibration tests, source priors, and user-visible match explanations.
- **Injection via titles/descriptions/thumbnails.** React escapes text, but
  remote images and URLs still need validation and a CSP. Mitigation: SEC-101,
  thumbnail URL policy.
- **Privacy expectation mismatch.** A user may not realise the query goes to all
  providers. Mitigation: document providers and allow toggles.

### Revisit triggers

- Per-provider timeouts and partial results are implemented (expected in M1).
- The provider count grows enough to need a plugin model (post-1.0 ADR).
- A provider cannot be used within its terms; remove it.
- Ranking quality becomes the bottleneck; consider a local learned ranker or
  source priors (still no remote service).

## Related ADRs

- [ADR-001](ADR-001-tauri-over-electron.md) — Rust backend and Tauri command boundary.
- [ADR-004](ADR-004-advisory-risk-labels.md) — source classes used by risk labels.
- [ADR-008](ADR-008-file-first-trust-levels.md) — file grouping, source trust levels, and no browser handoff.
