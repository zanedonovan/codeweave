import {Store, Peer, checksum} from "./store.js";
export function fromStore(x: Store) { return x.read(0); }
export function fromPeer(x: Peer) { return x.read(0); }
export function accent(x: Store) { return x.café(); }
export function callArrow(x: number) { return checksum(x); }
export function readValue(x: Peer) { return x.read; }
