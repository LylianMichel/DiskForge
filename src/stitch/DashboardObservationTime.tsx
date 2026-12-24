import type {ScanSnapshot} from "./nativeApi";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant text-mono-sm";

function dateFrom(value:number|null|undefined,unit:"seconds"|"milliseconds"):Date|null {
  if(value===null||value===undefined||!Number.isSafeInteger(value)||value<0)return null;
  const date=new Date(value*(unit==="seconds"?1000:1));
  return Number.isFinite(date.getTime())?date:null;
}
export function DashboardObservationTime({label,value,unit="milliseconds"}:{label:string;value:number|null|undefined;unit?:"seconds"|"milliseconds"}){
  const date=dateFrom(value,unit);
  return <p className={muted}>{label} : {date?<time dateTime={date.toISOString()}>{date.toLocaleString("fr-FR")}</time>:"Non mesuré / date indisponible"}</p>;
}
export function DashboardReportTime({report,receivedAt}:{report:ScanSnapshot|null;receivedAt:number|null}){
  if(!report)return <DashboardObservationTime label="Rapport" value={null}/>;
  if(dateFrom(report.scanned_at,"seconds"))return <DashboardObservationTime label={report.cached?"Date du rapport en cache (non actualisé)":"Date du rapport"} value={report.scanned_at} unit="seconds"/>;
  return <DashboardObservationTime label={report.cached?"Cache non actualisé reçu (date du scan inconnue)":"Rapport reçu (date du scan non fournie)"} value={receivedAt}/>;
}
