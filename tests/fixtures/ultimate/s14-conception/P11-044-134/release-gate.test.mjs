import test from"node:test";import assert from"node:assert/strict";import{REQUIRED,evaluateEvidence}from"./release-gate.mjs";
const complete=Object.fromEntries(REQUIRED.map(k=>[k,"verified"]));
test("missing and simulated evidence block",()=>{const p=evaluateEvidence({realNavigation:"simulated"});assert.equal(p.status,"PENDING_NO_GO");assert.equal(p.missing.length,REQUIRED.length);assert.equal(p.publicationAuthorized,false)});
test("one unresolved item always blocks",()=>{for(const k of REQUIRED){const p=evaluateEvidence({...complete,[k]:"unknown"});assert.deepEqual(p.missing,[k]);assert.equal(p.status,"PENDING_NO_GO")}});
test("even complete synthetic checklist cannot authorize publish",()=>{const p=evaluateEvidence(complete);assert.equal(p.status,"REVIEW_READY_NOT_PUBLISHABLE");assert.equal(p.publicationAuthorized,false)});
