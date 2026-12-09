import type {HostError,TransportError} from "./types/contract";
export class TransportFailure extends Error {
  constructor(readonly details:TransportError) {super(details.message);this.name = "TransportFailure";}
}
export function failure(error:unknown,requestId:string,sessionId:string|null,httpStatus?:number):TransportFailure {
  const allowed = ["versionMismatch","staleSession","unavailable","invalidRequest","permissionDenied"];
  const structured = typeof error === "object" && error !== null ? error as Partial<HostError> : {};
  const code:TransportError["code"] = structured.code && allowed.includes(structured.code) ? structured.code : httpStatus === 401 || httpStatus === 403 ? "permissionDenied" : httpStatus === 400 ? "invalidRequest" : "unavailable";
  const message = typeof structured.message === "string" ? structured.message : typeof error === "string" ? error : "Solicitud no disponible; no se reintentó la orden";
  return new TransportFailure({kind:"error",version:1,requestId,sessionId,code,message});
}
