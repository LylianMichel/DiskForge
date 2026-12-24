import {createContext} from "react";
import type {NativeTransferState} from "./useTransfer";
/** Same transfer owner across legacy and Storage Suite routes; providing this
 * context never starts an IPC or observes the journal. */
export const TransferResolutionContext=createContext<NativeTransferState|null>(null);
