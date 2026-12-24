import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ActivityPage, ModelRequest, TurnSummary } from "./types";

function formatTokens(value: string): string {
  return BigInt(value).toLocaleString();
}

export function Activity() {
  const [page, setPage] = useState<ActivityPage | null>(null);
  const [limit, setLimit] = useState(25);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;
    let timer: number;
    async function refresh() {
      try {
        const next = await invoke<ActivityPage>("get_activity", { limit });
        if (active) {
          setPage(next);
          setFailed(false);
        }
      } catch {
        if (active) setFailed(true);
      } finally {
        if (active) timer = window.setTimeout(refresh, 5_000);
      }
    }
    void refresh();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [limit]);

  return (
    <section aria-label="Token history" className="activity-panel">
      <p className="section-note">Tokens by Codex turn over the last 30 days. Open a turn to see its model requests.</p>
      {failed && <p role="status">Could not refresh local activity. Retrying…</p>}
      {!failed && !page?.ready && <p role="status">Reading local Codex history…</p>}
      {page?.ready && page.turns.length === 0 && <p>No recent Codex turns found in local history.</p>}
      {page?.partial && <p className="section-note">Some local usage could not be attributed to a turn.</p>}
      {page?.turns.map((turn) => <ActivityTurn key={turn.id} turn={turn} />)}
      {page?.hasMore && (
        <button className="panel-button" type="button" onClick={() => setLimit(limit + 25)}>
          Show older turns
        </button>
      )}
    </section>
  );
}

function ActivityTurn({ turn }: { turn: TurnSummary }) {
  const [open, setOpen] = useState(false);
  const [requests, setRequests] = useState<ModelRequest[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!open) return;
    let active = true;
    void invoke<ModelRequest[]>("get_turn_requests", { id: turn.id })
      .then((next) => {
        if (!active) return;
        setRequests(next);
        setFailed(false);
      })
      .catch(() => active && setFailed(true));
    return () => { active = false; };
  }, [open, turn.id, turn.requestCount, turn.total]);

  const started = new Date(turn.startedAt * 1_000);

  return (
    <details className="activity-turn" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>
        <strong>{turn.prompt ?? "Codex turn"}</strong>
        <span className="turn-meta">
          <time dateTime={started.toISOString()}>{started.toLocaleString([], { dateStyle: "short", timeStyle: "short" })}</time>
          {turn.project && <span title={turn.project}>{turn.project}</span>}
        </span>
        <span className="turn-meta">
          <b>{turn.total === null ? "Tokens unavailable" : `${formatTokens(turn.total)} tokens`}</b>
          <span className="turn-status">{turn.status}{turn.partial ? " · partial" : ""}</span>
        </span>
      </summary>
      {open && (
        <div className="model-requests">
          {failed && <p role="status">Could not read the request breakdown. Reopen this turn to retry.</p>}
          {!failed && requests === null && <p role="status">Reading model requests…</p>}
          {requests?.length === 0 && <p>No model requests reported for this turn.</p>}
          {requests?.map((request, index) => (
            <section key={index} className="model-request" aria-label={`Request ${index + 1}`}>
              <strong>Request {index + 1}{request.agent && " · Agent"}</strong>
              {request.model && <small>{request.model}</small>}
              <dl>
                <dt>Total</dt><dd>{formatTokens(request.total)}</dd>
                {request.input !== null && <><dt>Input</dt><dd>{formatTokens(request.input)}</dd></>}
                {request.cachedInput !== null && <><dt>Cached input</dt><dd>{formatTokens(request.cachedInput)}</dd></>}
                {request.output !== null && <><dt>Output</dt><dd>{formatTokens(request.output)}</dd></>}
                {request.reasoningOutput !== null && <><dt>Reasoning output</dt><dd>{formatTokens(request.reasoningOutput)}</dd></>}
              </dl>
            </section>
          ))}
          {!!requests?.length && <p className="section-note">Commands and edits share the surrounding model request’s tokens. Cached input and reasoning output are included in their respective counts.</p>}
        </div>
      )}
    </details>
  );
}
