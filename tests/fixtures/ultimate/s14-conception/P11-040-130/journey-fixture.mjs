/** Synthetic projection only, no filesystem/OS. */
export function startFixture(){return{tabs:["fixture-a","fixture-b"],active:"fixture-a",source:"fixture-a-file",copy:null,renamed:null,restored:null,phase:"observed",result:"synthetic_only",history:[]}}
const add=(s,p)=>({...s,phase:p,history:[...s.history,p]});
export function project(s,e){if(e.type==="select-tab")return s.tabs.includes(e.id)?{...s,active:e.id}:add(s,"refused");
 if(e.type==="scan-open-intent")return e.origin==="fixture"&&e.ref===s.source?add(s,"mock-opened-tab"):add(s,"refused");
 if(e.type==="copy-result")return s.phase==="mock-opened-tab"&&s.active==="fixture-b"&&!e.cancelled&&!e.collision&&e.verified===true&&e.sameJob===true&&e.target==="fixture-copy"?{...add(s,"mock-copy-verified"),copy:"fixture-copy"}:add(s,"refused");
 if(e.type==="rename-result")return s.phase==="mock-copy-verified"&&e.target==="fixture-renamed"&&!e.collision&&!e.cancelled&&e.mockObserved===true?{...add(s,"mock-renamed"),renamed:"fixture-renamed"}:add(s,"refused");
 if(e.type==="restore-result")return s.phase==="mock-renamed"&&e.target==="fixture-restored"&&!e.collision&&!e.cancelled&&e.verified===true&&e.newSelection===true?{...add(s,"mock-restored-verified"),restored:"fixture-restored"}:add(s,"refused");
 return add(s,"refused");
}
