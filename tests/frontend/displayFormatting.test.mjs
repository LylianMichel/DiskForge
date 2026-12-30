import assert from "node:assert/strict";
import {test} from "node:test";
import {
  displayIntlLocale,formatDisplayNumber,formatDisplayBytes,
  formatDisplayDateTime,formatDisplayDate,
} from "../../src/stitch/displayFormatting.ts";

test("display locale maps only the exact FR/EN preferences",()=>{
  assert.equal(displayIntlLocale("fr"),"fr-FR");
  assert.equal(displayIntlLocale("en"),"en-GB");
  for(const invalid of [undefined,null,{},0,"FR","en-US"," en ","__proto__",""]){
    assert.equal(displayIntlLocale(invalid),"fr-FR");
  }
});

test("number labels preserve count and decimal precision",()=>{
  const count=1234567;
  const decimal=1234.565;
  const options={minimumFractionDigits:2,maximumFractionDigits:2};
  for(const [locale,tag] of [["fr","fr-FR"],["en","en-GB"]]){
    assert.equal(formatDisplayNumber(count,locale),count.toLocaleString(tag));
    assert.equal(formatDisplayNumber(decimal,locale,options),decimal.toLocaleString(tag,options));
  }
  assert.equal(formatDisplayNumber(count,"invalid"),formatDisplayNumber(count,"fr"));
  assert.equal(formatDisplayNumber(decimal,"en",options),"1,234.57");
});

test("byte labels preserve decimal thresholds, maximum unit and precision",()=>{
  for(const [locale,tag,units,unavailable] of [
    ["fr","fr-FR",["o","Ko","Mo","Go","To"],"Indisponible"],
    ["en","en-GB",["B","kB","MB","GB","TB"],"Unavailable"],
  ]){
    const fixtures=[
      [0,0,0],[-0,-0,0],[0.125,0.125,0],[999,999,0],
      [999.999,999.999,0],[1000,1,1],[1234.567,1.234567,1],
      [1000000,1,2],[1000000000,1,3],[1000000000000,1,4],
      [1000000000000000,1000,4],
    ];
    for(const [value,display,unit] of fixtures){
      const expected=display.toLocaleString(tag,{maximumFractionDigits:2})+" "+units[unit];
      assert.equal(formatDisplayBytes(value,locale),expected,[locale,String(value)].join(" "));
    }
    for(const invalid of [null,NaN,Infinity,-Infinity,-1]){
      assert.equal(formatDisplayBytes(invalid,locale),unavailable);
    }
  }
  assert.equal(formatDisplayBytes(1234.567,"invalid"),formatDisplayBytes(1234.567,"fr"));
  assert.equal(formatDisplayBytes(null,"invalid"),"Indisponible");
});

test("date/time labels respect the supplied zone and represent invalid dates as absent",()=>{
  const instant=new Date("2026-01-01T00:15:00Z");
  const calendar={timeZone:"UTC",year:"numeric",month:"2-digit",day:"2-digit"};
  const time={...calendar,hour:"2-digit",minute:"2-digit",hourCycle:"h23"};
  for(const [locale,tag] of [["fr","fr-FR"],["en","en-GB"]]){
    assert.equal(formatDisplayDate(instant,locale,calendar),instant.toLocaleDateString(tag,calendar));
    assert.equal(formatDisplayDateTime(instant,locale,time),instant.toLocaleString(tag,time));
    assert.equal(formatDisplayDateTime(instant,locale,{timeZone:"UTC"}),instant.toLocaleString(tag,{timeZone:"UTC"}));
    assert.equal(formatDisplayDate(new Date(NaN),locale,calendar),null);
    assert.equal(formatDisplayDateTime(new Date(NaN),locale,time),null);
  }
  assert.equal(formatDisplayDate(instant,"en",calendar),"01/01/2026");
  assert.equal(formatDisplayDate(instant,"en",{...calendar,timeZone:"America/New_York"}),"31/12/2025");
  assert.equal(formatDisplayDateTime(instant,"invalid",time),formatDisplayDateTime(instant,"fr",time));
  assert.equal(instant.toISOString(),"2026-01-01T00:15:00.000Z");
});
