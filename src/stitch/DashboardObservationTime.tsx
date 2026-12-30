import type {ScanSnapshot} from "./nativeApi";
import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {formatDisplayDateTime} from "./displayFormatting";
import {dashboardDisplayMessage} from "./dashboardDisplayLocale";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant text-mono-sm";

function dateFrom(value:number|null|undefined,unit:"seconds"|"milliseconds"):Date|null {
  if(value===null||value===undefined||!Number.isSafeInteger(value)||value<0)return null;
  const date=new Date(value*(unit==="seconds"?1000:1));
  return Number.isFinite(date.getTime())?date:null;
}
export function DashboardObservationTime({label,value,unit="milliseconds",locale=DEFAULT_LOCALE}:{label:string;value:number|null|undefined;unit?:"seconds"|"milliseconds";locale?:DisplayLocale}){
  const date=dateFrom(value,unit);
  return <p lang={safeDisplayLocale(locale)} className={muted}>{label} : {date?<time dateTime={date.toISOString()}>{formatDisplayDateTime(date,locale)}</time>:dashboardDisplayMessage(locale,"unmeasured")}</p>;
}
export function DashboardReportTime({report,receivedAt,locale=DEFAULT_LOCALE}:{report:ScanSnapshot|null;receivedAt:number|null;locale?:DisplayLocale}){
  if(!report)return <DashboardObservationTime locale={locale} label={dashboardDisplayMessage(locale,"report")} value={null}/>;
  if(dateFrom(report.scanned_at,"seconds"))return <DashboardObservationTime locale={locale} label={report.cached?dashboardDisplayMessage(locale,"cachedReportDate"):dashboardDisplayMessage(locale,"reportDate")} value={report.scanned_at} unit="seconds"/>;
  return <DashboardObservationTime locale={locale} label={report.cached?dashboardDisplayMessage(locale,"cachedReceipt"):dashboardDisplayMessage(locale,"reportReceipt")} value={receivedAt}/>;
}
