/** Pure checklist classification; never authorizes or publishes any release. */
export const REQUIRED=["integratedChain","realNavigation","realOperations","safePreview","trashResolved","largeFolderResolved","security","cleanInstall","explorerAssociationsUnchanged","license","signatureDecision","humanGate124","humanGate129","humanGate135"];
export function evaluateEvidence(x){
 const missing=REQUIRED.filter(k=>x?.[k]!=="verified");
 return {status:missing.length?"PENDING_NO_GO":"REVIEW_READY_NOT_PUBLISHABLE",missing,publicationAuthorized:false};
}
