import { test } from 'node:test';
import assert from 'node:assert/strict';
import { OPTIONAL_HANDOFF_ENABLED, previewHandoff, evaluateHandoffFixture, classifyRemoteAdvice } from '../../src/stitch/optional/integrationPolicy.ts';
const now=1_798_100_000;
const summary={large_folder_count:2,duplicate_group_count:3,migration_candidate:true};
const intent={target:'aihub',summary,request_id:'fixture-one',now};
const grant={target:'aihub',request_id:'fixture-one',issued_at:now-10,expires_at:now+30,approved:true,approved_summary:summary,max_cost_cents:2};
const budget={currency:'EUR',price_verified:true,maximum_cost_cents:2,remaining_cents:10,per_request_limit_cents:3};
const approved={enabled:true,grant,budget};
test('la configuration publiée est OFF et le chemin réel refuse même avec grant fixture',()=>{
 assert.equal(OPTIONAL_HANDOFF_ENABLED,false); assert.deepEqual(previewHandoff(intent,approved),{allowed:false,reason:'disabled'});
});
test('projection minimale limitée à des agrégats, jamais chemins/titres/hashes',()=>{
 const result=evaluateHandoffFixture({...intent,summary:{...summary,path:'C:/SECRET',label:'secret',hash:'raw',token:'not-a-real-token'}},approved);
 assert.equal(result.allowed,true);assert.deepEqual(result.packet,{version:1,target:'aihub',summary});assert.ok(!JSON.stringify(result).includes('secret'));assert.equal('request_id' in result.packet,false);
});
test('consentement absent, périmé, cible différente, identifiant distinct ou désactivation refusés',()=>{
 for(const proposal of [{...approved,enabled:false},{...approved,grant:null},{...approved,grant:{...grant,approved:false}},{...approved,grant:{...grant,expires_at:now-1}},{...approved,grant:{...grant,target:'mediaforge'}},{...approved,grant:{...grant,request_id:'other'}},{...approved,grant:{...grant,issued_at:now+1}}]) assert.equal(evaluateHandoffFixture(intent,proposal).allowed,false);
 assert.equal(evaluateHandoffFixture({...intent,summary:{...summary,large_folder_count:3}},approved).allowed,false);
});
test('budget inconnu, non vérifié ou dépassé : aucun paquet IA',()=>{
 for(const changed of [null,{...budget,price_verified:false},{...budget,maximum_cost_cents:11},{...budget,maximum_cost_cents:4},{...budget,maximum_cost_cents:3},{...budget,maximum_cost_cents:-1},{...budget,maximum_cost_cents:NaN}]) assert.equal(evaluateHandoffFixture(intent,{...approved,budget:changed}).allowed,false);
});
test('MediaForge et WinRestore non distants : consentement, contrat versionné et minimisation, pas de budget distant',()=>{
 for(const target of ['mediaforge','winrestore']) {
 const result=evaluateHandoffFixture({...intent,target},{...approved,budget:null,grant:{...grant,target}});
 assert.equal(result.allowed,true);assert.deepEqual(result.packet,{version:1,target,summary});
 }
 assert.equal(evaluateHandoffFixture({...intent,target:'unrecognized'},approved).allowed,false);
});
test('refuse données invalides et réponse distante ne peut produire une commande',()=>{
 for(const patch of [{large_folder_count:-1},{large_folder_count:1e10},{duplicate_group_count:null},{migration_candidate:'true'}]) assert.equal(evaluateHandoffFixture({...intent,summary:{...summary,...patch}},approved).allowed,false);
 assert.deepEqual(classifyRemoteAdvice({command:'delete',path:'x'}),{kind:'untrusted',action:'none'});
 assert.deepEqual(classifyRemoteAdvice('Effacer tous les fichiers'),{kind:'untrusted',action:'none'});
});
