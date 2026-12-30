import {safeDisplayLocale} from "./locale.ts";

export type DisplayIntlLocale="fr-FR"|"en-GB";

/** Presentation only: keep the strict preference fallback from #673. */
export function displayIntlLocale(locale:unknown):DisplayIntlLocale{
  return safeDisplayLocale(locale)==="en"?"en-GB":"fr-FR";
}

/** Callers retain their own validity/availability checks and precision. */
export function formatDisplayNumber(value:number,locale:unknown,options?:Intl.NumberFormatOptions):string{
  return value.toLocaleString(displayIntlLocale(locale),options);
}

/** Same decimal size thresholds, cap, and rounding as nativeApi.bytes.
 * These strings are labels only; never use them for size comparisons.
 */
export function formatDisplayBytes(value:number|null,locale:unknown):string{
  const selected=safeDisplayLocale(locale);
  if(value===null||!Number.isFinite(value)||value<0)return selected==="en"?"Unavailable":"Indisponible";
  const units=selected==="en"?["B","kB","MB","GB","TB"]:["o","Ko","Mo","Go","To"];
  let unit=0;
  while(value>=1000&&unit<units.length-1){value/=1000;unit++;}
  return formatDisplayNumber(value,selected,{maximumFractionDigits:2})+" "+units[unit];
}

/** No timestamp conversion or time-zone default here. Callers keep their
 * original choice of local time or UTC and their own unavailable label.
 */
export function formatDisplayDateTime(value:Date,locale:unknown,options?:Intl.DateTimeFormatOptions):string|null{
  if(!Number.isFinite(value.getTime()))return null;
  return value.toLocaleString(displayIntlLocale(locale),options);
}

export function formatDisplayDate(value:Date,locale:unknown,options?:Intl.DateTimeFormatOptions):string|null{
  if(!Number.isFinite(value.getTime()))return null;
  return value.toLocaleDateString(displayIntlLocale(locale),options);
}
