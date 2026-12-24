export const SOURCE_SHA="f424cd0b5a395766dba501d3bb0d720cf375f66a", OBSERVATION_CAP=4096,DISPLAY_BYTES_CAP=4096;
/** Synthetic observations only, never permission or OS query. */
export function expectedFixture({volume,count,pathBytes,attached,readable,link,replaced}){
 if(!attached)return "volume_absent";if(volume!=="ntfs_local")return "unsupported_volume";if(!readable)return "access_denied";if(link||replaced)return "stale_or_link";
 if(!Number.isSafeInteger(count)||count<0||!Number.isSafeInteger(pathBytes)||pathBytes<1)return "invalid_input";
 if(count>OBSERVATION_CAP||pathBytes>DISPLAY_BYTES_CAP)return "limit_exceeded";return "synthetic_eligible_not_authorized";
}
