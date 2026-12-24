/** Pure fixture classifier; no path, content read, decoder or invocation. */
export const MAX_BYTES=64*1024,MAX_LINES=2000;
export type Preview={kind:"text";text:string;truncated:boolean}|{kind:"unsupported"|"unavailable"|"refused"|"cancelled";reason:string};
export type PreviewInput={origin:"fixture"|"live_observation"|"cached"|"partial";kind:"file"|"directory"|"symlink"|"unknown";revision:number;currentRevision:number;mime:string;bytes:Uint8Array|null;cancelled:boolean};
const unsupported=(reason:string):Preview=>({kind:"unsupported",reason});
export function previewFixture(input:PreviewInput):Preview{
 if(input.cancelled)return {kind:"cancelled",reason:"Aperçu annulé."};
 if(input.origin!=="fixture"||!Number.isSafeInteger(input.revision)||input.revision<0||input.revision!==input.currentRevision)return {kind:"refused",reason:"Observation non autorisée ou périmée."};
 if(input.kind!=="file")return unsupported("Type non prévisualisable.");
 if(input.mime!=="text/plain")return unsupported("Format non pris en charge.");
 if(input.bytes===null)return {kind:"unavailable",reason:"Fixture indisponible."};
 if(!(input.bytes instanceof Uint8Array)||input.bytes.byteLength>MAX_BYTES)return unsupported("Limite atteinte.");
 let text:string;try{text=new TextDecoder("utf-8",{fatal:true}).decode(input.bytes);}catch{return unsupported("Encodage invalide.");}
 if(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F\u061C\u200E\u200F\u2028\u2029\u202A-\u202E\u2066-\u2069]/u.test(text))return unsupported("Contenu binaire ou ambigu.");
 const lines=text.split(/\r\n|\n|\r/);const truncated=lines.length>MAX_LINES;return {kind:"text",text:truncated?lines.slice(0,MAX_LINES).join("\n"):text,truncated};
}
