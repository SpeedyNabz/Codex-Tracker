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
    <section aria-label="Codex turn history" className="activity-panel">
      <p>A turn is your message and the work Codex does in response. Open any turn from the last 30 days for its token breakdown.</p>
      <details className="activity-help">
        <summary>How allowance estimates work</summary>
        <p>Each value estimates the share of the full 5-hour or weekly allowance used, based on nearby readings from Codex. Other Codex work can affect those readings.</p>
        <p>0% means no visible change at Codex’s reporting precision. The earlier reading must be within five minutes of the turn starting. If a reading is missing or the allowance resets, the estimate is unavailable.</p>
      </details>
      {failed && <p role="status">Could not refresh local activity. Retrying…</p>}
      {!failed && !page?.ready && <p role="status">Reading local Codex history…</p>}
      {page?.ready && page.turns.length === 0 && <p>No recent Codex turns found in local history.</p>}
      {page?.partial && <p className="section-note">Some activity is missing from the local logs.</p>}
      {page?.turns.map((turn) => <ActivityTurn key={turn.id} turn={turn} />)}
      {page?.hasMore && (
        <button className="panel-button" type="button" onClick={() => setLimit(limit + 25)}>
          Show older turns
        </button>
      )}
    </section>
  );
}

function formatAllowance(percent: number | null): string {
  if (percent == null) return "Unavailable";
  if (percent > 0 && percent < 0.01) return "<0.01%";
  return new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 2 }).format(percent / 100);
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
          <span className="turn-status">{turn.status}{turn.partial ? " · partial log" : ""}</span>
        </span>
        <span className="turn-allowances" aria-label="Estimated allowance used">
          <span><small>5-hour estimate</small><b>{formatAllowance(turn.fiveHourPercent)}</b></span>
          <span><small>Weekly estimate</small><b>{formatAllowance(turn.weeklyPercent)}</b></span>
        </span>
      </summary>
      {open && (
        <div className="model-requests">
          <p className="section-note">Model requests in this turn. Each request can cover several commands or edits.</p>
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
          {!!requests?.length && <p className="section-note">Cached input is part of input. Reasoning output is part of output.</p>}
        </div>
      )}
    </details>
  );
}
