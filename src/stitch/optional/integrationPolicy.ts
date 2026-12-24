// Draft-only pure contract. No transport, invocation, data export or persistence.
// A real native authority must enforce consent and reserve budgets transactionally.
export const OPTIONAL_HANDOFF_ENABLED = false as const;
export type HandoffTarget = 'mediaforge' | 'winrestore' | 'aihub';
export type AdviceSummary = { large_folder_count: number; duplicate_group_count: number; migration_candidate: boolean };
export type HandoffIntent = { target: HandoffTarget; summary: AdviceSummary; request_id: string; now: number };
export type HandoffGrant = { target: HandoffTarget; request_id: string; issued_at: number; expires_at: number; approved: boolean; approved_summary: AdviceSummary; max_cost_cents: number };
export type BudgetEvidence = { currency: 'EUR'; price_verified: boolean; maximum_cost_cents: number; remaining_cents: number; per_request_limit_cents: number };
export type FixtureGate = { enabled: boolean; grant: HandoffGrant | null; budget: BudgetEvidence | null };
export type HandoffPacket = { version: 1; target: HandoffTarget; summary: AdviceSummary };
export type HandoffDecision = { allowed: true; packet: HandoffPacket } | { allowed: false; reason: 'disabled' | 'invalid' | 'consent_required' | 'budget_required' };
const uint = (x:unknown):x is number=>typeof x==='number'&&Number.isSafeInteger(x)&&x>=0;
const id = (x:unknown):x is string=>typeof x==='string'&&/^[A-Za-z0-9_-]{1,64}$/.test(x);
const target = (x:unknown):x is HandoffTarget=>x==='mediaforge'||x==='winrestore'||x==='aihub';
const clean = (x: AdviceSummary): AdviceSummary | null => {
  if (!x || !uint(x.large_folder_count) || x.large_folder_count>3 || !uint(x.duplicate_group_count) || x.duplicate_group_count>250_000 || typeof x.migration_candidate!=='boolean') return null;
  return {large_folder_count:x.large_folder_count,duplicate_group_count:x.duplicate_group_count,migration_candidate:x.migration_candidate};
};
export function evaluateHandoffFixture(intent: HandoffIntent, gate: FixtureGate): HandoffDecision {
  if (gate.enabled!==true) return {allowed:false,reason:'disabled'};
  const summary=clean(intent.summary);
  if (!target(intent.target) || !id(intent.request_id) || !uint(intent.now) || !summary) return {allowed:false,reason:'invalid'};
  const g=gate.grant;
  const approvedSummary=g?clean(g.approved_summary):null;
  if (!g || g.approved!==true || g.target!==intent.target || g.request_id!==intent.request_id ||
    !uint(g.issued_at) || !uint(g.expires_at) || g.issued_at>intent.now || g.expires_at<=intent.now || g.expires_at-g.issued_at>300 ||
    !approvedSummary || JSON.stringify(approvedSummary)!==JSON.stringify(summary)) return {allowed:false,reason:'consent_required'};
  if (intent.target==='aihub') {
    const b=gate.budget;
    if (!b || b.currency!=='EUR' || b.price_verified!==true || !uint(b.maximum_cost_cents) || !uint(b.remaining_cents) ||
      !uint(b.per_request_limit_cents) || !uint(g.max_cost_cents) || b.maximum_cost_cents>b.remaining_cents ||
      b.maximum_cost_cents>b.per_request_limit_cents || b.maximum_cost_cents>g.max_cost_cents) return {allowed:false,reason:'budget_required'};
  }
  return {allowed:true,packet:{version:1,target:intent.target,summary}};
}
// Runtime wrapper is disabled: a renderer-provided flag can never activate it.
export function previewHandoff(intent:HandoffIntent, gate:FixtureGate):HandoffDecision {
  return evaluateHandoffFixture(intent,{...gate,enabled:OPTIONAL_HANDOFF_ENABLED});
}
export function classifyRemoteAdvice(_response:unknown):{kind:'untrusted';action:'none'} {
  return {kind:'untrusted',action:'none'};
}
