import {useEffect,useRef,useState} from "react";
import {BookOpen,ChevronLeft,ChevronRight,ShieldCheck} from "lucide-react";
import {MODULES,type ShellRoute} from "./moduleRegistry";
import {safeDisplayLocale,type DisplayLocale} from "./locale";
import {onboardingMessages,onboardingFutureLabel,type HelpMessages} from "./onboardingLocale";

const preference="diskforge-help-dismissed";
const panel="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-xs rounded-md px-gutter-md py-gutter-xs border border-light-outline-variant dark:border-dark-outline-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-40 disabled:cursor-not-allowed";

export interface HelpCapabilities {
  native:boolean;
  fileForge:boolean;
  syncPreview:boolean;
}
function initiallyOpen(){
  try{return localStorage.getItem(preference)!=="1";}catch{return true;}
}
function saveDismissed(){
  try{localStorage.setItem(preference,"1");}catch{/* Une préférence locale n'est pas obligatoire. */}
}
function contextFor(route:ShellRoute,cap:HelpCapabilities,t:HelpMessages){
  if(route.kind==="unavailable"){
    const {module,route:key,label:fallback}=route.entry;
    const label=onboardingFutureLabel(t,key,fallback);
    if(module==="homecloud")return {label,text:t.homeContext};
    if(module==="syncforge")return {label,text:cap.syncPreview&&route.exact&&["syncforge","synchronisation","conflits"].includes(key)
      ?t.syncContext:t.syncUnavailableContext};
    return {label,text:t.futureContext};
  }
  return t.legacy[route.page];
}
function ModuleAvailability({cap,t}:{cap:HelpCapabilities;t:HelpMessages}){
  const cards=[
    {id:"diskforge",status:cap.native?t.nativeDiskStatus:t.demoDiskStatus,description:cap.native?t.nativeDiskDescription:t.demoDiskDescription},
    {id:"fileforge",status:cap.native&&cap.fileForge?t.fileAvailable:t.fileUnavailable,description:t.fileDescription},
    {id:"syncforge",status:cap.native&&cap.syncPreview?t.syncAvailable:t.unavailable,description:cap.native&&cap.syncPreview?t.syncDescription:t.syncUnavailableDescription},
    {id:"homecloud",status:t.unavailable,description:t.homeDescription},
  ] as const;
  return <div className="grid gap-gutter-sm sm:grid-cols-2">
    {cards.map(card=><article key={card.id} data-help-module={card.id} className={panel+" p-gutter-md min-w-0"}>
      <h3 className="font-title text-title-md">{MODULES[card.id].label}</h3>
      <p className="font-label text-label-lg text-accent">{card.status}</p>
      <p className={muted+" text-body-sm mt-gutter-xs"}>{card.description}</p>
    </article>)}
  </div>;
}
/** Non-modal local guide. No IPC, route transition, scan, network or permission. */
export function OnboardingHelp({route,cap,locale="fr"}:{route:ShellRoute;cap:HelpCapabilities;locale?:DisplayLocale}){
  const [open,setOpen]=useState(initiallyOpen);
  const [step,setStep]=useState(0);
  const trigger=useRef<HTMLButtonElement>(null);
  const title=useRef<HTMLHeadingElement>(null);
  const focusStep=useRef(false);
  useEffect(()=>{
    if(open&&focusStep.current){title.current?.focus();focusStep.current=false;}
  },[open,step]);
  const dismiss=()=>{saveDismissed();setOpen(false);trigger.current?.focus();};
  const advance=(next:number)=>{focusStep.current=true;setStep(next);};
  const toggle=()=>{
    if(open){dismiss();return;}
    focusStep.current=true;setStep(0);setOpen(true);
  };
  const t=onboardingMessages(locale);
  const headings=t.headings;
  const context=contextFor(route,cap,t);
  return <div lang={safeDisplayLocale(locale)} className="px-gutter-lg py-gutter-sm border-b border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low">
    <div className="flex items-center justify-between flex-wrap gap-gutter-xs">
      <span className={muted+" text-label-sm"}>{t.header}</span>
      <button ref={trigger} type="button" className={button+" text-label-lg"} aria-label={t.trigger} aria-expanded={open} aria-controls={open?"diskforge-tour":undefined} onClick={toggle}>
        <BookOpen className="w-4 h-4 shrink-0" aria-hidden="true"/> {open?t.close:t.open}
      </button>
    </div>
    {open&&<section id="diskforge-tour" aria-labelledby="diskforge-tour-step" className={panel+" mt-gutter-sm p-gutter-lg flex flex-col gap-gutter-md"} onKeyDown={e=>{if(e.key==="Escape"){e.stopPropagation();dismiss();}}}>
      <div className="flex flex-col gap-gutter-xs">
        <p aria-live="polite" className={muted+" text-label-sm"}>{t.stepLabel(step+1,headings.length)}</p>
        <h2 ref={title} tabIndex={-1} id="diskforge-tour-step" className="font-headline text-headline-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent rounded">{headings[step]}</h2>
      </div>
      {step===0&&<><p className={muted+" text-body-sm"}>{t.introduction}</p><ModuleAvailability cap={cap} t={t}/></>}
      {step===1&&<ul className="flex flex-col gap-gutter-sm text-body-md">
        <li><ShieldCheck className="inline w-4 h-4 text-accent" aria-hidden="true"/> <strong>{t.selectionTitle}</strong> {t.selectionText}</li>
        <li><strong>{t.confirmationTitle}</strong> {t.confirmationText}</li>
        <li><strong>{t.hashTitle}</strong> {t.hashText}</li>
        <li>{t.privacy}</li>
      </ul>}
      {step===2&&<><div className={panel+" p-gutter-md"}><h3 className="font-title text-title-md">{context.label}</h3>{route.kind==="legacy"&&!cap.native&&<p className={muted+" text-body-sm"}>{t.demoContext}</p>}<p className={muted+" text-body-md"}>{context.text}</p></div><p className={muted+" text-body-sm"}>{t.closing}</p></>}
      <div className="flex items-center justify-between gap-gutter-sm flex-wrap">
        <button type="button" className={button} aria-label={t.ignoreLabel} onClick={dismiss}>{t.ignore}</button>
        <div className="flex gap-gutter-xs flex-wrap">
          <button type="button" className={button} aria-label={t.previousLabel} disabled={step===0} onClick={()=>advance(step-1)}><ChevronLeft className="w-4 h-4" aria-hidden="true"/>{t.previous}</button>
          {step<headings.length-1?<button type="button" className={button} aria-label={t.nextLabel} onClick={()=>advance(step+1)}>{t.next}<ChevronRight className="w-4 h-4" aria-hidden="true"/></button>:<button type="button" className={button+" bg-light-primary-container dark:bg-dark-primary-container"} aria-label={t.finishLabel} onClick={dismiss}>{t.finish}</button>}
        </div>
      </div>
    </section>}
  </div>;
}
