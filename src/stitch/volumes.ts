// Démonstration issue de Stitch, aucune mesure du poste réel.
// Les unités décimales sont utilisées, avec une place libre jamais inventée.
type BaseVolume = { id: string; name: string; description: string; kind: "nvme" | "hdd" };
export type MountedVolume = BaseVolume & {
  available: true; capacityGB: number; freeGB: number;
  telemetry: readonly [string,string,string]; smart: "healthy" | "warning";
  bar: "orange" | "blue" | "yellow";
};
export type OfflineVolume = BaseVolume & {
  available: false; capacityGB: null; freeGB: null;
  lastSnapshotGB: number; snapshotDate: string;
};
export type Volume = MountedVolume | OfflineVolume;
export const volumes: readonly Volume[] = [
  {id:"C:", name:"Système NVMe0", description:"Samsung 990 PRO • PCIe 4.0 x4 • NTFS", kind:"nvme",available:true,capacityGB:1860,freeGB:327,telemetry:["Temp: 39 °C","Usure: 98 %","Lecture: 7,1 Go/s"],smart:"healthy",bar:"orange"},
  {id:"D:", name:"Projets & Jeux", description:"WD Black SN850X • PCIe 4.0 x4 • NTFS",kind:"nvme",available:true,capacityGB:1860,freeGB:681,telemetry:["Temp: 36 °C","Usure: 99 %","Lecture: 6,8 Go/s"],smart:"healthy",bar:"blue"},
  {id:"E:", name:"Archive HDD",description:"Seagate IronWolf 4 To • SATA III • exFAT",kind:"hdd",available:true,capacityGB:3640,freeGB:1220,telemetry:["Temp: 34 °C","Réalloués: 4","Lecture: 215 Mo/s"],smart:"warning",bar:"yellow"},
  {id:"F:", name:"Sauvegarde USB",description:"SanDisk Extreme Pro 1 To • USB 3.2",kind:"hdd",available:false,capacityGB:null,freeGB:null,lastSnapshotGB:612,snapshotDate:"19/12/2026"},
];
export function formatSize(gb:number):string {
  return gb>=1000 ? (gb/1000).toLocaleString("fr-FR",{minimumFractionDigits:2,maximumFractionDigits:2})+" To" : gb.toLocaleString("fr-FR")+" Go";
}
export function usedPercent(volume:MountedVolume) {return (volume.capacityGB-volume.freeGB)/volume.capacityGB*100;}
