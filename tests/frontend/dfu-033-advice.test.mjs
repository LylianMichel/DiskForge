import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildLocalAdvice } from '../../src/stitch/optional/localAdvice.ts';
const now=1_798_100_000;
const scan={scan_id:7,root:'C:\\fixture',status:'completed',complete:true,cached:false,scanned_at:now-120,logical_bytes:4_000_000_000,issue_count:0,visualization:{folders:[{label:'Gros dossier',path:'C:\\fixture\\large',logical_bytes:3_000_000_000},{label:'Autre',path:'C:\\fixture\\other',logical_bytes:100_000_000}],types:[]}};
const dup={job_id:3,scan_id:7,status:'completed',complete:true,group_count:2,issue_count:0};
const volume={id:'fixture-d',free_bytes:8_000_000_000};
const base=()=>({scan,duplicates:dup,destination:{volume,observed_at:now-30,source_volume_id:'fixture-c'},now});
test('conseils seulement informatifs, datés et justifiés',()=>{
 const result=buildLocalAdvice(base());
 assert.deepEqual(result.map(x=>x.kind),['large_folder','duplicate_review','migration_review']);
 assert.ok(result.every(x=>x.scan_id===7&&x.observed_at===now-120&&x.action==='review_only'));
 assert.equal(result[0].logical_bytes,3_000_000_000);
 assert.equal(result[1].group_count,2);
 assert.equal(result[2].destination_free_bytes,8_000_000_000);
 assert.ok(!JSON.stringify(result).includes('C:\\\\fixture'));
});
test('cache, scan incomplet, erreurs, timestamps absents ou futurs ne donnent aucun conseil',()=>{
 for(const patch of [{cached:true},{cached:undefined},{complete:false},{status:'running'},{issue_count:1},{scanned_at:null},{scanned_at:now+1},{scanned_at:now-86401},{logical_bytes:null}]) assert.deepEqual(buildLocalAdvice({...base(),scan:{...scan,...patch}}),[]);
});
test('doublons issus d’une autre analyse ou incomplets ignorés',()=>{
 for(const patch of [{scan_id:6},{complete:false},{issue_count:1},{status:'failed'},{group_count:0}]) assert.ok(!buildLocalAdvice({...base(),duplicates:{...dup,...patch}}).some(x=>x.kind==='duplicate_review'));
});
test('migration : même volume, capacité insuffisante, inconnue ou périmée ne donne aucune suggestion',()=>{
 for(const dest of [{...base().destination,source_volume_id:'fixture-d'},{...base().destination,volume:{...volume,free_bytes:2_000_000_000}},{...base().destination,volume:{...volume,free_bytes:null}},{...base().destination,observed_at:now-301},{...base().destination,source_volume_id:null}]) assert.ok(!buildLocalAdvice({...base(),destination:dest}).some(x=>x.kind==='migration_review'));
});
test('refuse taille non sûre ou chemins absents, limite à trois dossiers',()=>{
 const folders=Array.from({length:6},(_,i)=>({label:'X'+i,path:'fixture'+i,logical_bytes:1_000_000_000+i}));
 assert.equal(buildLocalAdvice({...base(),scan:{...scan,visualization:{folders,types:[]}}}).filter(x=>x.kind==='large_folder').length,3);
 for(const folder of [{label:'X',path:null,logical_bytes:2_000_000_000},{label:'X',path:'fixture',logical_bytes:Number.NaN},{label:'X',path:'fixture',logical_bytes:9_000_000_000}]) assert.ok(!buildLocalAdvice({...base(),scan:{...scan,visualization:{folders:[folder],types:[]}}}).some(x=>x.kind==='large_folder'));
});
