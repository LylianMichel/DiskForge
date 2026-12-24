// DFU-034 : modèle de contrat hors ligne. Aucun transport, stockage ni effet natif.
// Une autorité native et un fournisseur évalués séparément seraient nécessaires.
export const OPTIONAL_HANDOFF_ENABLED = false as const;
export type HandoffTarget = 'mediaforge' | 'winrestore' | 'aihub';
export type AdviceSummary = { large_folder_count: number; duplicate_group_count: number; migration_candidate: boolean };
export type HandoffIntent = { target: HandoffTarget; summary: AdviceSummary; request_id: string; now: number };
export type HandoffGrant = { target: HandoffTarget; request_id: string; issued_at: number; expires_at: number; approved: boolean; approved_summary: AdviceSummary; max_cost_cents: number };
export type BudgetEvidence = { currency: 'EUR'; price_verified: boolean; maximum_cost_cents: number; remaining_cents: number; per_request_limit_cents: number };
export type FixtureGate = { enabled: boolean; grant: HandoffGrant | null; budget: BudgetEvidence | null };
export type HandoffPacket = { version: 1; target: HandoffTarget; summary: AdviceSummary };
export type HandoffDecision = { allowed: true; packet: HandoffPacket } | { allowed: false; reason: 'disabled' | 'invalid' | 'consent_required' | 'budget_required' };

const uint = (x: unknown): x is number => typeof x === 'number' && Number.isSafeInteger(x) && x >= 0;
const id = (x: unknown): x is string => typeof x === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(x);
const target = (x: unknown): x is HandoffTarget => x === 'mediaforge' || x === 'winrestore' || x === 'aihub';
const refusal = (reason: Extract<HandoffDecision, { allowed: false }>['reason']): HandoffDecision => ({ allowed: false, reason });

// Contrat JSON fermé : rejeter des champs supplémentaires plutôt que tenter de
// détecter des secrets dans du texte libre. Ne jamais invoquer un getter/toJSON.
function exactRecord(value: unknown, keys: readonly string[]): Record<string, unknown> | null {
  if (!value || typeof value !== 'object') return null;
  const proto = Object.getPrototypeOf(value);
  if (proto !== Object.prototype && proto !== null) return null;
  const descriptors = Object.getOwnPropertyDescriptors(value);
  const ownKeys = Reflect.ownKeys(descriptors);
  if (ownKeys.length !== keys.length || ownKeys.some(key => typeof key !== 'string' || !keys.includes(key))) return null;
  const record: Record<string, unknown> = Object.create(null);
  for (const key of keys) {
    const descriptor = descriptors[key];
    if (!descriptor || !descriptor.enumerable || !('value' in descriptor)) return null;
    record[key] = descriptor.value;
  }
  return record;
}

const summaryKeys = ['large_folder_count', 'duplicate_group_count', 'migration_candidate'] as const;
function clean(value: unknown): AdviceSummary | null {
  const x = exactRecord(value, summaryKeys);
  if (!x || !uint(x.large_folder_count) || x.large_folder_count > 3 ||
    !uint(x.duplicate_group_count) || x.duplicate_group_count > 250_000 ||
    typeof x.migration_candidate !== 'boolean') return null;
  return { large_folder_count: x.large_folder_count, duplicate_group_count: x.duplicate_group_count, migration_candidate: x.migration_candidate };
}

function sameSummary(a: AdviceSummary, b: AdviceSummary): boolean {
  return a.large_folder_count === b.large_folder_count &&
    a.duplicate_group_count === b.duplicate_group_count &&
    a.migration_candidate === b.migration_candidate;
}

// Simulation pure sur données synthétiques. "allowed" signifie que le paquet
// de test respecte la forme ; nul droit d'envoi, de dépense ou d'accès disque.
export function evaluateHandoffFixture(rawIntent: unknown, rawGate: unknown): HandoffDecision {
  try {
    const gate = exactRecord(rawGate, ['enabled', 'grant', 'budget']);
    if (!gate) return refusal('invalid');
    if (gate.enabled !== true) return refusal('disabled');
    const intent = exactRecord(rawIntent, ['target', 'summary', 'request_id', 'now']);
    if (!intent || !target(intent.target) || !id(intent.request_id) || !uint(intent.now)) return refusal('invalid');
    const summary = clean(intent.summary);
    if (!summary) return refusal('invalid');

    const grant = exactRecord(gate.grant, ['target', 'request_id', 'issued_at', 'expires_at', 'approved', 'approved_summary', 'max_cost_cents']);
    if (!grant || grant.approved !== true || grant.target !== intent.target || grant.request_id !== intent.request_id ||
      !uint(grant.issued_at) || !uint(grant.expires_at) || grant.issued_at > intent.now ||
      grant.expires_at <= intent.now || grant.expires_at - grant.issued_at > 300 || !uint(grant.max_cost_cents)) {
      return refusal('consent_required');
    }
    const approvedSummary = clean(grant.approved_summary);
    if (!approvedSummary || !sameSummary(approvedSummary, summary)) return refusal('consent_required');

    if (intent.target === 'aihub') {
      const budget = exactRecord(gate.budget, ['currency', 'price_verified', 'maximum_cost_cents', 'remaining_cents', 'per_request_limit_cents']);
      if (!budget || budget.currency !== 'EUR' || budget.price_verified !== true ||
        !uint(budget.maximum_cost_cents) || !uint(budget.remaining_cents) || !uint(budget.per_request_limit_cents) ||
        budget.maximum_cost_cents > budget.remaining_cents ||
        budget.maximum_cost_cents > budget.per_request_limit_cents ||
        budget.maximum_cost_cents > grant.max_cost_cents) return refusal('budget_required');
    } else if (gate.budget !== null || grant.max_cost_cents !== 0) {
      // Un futur transfert local ne doit jamais être interprété comme une dépense.
      return refusal('budget_required');
    }
    return { allowed: true, packet: { version: 1, target: intent.target, summary } };
  } catch {
    // Même un objet non JSON ou exotique ne produit jamais de paquet.
    return refusal('invalid');
  }
}

// L'entrée de production reste OFF, indépendamment de toute valeur injectée.
// Les arguments ne sont même pas inspectés et aucun export n'est effectué.
export function previewHandoff(_intent: unknown, _gate: unknown): HandoffDecision {
  return refusal('disabled');
}

// Une sortie distante, y compris texte ou JSON hostile, ne confère aucune
// autorité et n'est ni interprétée, ni exécutée, ni conservée dans ce contrat.
export function classifyRemoteAdvice(_response: unknown): { kind: 'untrusted'; action: 'none' } {
  return { kind: 'untrusted', action: 'none' };
}
